#!/usr/bin/env python3
"""The living reserve on a server: one world, any number of viewers.

One process, the standard library only. It keeps the world running (`scripts/server/reserve_server.gd`, no
graphics) and now and then has the map drawn (`map_shots.gd`); serves the page, the art, the map and the world's
small state files; runs the bot; takes Telegram Stars and sees every paid order carried out or given back.

    /                 the page (web/), also the bot's Mini App
    /live/<n>.json    two seconds of the world, never changed: cache for as long as you like
    /now              the counts, the vote, the queue, the newest chunk; cache for a second
    /map/<rev>/…      the map's tiles, never changed        /art/…  the game's own sprites
    /api/health       200 while the page answers and the world moves
    POST /api/invoice · /api/gift (admins) · /api/say · /api/here

Money: an order is a row in orders.db from the moment its invoice is made. Paid, it is handed to the world until
the world says it is settled - over restarts of either; carried out, it is done; given up by the world
(`DonationDesk`), its stars go back (refundStarPayment) and the person is told.

/bench [minutes] [modes] (admins, in the bot): the world is put to sleep and `reserve_bench.gd` compares the LOD
presets in its place, under nice; the report goes to bench/<time>.json, the run's state to bench/latest.json, and
the one who asked is told the CPU of each mode. /bench status: how far it is. The world wakes by itself afterwards.
"""
import gzip, hashlib, hmac, json, os, pathlib, re, secrets, shutil, signal, socket, sqlite3, subprocess, sys, threading, time
import urllib.error, urllib.parse, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = pathlib.Path(os.environ.get("DATA_DIR") or "/data")
FEED = DATA / "stream"
MAPS = DATA / "map"
PORT = int(os.environ.get("PORT") or 3000)
TOKEN = os.environ.get("BOT_TOKEN") or ""
ORIGIN = (os.environ.get("PUBLIC_ORIGIN") or "").rstrip("/")
ADMINS = {int(x) for x in re.findall(r"\d+", os.environ.get("ADMIN_IDS") or "")}
LINK = ("127.0.0.1", 47821)
MAP_EVERY = int(os.environ.get("MAP_EVERY_SECONDS") or 3600)
START = time.time()
WORLD_GRACE, WORLD_STALE = 150, 60
SAY = re.compile(r"!(?:[123]|олени|лисы|волки|зайцы|моё|имя [А-Яа-яЁё][А-Яа-яЁё -]{0,19})")
TYPES = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8",
         ".json": "application/json", ".webp": "image/webp", ".png": "image/png", ".svg": "image/svg+xml"}
stopping = threading.Event()
bot_name = ""
BENCH = DATA / "bench"
BENCH_MODES = ("current", "current_repeat", "optimal", "norm", "min")
bench_lock = threading.Lock()
world_paused, world_down = threading.Event(), threading.Event()   # asked to sleep for a bench; asleep
world_back = 0.0   # when the world was last let wake


def log(*words):
    print(time.strftime("%H:%M:%S"), *words, flush=True)


# ---------------------------------------------------------------- the world and its map, kept running

def world_env(home):
    keep = {k: v for k, v in os.environ.items() if k in ("PATH", "LANG", "LC_ALL", "RESERVE_LOD_PRESET")}   # the game never sees the bot's token
    return {**keep, "HOME": str(home)}


def status():
    """The world's own last word, or {}; and how old it is in seconds."""
    try:
        s = json.loads((FEED / "status.json").read_text())
        return s, time.time() - float(s.get("at") or 0)
    except (OSError, ValueError):
        return {}, 1e9


