#!/usr/bin/env python3
"""/bench against stand-ins: a fake Telegram, a fake Godot, a data folder of its own. With a real `godot` on
PATH one short bench runs for real as well (two modes, a minute each, after the warm-up).

Run:  python3 server/test_bench.py
"""
import json, os, pathlib, shutil, sys, tempfile, threading, time, unittest

DATA = tempfile.mkdtemp(prefix="bench-test-")
os.environ["DATA_DIR"] = DATA
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import main  # noqa: E402

ADMIN, STRANGER = 111, 222


def message(text, who):
    return {"update_id": 1, "message": {"chat": {"id": who, "type": "private"}, "from": {"id": who}, "text": text}}


class FakeBench:
    """Godot running the bench: says where it is, then waits to be let go."""
    made, live = [], []

    def __init__(self, cmd, **kw):
        FakeBench.made.append(cmd); FakeBench.live.append(self); self.pid = 999999; self.returncode = None
        self.go = threading.Event(); self.stdout = self.lines()

    def lines(self):
        yield "bench progress current 1/2 warmup\n"
        yield "bench progress current 1/2 0.50/1.00\n"
        self.go.wait(20)

    def poll(self):
        return self.returncode

    def wait(self, timeout=None):
        self.go.wait(20); self.returncode = 1; return 1


class FakeWorld:
    """The live world: runs until it is asked to stop."""
    made = []

    def __init__(self, cmd, **kw):
        FakeWorld.made.append(self); self.terminated = False; self.returncode = None

    def poll(self):
        return self.returncode

    def terminate(self):
        self.terminated = True; self.returncode = 0

    def kill(self):
        self.returncode = -9

    def wait(self, timeout=None):
        return self.returncode


class Bench(unittest.TestCase):
    def setUp(self):
        shutil.rmtree(main.BENCH, ignore_errors=True)
        main.ADMINS.clear(); main.ADMINS.add(ADMIN)
        main.stopping.clear(); main.world_paused.clear(); main.world_down.clear()
        self.said = []; self.real_tg, self.real_popen = main.tg, main.subprocess.Popen
        main.tg = lambda method, _timeout=20, **kw: self.said.append((method, kw)) or {}

    def tearDown(self):
        main.tg, main.subprocess.Popen = self.real_tg, self.real_popen
        main.stopping.clear(); main.world_paused.clear(); main.world_down.clear()

    def answers(self, who):
        return [kw["text"] for method, kw in self.said if method == "sendMessage" and kw["chat_id"] == who]

    def test_latest_is_written_whole_and_a_restart_ends_a_run(self):
        main.write_latest({"state": "running", "mode": "norm"})
        self.assertFalse((main.BENCH / "latest.json.tmp").exists())
        main.recover_latest()
        d = main.read_latest()
        self.assertEqual((d["state"], d["why"], d["mode"]), ("failed", "прерван перезапуском", "norm"))
        self.assertIn("ended", d)

    def test_only_admins_and_a_hint_for_wrong_words(self):
        main.on_update(message("/bench", STRANGER))
        self.assertEqual(self.answers(STRANGER), ["Только для админов"])
        for wrong in ("/bench soon", "/bench 0", "/bench 10 fast", "/bench 10 optimal 5", "/bench -3"):
            main.on_update(message(wrong, ADMIN))
        self.assertEqual(self.answers(ADMIN), [main.BENCH_HELP] * 5)
        self.assertFalse(main.world_paused.is_set())
        main.on_update(message("/bench status", ADMIN))
        self.assertIn("Замеров ещё не было", self.answers(ADMIN)[-1])

    def test_two_benches_start_one_run_and_the_world_wakes_after_it_fails(self):
        FakeBench.made, FakeBench.live = [], []; main.subprocess.Popen = FakeBench; main.world_down.set()
        main.on_update(message("/bench 1 current,optimal", ADMIN))
        self.assertTrue(main.world_paused.is_set())
        for _ in range(100):
            if main.read_latest().get("progress", {}).get("minute") == 0.5:
                break
            time.sleep(0.05)
        main.on_update(message("/bench", ADMIN))
        main.on_update(message("/bench status", ADMIN))
        said = self.answers(ADMIN)
        self.assertIn("Замер начат", said[0])
        self.assertTrue(said[1].startswith("Уже идёт: режим current, осталось ~"), said[1])
        self.assertIn("минута 0.5 из 1", said[2])
        self.assertEqual(len(FakeBench.made), 1)
        cmd = FakeBench.made[0]
        self.assertEqual(cmd[:3], ["nice", "-n", "19"])
        self.assertEqual(cmd[cmd.index("--") + 1:], ["7", "1", main.read_latest()["out"], "current,optimal"])
        for fake in FakeBench.live:   # the fake Godot ends, with code 1
            fake.go.set()
        main.bench_thread.join(10)
        d = main.read_latest()
        self.assertEqual(d["state"], "failed")
        self.assertIn("кодом 1", d["why"])
        self.assertFalse(main.world_paused.is_set())
        self.assertIn("Замер не удался", self.answers(ADMIN)[-1])
        self.assertTrue(pathlib.Path(d["log"]).read_text().startswith("bench progress current 1/2 warmup"))

    def test_keep_world_puts_the_world_to_sleep(self):
        FakeWorld.made = []; main.subprocess.Popen = FakeWorld
        keeper = threading.Thread(target=main.keep_world, daemon=True); keeper.start()
        for _ in range(100):
            if FakeWorld.made:
                break
            time.sleep(0.05)
        main.world_paused.set()
        self.assertTrue(main.world_down.wait(10))
        self.assertTrue(FakeWorld.made[0].terminated)
        self.assertEqual(len(FakeWorld.made), 1)
        main.stopping.set(); keeper.join(5)

    @unittest.skipUnless(shutil.which("godot"), "no godot on PATH")
    def test_a_real_bench(self):
        main.world_down.set()
        main.start_bench(ADMIN, 1.0, ["current", "optimal"])
        main.bench_thread.join(3600)
        d = main.read_latest()
        self.assertEqual(d["state"], "done", d.get("why"))
        summary = json.loads(pathlib.Path(d["out"]).read_text())["summary"]
        for mode in ("current", "optimal"):
            for key in main.BENCH_NEEDS:
                self.assertIn(key, summary[mode])
            self.assertGreaterEqual(len(summary[mode]["tick_ms_series"]), 6)
        journal = pathlib.Path(d["log"]).read_text()
        self.assertIn("bench progress current 1/2 warmup", journal)
        self.assertIn("bench progress optimal 2/2 1.00/1.00", journal)
        self.assertIn("optimal:", self.answers(ADMIN)[-1])


if __name__ == "__main__":
    try:
        unittest.main()
    finally:
        shutil.rmtree(DATA, ignore_errors=True)