def keep_world():
    home = DATA / "home"; home.mkdir(parents=True, exist_ok=True); pause = 2
    while not stopping.is_set():
        if world_paused.is_set():
            world_down.set()
            while world_paused.is_set() and not stopping.wait(1):
                pass
            world_down.clear(); continue
        begun = time.time()
        p = subprocess.Popen(["godot", "--headless", "--path", str(ROOT), "--script", "res://scripts/server/reserve_server.gd", "--", str(FEED)],
                             env=world_env(home), stdout=subprocess.DEVNULL if os.environ.get("QUIET") else None)
        while p.poll() is None and not stopping.wait(2):
            if world_paused.is_set():
                log("world: paused for bench"); p.terminate()
                try:
                    p.wait(20)
                except subprocess.TimeoutExpired:
                    p.kill(); p.wait()
                break
            if time.time() - begun > WORLD_GRACE and status()[1] > WORLD_STALE:
                log("world: silent, starting it again"); p.kill()
        if stopping.is_set():
            p.terminate(); return
        if world_paused.is_set():
            continue   # asleep on purpose: no longer pause before it wakes
        pause = 2 if time.time() - begun > 300 else min(60, pause * 2)
        log("world: ended with", p.returncode, "- again in", pause, "s"); stopping.wait(pause)


def draw_map():
    """The map drawn from a copy of the newest save, in a home of its own → its revision, or None."""
    saves = DATA / "home" / ".local"
    if not saves.exists() or status()[1] > WORLD_STALE:
        return None
    home = pathlib.Path("/tmp/map-home"); shutil.rmtree(home, ignore_errors=True); home.mkdir(parents=True)
    shutil.copytree(saves, home / ".local")
    rev = str(int(time.time())); new = MAPS / (rev + ".part"); shutil.rmtree(new, ignore_errors=True); new.mkdir(parents=True)
    env = {**world_env(home), "LIBGL_ALWAYS_SOFTWARE": "1", "LP_NUM_THREADS": "2"}
    cmd = ["nice", "-n", "19", "xvfb-run", "-a", "-s", "-screen 0 1080x1080x24 -nolisten tcp", "godot", "--path", str(ROOT), "--rendering-driver", "opengl3",
           "--audio-driver", "Dummy", "--resolution", "1080x1080", "--position", "0,0", "--script", "res://scripts/server/map_shots.gd", "--", "--reserve", str(new)]
    try:
        subprocess.run(cmd, env=env, timeout=600, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    except subprocess.TimeoutExpired:
        log("map: too slow, given up")
    finally:
        shutil.rmtree(home, ignore_errors=True)
    if not (new / "map.json").exists():
        shutil.rmtree(new, ignore_errors=True); return None
    new.rename(MAPS / rev)
    for old in sorted((p for p in MAPS.iterdir() if p.is_dir() and p.name.isdigit()), key=lambda p: int(p.name))[:-3]:
        shutil.rmtree(old, ignore_errors=True)   # the two before stay for the pages still open on them
    return rev


def newest_map():
    try:
        for p in sorted((p for p in MAPS.iterdir() if p.name.isdigit()), key=lambda p: -int(p.name)):
            return {**json.loads((p / "map.json").read_text()), "rev": p.name}
    except (OSError, ValueError):
        pass
    return None


def keep_map():
    MAPS.mkdir(parents=True, exist_ok=True)
    for p in MAPS.glob("*.part"):
        shutil.rmtree(p, ignore_errors=True)
    while not stopping.wait(5):
        have, now = newest_map(), status()
        try:
            seed = json.loads((FEED / "world.json").read_text()).get("seed")
        except (OSError, ValueError):
            continue
        if now[1] > WORLD_STALE or (have and have.get("whole") and have.get("seed") == seed and time.time() - int(have["rev"]) < MAP_EVERY):
            continue
        begun = time.time(); rev = draw_map(); log("map:", rev or "not drawn", f"{time.time() - begun:.0f} s")
        if not rev:
            stopping.wait(60)


# ---------------------------------------------------------------- orders

db_lock = threading.Lock()


def db():
    c = sqlite3.connect(DATA / "orders.db", timeout=20); c.row_factory = sqlite3.Row
    return c


def open_db():
    with db_lock, db() as c:
        c.execute("""CREATE TABLE IF NOT EXISTS orders (id TEXT PRIMARY KEY, uid INTEGER, name TEXT, power TEXT, species TEXT, stars INTEGER,
                     state TEXT, gift INTEGER DEFAULT 0, charge TEXT, made REAL, paid REAL, settled REAL, reason TEXT)""")
        c.execute("CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT)")


def sql(q, *a):
    with db_lock, db() as c:
        return [dict(r) for r in c.execute(q, a).fetchall()]


def changed(q, *a):
    with db_lock, db() as c:
        return c.execute(q, a).rowcount


def menu():
    return json.loads((ROOT / "data" / "config" / "reserve.json").read_text())["donations"]["menu"]


def item_of(body):
    """(power, species, the item) the page asked for, or (None, why, None)."""
    power, species = str(body.get("power") or ""), str(body.get("species") or ""); it = menu().get(power)
    if not it:
        return None, "Такой силы нет", None
    if it.get("species"):
        if species not in it["species"]:
            return None, "Выберите вид", None
    else:
        species = ""
    return power, species, it


def to_world(line):
    with socket.create_connection(LINK, timeout=3) as s:
        s.sendall((json.dumps(line, ensure_ascii=False) + "\n").encode())


def settle_orders():
    """Every second: what is paid and not known to the world goes to it; what it settled is closed or given back."""
    while not stopping.wait(1):
        try:
            s, age = status()
            if age > 20:
                continue
            done = {d["id"]: d for d in s.get("done") or []}; waiting = {w["id"] for w in s.get("waiting") or []}
            for o in sql("SELECT * FROM orders WHERE state IN ('paid', 'back') ORDER BY paid"):
                d = done.get(o["id"])
                if o["state"] == "back" or (d and not d["ok"]):
                    give_back(o, (d or {}).get("reason") or o["reason"] or "")
                elif d:
                    changed("UPDATE orders SET state='done', settled=? WHERE id=?", time.time(), o["id"]); log("order done", o["id"], o["power"])
                elif o["id"] not in waiting:
                    to_world({"donation": {"id": o["id"], "user": o["name"], "power": o["power"], "species": o["species"]}})
        except (OSError, ValueError, sqlite3.Error) as e:
            log("orders:", type(e).__name__, str(e)[:120])


WHY = {"extinct": "этого вида на острове уже нет", "too_few": "острову нужно было восстановиться", "too_many": "этого вида и так уже много"}


def give_back(o, reason):
    changed("UPDATE orders SET state='back', reason=? WHERE id=?", reason, o["id"])
    if not o["gift"]:
        try:
            tg("refundStarPayment", user_id=o["uid"], telegram_payment_charge_id=o["charge"])
        except TgError as e:
            if "ALREADY_REFUNDED" not in str(e):
                log("refund", o["id"], str(e)[:120]); return   # tried again on the next pass
    changed("UPDATE orders SET state='refunded', settled=? WHERE id=?", time.time(), o["id"]); log("order given back", o["id"], reason)
    if not o["gift"]:
        try:
            tg("sendMessage", chat_id=o["uid"], text=f"Звёзды вернулись: {o['stars']} ⭐. Сила не сработала — {WHY.get(reason, 'очередь оказалась слишком длинной')}.")
        except TgError:
            pass


# ---------------------------------------------------------------- the bot

class TgError(Exception):
    pass


def tg(method, _timeout=20, **kw):
    req = urllib.request.Request(f"https://api.telegram.org/bot{TOKEN}/{method}", json.dumps(kw).encode(), {"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=_timeout) as r:
            return json.load(r)["result"]
    except urllib.error.HTTPError as e:
        try:
            raise TgError(json.load(e).get("description") or e.code) from None
        except ValueError:
            raise TgError(e.code) from None
    except (OSError, ValueError, KeyError) as e:
        raise TgError(type(e).__name__) from None   # never the address: it holds the token


HELLO = ("Это живой остров: олени, лисы, волки, зайцы и тетерева живут сами по себе, прямо сейчас.\n\n"
         "Смотрите, голосуйте за погоду, берите зверя под опеку. А за звёзды можно вмешаться: ливень, стужа, удачный выводок — и посмотреть, чем это кончится.")
TERMS = ("Звёзды меняют только игру: погоду, выводки, отстрел лис. Выигрышей и призов нет.\n\n"
         "Сила ждёт своей очереди и срабатывает сама. Не сработала — звёзды возвращаются автоматически.")


def watch_button():
    return {"inline_keyboard": [[{"text": "Смотреть остров", "web_app": {"url": ORIGIN + "/"}}]]}


def on_update(u):
    q = u.get("pre_checkout_query")
    if q:
        o = sql("SELECT * FROM orders WHERE id=? AND state='new'", str(q.get("invoice_payload")))
        ok = bool(o) and q.get("currency") == "XTR" and q.get("total_amount") == o[0]["stars"] and status()[1] < 20
        tg("answerPreCheckoutQuery", pre_checkout_query_id=q["id"], ok=ok,
           **({} if ok else {"error_message": "Остров как раз обновляется. Попробуйте через минуту — звёзды не списаны."}))
        return
    m = u.get("message") or {}; pay = m.get("successful_payment")
    if pay:
        n = changed("UPDATE orders SET state='paid', paid=?, charge=?, uid=? WHERE id=? AND state='new'", time.time(), pay["telegram_payment_charge_id"],
                    m["from"]["id"], str(pay.get("invoice_payload")))
        log("paid" if n else "paid twice or unknown", pay.get("invoice_payload"), pay.get("total_amount")); return
    if (m.get("chat") or {}).get("type") != "private":
        return
    text = str(m.get("text") or ""); chat = m["chat"]["id"]
    word = (text.split() or [""])[0].lower()
    if word in ("/bench", "/bench@" + bot_name.lower()):
        who = (m.get("from") or {}).get("id")
        tg("sendMessage", chat_id=chat, text=bench_command(who, text.split()[1:]) if who in ADMINS else "Только для админов")
    elif text.startswith(("/paysupport", "/terms", "/support")):
        tg("sendMessage", chat_id=chat, text=TERMS)
    elif text:
        tg("sendMessage", chat_id=chat, text=HELLO, reply_markup=watch_button())


def run_bot():
    global bot_name
    if not TOKEN:
        log("bot: no token"); return
    ready = False; offset = int((sql("SELECT v FROM kv WHERE k='offset'") or [{"v": 0}])[0]["v"])
    while not stopping.is_set():
        try:
            if not ready:
                bot_name = tg("getMe")["username"]
                if ORIGIN:
                    tg("setChatMenuButton", menu_button={"type": "web_app", "text": "Остров", "web_app": {"url": ORIGIN + "/"}})
                tg("setMyCommands", commands=[{"command": "start", "description": "Смотреть остров"}, {"command": "terms", "description": "Как работают звёзды"},
                                              {"command": "paysupport", "description": "Помощь с оплатой"}])
                tg("setMyShortDescription", short_description="Живой остров, который меняют зрители")
                ready = True; log("bot: @" + bot_name)
            for u in tg("getUpdates", 40, offset=offset, timeout=25, allowed_updates=["message", "pre_checkout_query"]):
                try:
                    on_update(u)
                except TgError as e:
                    log("bot:", str(e)[:160])
                offset = u["update_id"] + 1   # after it is dealt with: a payment is never skipped by a crash
                changed("INSERT INTO kv VALUES ('offset', ?) ON CONFLICT(k) DO UPDATE SET v=excluded.v", str(offset))
        except (TgError, sqlite3.Error) as e:
            log("bot:", str(e)[:160]); stopping.wait(5)


# ---------------------------------------------------------------- the bench: the presets measured while the world sleeps

BENCH_NEEDS = ("tick_ms", "cpu_ms_per_tick", "rss_mb", "tick_ms_series", "final_counts", "vs_base")
PROGRESS = re.compile(r"bench progress (\S+) (\d+)/(\d+) (?:warmup|([\d.]+)/([\d.]+))")
BENCH_HELP = ("Как: /bench [минуты] [режимы через запятую] или /bench status.\n"
              "Режимы: " + ", ".join(BENCH_MODES) + ". Например: /bench 10 current,optimal")


def read_latest():
    try:
        return json.loads((BENCH / "latest.json").read_text())
    except (OSError, ValueError):
        return {}


def write_latest(d):
    BENCH.mkdir(parents=True, exist_ok=True); tmp = BENCH / "latest.json.tmp"
    tmp.write_text(json.dumps(d, ensure_ascii=False, indent=1)); os.replace(tmp, BENCH / "latest.json")


def recover_latest():
    """A run the service was restarted in the middle of: it is over, and the world is awake again."""
    d = read_latest()
    if d.get("state") == "running":
        write_latest({**d, "state": "failed", "why": "прерван перезапуском", "ended": int(time.time())})


def share_done(p):
    """How much of the whole run is behind, 0..1, from its progress."""
    try:
        return (p["k"] - 1 + p["minute"] / p["minutes"]) / p["n"]
    except (KeyError, TypeError, ZeroDivisionError):
        return 0.0


def bench_left(d):
    f = share_done(d.get("progress") or {})
    if f <= 0:
        return "оценки ещё нет"
    return f"~{max(1, round((time.time() - float(d.get('started') or time.time())) * (1 - f) / f / 60))} мин"


def bench_command(who, args):
    """The answer to /bench from an admin."""
    if args == ["status"]:
        return bench_status()
    got = {}
    for a in args:
        if "minutes" not in got and re.fullmatch(r"\d+(?:[.,]\d+)?", a) and float(a.replace(",", ".")) > 0:
            got["minutes"] = float(a.replace(",", "."))
        elif "modes" not in got and all(x in BENCH_MODES for x in a.lower().split(",")):
            got["modes"] = list(dict.fromkeys(a.lower().split(",")))
        else:
            return BENCH_HELP
    return start_bench(who, got.get("minutes", 30.0), got.get("modes", list(BENCH_MODES)))


def bench_status():
    d = read_latest(); state = d.get("state")
    if state == "running":
        p = d.get("progress") or {}
        return (f"Идёт замер: режим {d.get('mode')} ({p.get('k', 1)} из {p.get('n', len(d.get('modes') or []))}), "
                f"минута {float(p.get('minute') or 0):g} из {float(p.get('minutes') or d.get('minutes') or 0):g}, "
                f"осталось {bench_left(d)}. Остров спит до конца замера.")
    if state == "done":
        return bench_report(d)
    if state == "failed":
        return f"Последний замер не удался: {d.get('why') or 'причина неизвестна'}. Журнал: {d.get('log')}"
    return "Замеров ещё не было. " + BENCH_HELP


def bench_report(d):
    """Done: where the report is and each mode's CPU a tick, against the base."""
    try:
        r = json.loads(pathlib.Path(d["out"]).read_text()); base = r.get("base")
    except (OSError, ValueError, KeyError):
        return f"Замер готов, но результат не читается: {d.get('out')}"
    lines = [f"Замер готов: {d['out']}"]
    for mode, s in (r.get("summary") or {}).items():
        lines.append(f"{mode}: {s.get('cpu_ms_per_tick')} мс процессора на тик" +
                     ("" if mode == base else f", {float((s.get('vs_base') or {}).get('cpu_change_pct') or 0):+.1f}% к {base}"))
    return "\n".join(lines)


def start_bench(who, minutes, modes):
    global bench_thread
    with bench_lock:
        d = read_latest()
        if world_paused.is_set() or d.get("state") == "running":
            return f"Уже идёт: режим {d.get('mode')}, осталось {bench_left(d)}"
        at = time.strftime("%Y%m%d-%H%M%S"); out = BENCH / (at + ".json")
        try:
            write_latest({"state": "running", "mode": modes[0], "modes": modes, "minutes": minutes,
                          "progress": {"k": 1, "n": len(modes), "minute": 0.0, "minutes": minutes, "share": 0.0},
                          "started": int(time.time()), "by": who, "out": str(out), "log": str(BENCH / (at + ".log"))})
        except OSError as e:
            log("bench: not started,", type(e).__name__); return "Замер не начат: не удалось записать его состояние на сервере"
        world_paused.set()
        bench_thread = threading.Thread(target=run_bench, args=(who, minutes, modes, out), daemon=True); bench_thread.start()
    log("bench: started by an admin,", f"{minutes:g} min,", ",".join(modes))
    return (f"Замер начат: {', '.join(modes)}, по {minutes:g} мин мира на режим. Остров на это время спит и проснётся сам.\n"
            "Итог пришлю сюда, ход — /bench status")


bench_thread = None


def bench_stop_on_exit(p):
    """The service is stopping: the bench goes with it, its whole group (nice, godot)."""
    while p.poll() is None:
        if stopping.wait(1):
            try:
                os.killpg(p.pid, signal.SIGTERM)
            except OSError:
                pass
            return


def run_bench(who, minutes, modes, out):
    global world_back
    report, why = None, "замер не запустился"
    try:
        if not world_down.wait(30):
            log("bench: the world did not stop in 30 s, measuring anyway")
        home = pathlib.Path("/tmp/bench-home"); shutil.rmtree(home, ignore_errors=True); home.mkdir(parents=True)
        cmd = ["nice", "-n", "19", "stdbuf", "-oL", "godot", "--headless", "--path", str(ROOT), "--script", "res://scripts/dev/reserve_bench.gd", "--",
               "7", f"{minutes:g}", str(out), ",".join(modes)]
        with open(out.with_suffix(".log"), "w", encoding="utf-8") as journal:
            p = subprocess.Popen(cmd, env=world_env(home), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace",
                                 start_new_session=True)
            threading.Thread(target=bench_stop_on_exit, args=(p,), daemon=True).start()
            for line in p.stdout:
                journal.write(line); journal.flush()
                got = PROGRESS.search(line)
                if got:
                    k, n = int(got[2]), int(got[3]); minute = float(got[4] or 0)
                    progress = {"k": k, "n": n, "minute": minute, "minutes": minutes}
                    progress["share"] = round(share_done(progress), 4)
                    try:
                        with bench_lock:
                            write_latest({**read_latest(), "mode": got[1], "progress": progress})
                    except OSError as e:
                        log("bench: progress not written,", type(e).__name__)
            rc = p.wait()
        if stopping.is_set():
            why = "прерван остановкой сервиса"
        elif rc != 0:
            why = f"замер вышел с кодом {rc}"
        else:
            try:
                summary = json.loads(out.read_text()).get("summary") or {}
                if all(isinstance(summary.get(m), dict) and all(k in summary[m] for k in BENCH_NEEDS) for m in modes):
                    report = summary
                else:
                    why = "в результате не хватает данных"
            except (OSError, ValueError, AttributeError):
                why = "результат не записан"
    except OSError as e:
        why = f"замер не запустился ({type(e).__name__})"
    finally:
        d = {"out": str(out), "log": str(out.with_suffix(".log"))}
        try:
            with bench_lock:
                d = {**read_latest(), "state": "done" if report else "failed", "ended": int(time.time())}
                if not report:
                    d["why"] = why
                write_latest(d)
        except OSError as e:
            log("bench: state not written,", type(e).__name__)
        world_back = time.time(); world_paused.clear()   # the world wakes whatever became of the bench
    log("bench:", "done" if report else "failed - " + why)
    try:
        tg("sendMessage", chat_id=who, text=bench_report(d) if report else f"Замер не удался: {why}. Журнал: {d.get('log')}. Остров снова живёт.")
    except TgError as e:
        log("bench: not told,", str(e)[:120])


def person(init):
    """The Telegram user a Mini App's initData names, its signature and age checked, or None."""
    try:
        f = dict(urllib.parse.parse_qsl(str(init), strict_parsing=True)); sig = f.pop("hash")
        key = hmac.new(b"WebAppData", TOKEN.encode(), hashlib.sha256).digest()
        want = hmac.new(key, "\n".join(f"{k}={f[k]}" for k in sorted(f)).encode(), hashlib.sha256).hexdigest()
        if not TOKEN or not hmac.compare_digest(want, sig) or time.time() - int(f["auth_date"]) > 86400:
            return None
        u = json.loads(f["user"])
        return {"id": int(u["id"]), "name": " ".join(str(u.get("first_name") or u.get("username") or "Зритель").split())[:32]}
    except (KeyError, ValueError, TypeError):
        return None


# ---------------------------------------------------------------- the web

here, here_lock, last_say = {}, threading.Lock(), {}
now_cache = [0.0, b"", b""]


def now_json():
    """/now, made at most once a second however many ask."""
    if time.time() - now_cache[0] > 1:
        s, age = status(); t = time.time()
        with here_lock:
            for k in [k for k, at in here.items() if t - at > 45]:
                del here[k]
            watching = len(here)
        s.pop("done", None)
        s["menu"] = menu()   # in the order it is written, which the game's own JSON does not keep
        s.update(live=age < 15, map=newest_map(), bot=bot_name, watching=watching, bench=world_paused.is_set())
        raw = json.dumps(s, ensure_ascii=False).encode(); now_cache[:] = [t, raw, gzip.compress(raw, 5)]
    return now_cache[1], now_cache[2]


files = {}
# The page's own files under a number that changes with them: a new version is asked for at once, an old one is kept for ever.
BUILD = str(int(hashlib.sha256(b"".join(p.read_bytes() for p in sorted((ROOT / "web" / "assets").glob("*")))).hexdigest()[:12], 16))


def file_of(path):
    """(raw, gzipped or None, type) of a file under the web's folders, kept in memory; None when there is none."""
    kinds = {"assets": ROOT / "web" / "assets", "art": ROOT / "assets" / "sprites", "live": FEED / "live", "map": MAPS}
    if path == "/":
        p = ROOT / "web" / "index.html"
    else:
        m = re.fullmatch(r"/(assets|art|live|map)/((?:\d+/)?[A-Za-z0-9_][A-Za-z0-9_.-]*)", path)
        if not m or ".part" in path:
            return None
        p = kinds[m.group(1)] / (m.group(2).rpartition("/")[2] if m.group(1) == "assets" else m.group(2))
    if p in files:
        return files[p]
    try:
        raw = p.read_bytes()
    except OSError:
        return None
    if path == "/":
        raw = raw.replace(b'"/assets/', f'"/assets/{BUILD}/'.encode())
    kind = TYPES.get(p.suffix, "application/octet-stream")
    got = (raw, gzip.compress(raw, 6) if not kind.startswith("image/") or p.suffix == ".svg" else None, kind)
    if len(files) > 400:
        for k in list(files)[:150]:
            files.pop(k, None)
    files[p] = got
    return got


class Web(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    timeout = 30

    def log_message(self, *a):
        pass

    def answer(self, code, raw, kind="application/json", cache="no-store", gz=None):
        if gz is not None and "gzip" in (self.headers.get("Accept-Encoding") or ""):
            raw = gz
        else:
            gz = None
        self.send_response(code); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(len(raw)))
        self.send_header("Cache-Control", cache); self.send_header("X-Content-Type-Options", "nosniff"); self.send_header("Vary", "Accept-Encoding")
        if gz is not None:
            self.send_header("Content-Encoding", "gzip")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(raw)

    def say(self, code, **body):
        self.answer(code, json.dumps(body, ensure_ascii=False).encode())

    def do_GET(self):
        path = urllib.parse.urlsplit(self.path).path
        if path == "/api/health":
            age = status()[1]; t = time.time()   # asleep for a bench, or waking from it, is not ill
            ok = age < WORLD_STALE or t - START < WORLD_GRACE or world_paused.is_set() or t - world_back < WORLD_GRACE
            return self.say(200 if ok else 503, ok=ok, world_age=round(min(age, 1e6), 1))
        if path == "/now":
            raw, gz = now_json(); return self.answer(200, raw, cache="public, max-age=1", gz=gz)
        got = file_of(path)
        if not got:
            return self.answer(404, b"{}", cache="no-store")
        for ever in ("/live/", "/map/", f"/assets/{BUILD}/"):
            if path.startswith(ever):
                return self.answer(200, got[0], got[2], "public, max-age=31536000, immutable", got[1])
        self.answer(200, got[0], got[2], "no-cache" if path == "/" else "public, max-age=300", got[1])

    do_HEAD = do_GET

    def do_POST(self):
        try:
            n = int(self.headers.get("Content-Length") or 0)
            body = json.loads(self.rfile.read(n)) if 0 < n <= 16384 else {}
            assert isinstance(body, dict)
        except (ValueError, AssertionError, OSError):
            self.close_connection = True; return self.say(400, error="Не понял запрос")
        if self.path == "/api/here":
            with here_lock:
                if len(here) < 200000:
                    here[str(body.get("id"))[:24]] = time.time()
            return self.say(200)
        who = person(body.get("init"))
        if not who:
            return self.say(401, error="Откройте остров в Telegram", bot=bot_name)
        if self.path == "/api/say":
            text = str(body.get("text") or "").strip()
            if not SAY.fullmatch(text):
                return self.say(400, error="Такой команды нет")
            if time.time() - last_say.get(who["id"], 0) < 1.5:
                return self.say(429, error="Чуть медленнее")
            last_say[who["id"]] = time.time()
            try:
                to_world({"platform": "telegram", "user_id": str(who["id"]), "user": who["name"], "text": text})
            except OSError:
                return self.say(503, error="Остров обновляется, минуту")
            return self.say(200, ok=True)
        if self.path in ("/api/invoice", "/api/gift"):
            power, species, it = item_of(body)
            if not power:
                return self.say(400, error=species)
            gift = self.path == "/api/gift"
            if gift and who["id"] not in ADMINS:
                return self.say(403, error="Только для админов")
            oid = secrets.token_hex(8)
            changed("INSERT INTO orders (id, uid, name, power, species, stars, state, gift, made, paid) VALUES (?,?,?,?,?,?,?,?,?,?)", oid, who["id"], who["name"],
                    power, species, int(it["stars"]), "paid" if gift else "new", int(gift), time.time(), time.time() if gift else None)
            if gift:
                return self.say(200, ok=True, id=oid)
            try:
                link = tg("createInvoiceLink", title=it["label"], description=it["note"][:1].upper() + it["note"][1:], payload=oid, currency="XTR",
                          prices=[{"label": it["label"], "amount": int(it["stars"])}])
            except TgError as e:
                log("invoice:", str(e)[:160]); return self.say(502, error="Telegram не ответил, попробуйте ещё раз")
            return self.say(200, link=link, id=oid)
        if self.path == "/api/me":
            return self.say(200, admin=who["id"] in ADMINS, name=who["name"])
        self.say(404, error="Нет такого")


class Server(ThreadingHTTPServer):
    daemon_threads = True
    request_queue_size = 512


def main():
    for d in (DATA, FEED, MAPS):
        d.mkdir(parents=True, exist_ok=True)
    open_db(); recover_latest()
    signal.signal(signal.SIGTERM, lambda *_: (stopping.set(), threading.Thread(target=web.shutdown).start()))
    web = Server(("0.0.0.0", PORT), Web)
    keepers = [threading.Thread(target=f, daemon=True) for f in (keep_world, keep_map, run_bot, settle_orders)]
    for t in keepers:
        t.start()
    log("web: port", PORT); web.serve_forever()
    keepers[0].join(8)


if __name__ == "__main__":
    sys.exit(main())
