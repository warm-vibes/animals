// The page about the viewer. The world, its pictures and its music are the Rust in island_web (WASM); this
// fetches the feed for it, puts its frames on the canvas, plays its sound, and is the buttons.
import init, { Viewer } from './island_web.js'
import { openDoor, wanted } from './door.js'
import { openDesk } from './desk.js'
import { startLetters } from './letters.js'
import { openTon, resumeTon, takesTon } from './ton.js'

// A private preview may be tried with no Telegram: its address ends with #dev=<its key>, kept for the next visit.
let devKey = (location.hash.match(/dev=([\w-]+)/) || [])[1] || ''
try { if (devKey) { localStorage.setItem('dev', devKey); history.replaceState(null, '', location.pathname) } else devKey = localStorage.getItem('dev') || '' } catch (_) {}
// The key is read once, as the page opens: its link opened again over an open page is taken as a new visit.
addEventListener('hashchange', () => { if (/dev=/.test(location.hash)) location.reload() })
const real = window.Telegram && window.Telegram.WebApp && window.Telegram.WebApp.initData ? window.Telegram.WebApp : null
const tg = real || (devKey ? { initData: `dev:${devKey}`, HapticFeedback: { selectionChanged() {}, notificationOccurred() {} }, openInvoice: (_, then) => then('paid'), ready() {}, expand() {} } : null)
const $ = id => document.getElementById(id)
const canvas = $('world'), g = canvas.getContext('2d', { alpha: false })
const SEASON = ['Весна', 'Лето', 'Осень', 'Зима']
const pause = ms => new Promise(r => setTimeout(r, ms))
const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

// ---------------------------------------------------------------- the viewer, and the game's pictures handed to it
// All that the first frame needs is asked for at once: how the world is, the pictures, and the viewer, which the
// browser compiles while it is still coming. The feed waits for none of the pictures, only the drawing does.
let asked = fetch('/now')
asked.catch(() => {})
const ART = ['herbivore', 'predator', 'wolf', 'hare', 'scavenger'].flatMap(k => [`${k}_atlas`, `${k}_carcass_atlas`]).concat(['shadow', 'props_atlas'])
const pictures = ART.map(async name => {
  const picture = new Image()
  for (;;) try { picture.src = `/art/${name}.png`; await picture.decode(); break } catch (_) { await pause(1500); picture.src = '' }
  const c = document.createElement('canvas'); c.width = picture.naturalWidth; c.height = picture.naturalHeight
  const x = c.getContext('2d'); x.drawImage(picture, 0, 0)
  return [name, c.width, c.height, x.getImageData(0, 0, c.width, c.height).data]
})
const wasm = await init()
const viewer = new Viewer()
for (const picture of pictures) picture.then(all => viewer.picture(...all))

// ---------------------------------------------------------------- the feed
// At the newest of the feed a stretch comes every two seconds: once the next one has been asked for too early,
// each is asked for just as it is due, so a viewer costs the server one request a stretch and not six.
let state = null, next = 0, misses = 0, gotAt = 0, atTip = false
async function readNow() {
  const said = asked || fetch('/now'); asked = null
  try { state = await (await said).json(); showState() } catch (e) { $('live').classList.add('off') }
}
async function feed() {
  for (;;) {
    try {
      if (!next) { if (!state || !state.live) { await pause(state ? 1000 : 60); continue }; next = Math.max(state.seq - 2, state.first || 0) }
      if (viewer.ahead() > 9 && !document.hidden) { await pause(300); continue }
      if (atTip && performance.now() - gotAt > 4500) atTip = false // fell behind (a sleeping phone): catch up at once
      if (atTip) { const early = gotAt + 1900 - performance.now(); if (early > 0) await pause(early) }
      // `next` may be put to 0 from outside while this one is being fetched, and is then left so.
      const n = next; if (!n) continue
      const beat = await fetch(`/live/${n}/beat.json`)
      if (beat.status === 404) { atTip = true; if (++misses > 14 || n < (state.first || 0)) { next = 0; misses = 0; atTip = false; await readNow() }; await pause(350); continue }
      if (!beat.ok) throw new Error(beat.status)
      const wanted = viewer.beat(await beat.text())
      await Promise.all(wanted.split(' ').filter(Boolean).map(async name => {
        const r = await fetch(`/live/${n}/${name}.json`); if (!r.ok) return
        const [x, y] = name.split('_').map(Number); viewer.patch(x, y, await r.text())
      }))
      viewer.lay(); if (next === n) next++; misses = 0; gotAt = performance.now()
    } catch (e) {
      if (++misses > 5) { next = 0; misses = 0; atTip = false; await readNow() }
      await pause(misses < 3 ? 350 : 900)
    }
  }
}

// ---------------------------------------------------------------- the picture
// Drawn at up to twice the page's pixels, less on a device whose frames take over QUICK milliseconds without any
// painting. The ground new to the view is painted a few tiles a frame, `room` of them, and that is timed apart:
// more each time it took little or the frame was still quick, fewer when it was the painting that held the frame
// up, and never under three. So a fast phone fills a wide view at once, and one slow for another reason still fills it.
const QUICK = 12
let room = 3, drawing = false
let scale = Math.min(2, window.devicePixelRatio || 1), last = performance.now(), slow = 0, frames = 0, labels = [], far = false
function size() { canvas.width = Math.round(innerWidth * scale); canvas.height = Math.round(innerHeight * scale); viewer.resize(canvas.width, canvas.height) }
addEventListener('resize', size); size()
function draw(t) {
  requestAnimationFrame(draw)
  const dt = Math.min(.1, (t - last) / 1000); last = t
  const begun = performance.now(), painted = viewer.paint(Math.floor(room)), painting = performance.now() - begun
  const told = viewer.draw(dt, state && state.live === false ? .3 : 1)
  sound()
  if (!told) return
  // The pictures were long in coming and the feed did not wait for them: it goes on from the newest.
  if (!drawing) { drawing = true; if (performance.now() - gotAt > 5000) next = 0 }
  const view = new Uint8ClampedArray(wasm.memory.buffer, viewer.pixels(), viewer.pixels_len())
  g.putImageData(new ImageData(view, canvas.width, canvas.height), 0, 0)
  const cost = performance.now() - begun
  slow = slow * .95 + (cost - painting) * .05
  if (cost > QUICK && painting > 4) room = Math.max(3, room * .7)
  else if (painted >= Math.floor(room) && (painting < 4 || cost < QUICK - 2)) room = Math.min(12, room + 1)
  if (++frames % 120 === 0 && slow > QUICK && scale > 1) { scale = Math.max(1, scale - .5); size() }
  const now = JSON.parse(told)
  far = now.far; $('back').hidden = !now.free; $('map').hidden = now.far
  $('scale').hidden = !now.free; $('scale').textContent = ['зверь', 'стая', 'долина', 'вся земля'][now.scale]
  while (labels.length < now.labels.length) { const s = document.createElement('span'); $('labels').append(s); labels.push(s) }
  labels.forEach((s, i) => { const l = now.labels[i]; s.hidden = !l; if (!l) return
    s.style.left = `${l.x / scale}px`; s.style.top = `${l.y / scale - 4}px`; s.className = l.ward ? 'ward' : ''
    if (s.dataset.t !== l.name + l.ward) { s.dataset.t = l.name + l.ward; s.textContent = l.name; if (l.ward) { const w = document.createElement('small'); w.textContent = l.ward; s.prepend(w) } } })
  for (const [kind, text, extra] of now.said) say(kind, text, extra)
  $('wait').classList.add('gone')
}

// ---------------------------------------------------------------- the music: made in the viewer, a twentieth of a second at a time
// It is made between the frames of the picture, so one piece a frame is enough once a little is ready: more at
// once would hold a slow phone's picture up. Its time is counted as the frame's.
let audio = null, soundAt = 0
const ready = () => soundAt - audio.currentTime
function sound() {
  if (!audio || audio.state !== 'running') return
  while (ready() < .6) {
    const n = 2205, enough = ready() > .15, mixed = viewer.sound(n), buffer = audio.createBuffer(2, n, 44100), l = buffer.getChannelData(0), r = buffer.getChannelData(1)
    for (let i = 0; i < n; i++) { l[i] = mixed[i * 2]; r[i] = mixed[i * 2 + 1] }
    const source = audio.createBufferSource(); source.buffer = buffer; source.connect(audio.destination)
    soundAt = Math.max(soundAt, audio.currentTime + .05); source.start(soundAt); soundAt += n / 44100
    if (enough && !document.hidden) break
  }
}
// On unless the viewer has turned it off: it starts at once where the place allows (Telegram does), and
// otherwise at the first touch of anything, which is as soon as a browser lets a page make a sound.
let muted = false
try { muted = localStorage.getItem('muted') === '1' } catch (_) {}
function shown() { $('sound').textContent = muted || !audio || audio.state !== 'running' ? '🔇' : '🔊' }
async function wake() {
  if (muted) return
  if (!audio) { audio = new (window.AudioContext || window.webkitAudioContext)({ sampleRate: 44100 }); audio.onstatechange = shown; setInterval(() => { if (document.hidden || ready() < .15) sound() }, 150) }
  if (audio.state !== 'running') try { await audio.resume() } catch (_) {}
  shown()
}
$('sound').onclick = async event => {
  event.stopPropagation()
  if (audio && audio.state === 'running') { muted = true; await audio.suspend() } else { muted = false; await wake() }
  try { localStorage.setItem('muted', muted ? '1' : '0') } catch (_) {}
  shown()
}
for (const touch of ['pointerdown', 'keydown', 'touchend']) addEventListener(touch, wake, { capture: true, passive: true })
wake()

// ---------------------------------------------------------------- what is said over the picture
let capTimer, banTimer
function say(kind, text, extra) {
  if (kind === 'cap') { const c = $('caption'); c.textContent = text; c.hidden = !text || !$('card').hidden; clearTimeout(capTimer); capTimer = setTimeout(() => c.hidden = true, 1000 * Math.max(4, +extra)); return }
  const b = $('banner'); b.hidden = true; void b.offsetWidth; b.textContent = text; b.className = 'banner ' + extra; b.hidden = false
  clearTimeout(banTimer); banTimer = setTimeout(() => b.hidden = true, 6000)
  // 'line' is the island's own story: it is shown, and no phone shakes for it every half a minute.
  if (tg && kind !== 'line' && extra !== 'plain') tg.HapticFeedback.notificationOccurred(['good', 'gold', 'evolve', 'wonder'].includes(extra) ? 'success' : 'warning')
}
function toast(text) { const t = $('toast'); t.textContent = text; t.hidden = false; clearTimeout(toast.t); toast.t = setTimeout(() => t.hidden = true, Math.max(3400, text.length * 70)) }

let team = -1, voted = -1, voteKey = '', built = false, me = {}
function showState() {
  $('live').classList.toggle('off', !state.live)
  if (!built && state.menu.length) { built = true
    $('counts').replaceChildren(...state.kinds.map((k, n) => { const b = document.createElement('button'), i = document.createElement('i'), c = document.createElement('span')
      i.style.backgroundImage = `url(/art/${k.art}_atlas.png)`; b.append(i, c); b.setAttribute('aria-label', k.many); b.onclick = () => cheer(n, k); return b }))
    for (const it of state.menu) { const b = document.createElement('button'); b.innerHTML = '<span></span><span class="stars"></span>'
      b.children[0].textContent = it.label; b.children[1].textContent = `${it.stars} ⭐`; b.dataset.power = it.id; b.onclick = () => openItem(state.menu.find(i => i.id === it.id) || it); $(it.good ? 'good' : 'ill').append(b) } }
  // The admins may change a price while the page is open: its button says so at once.
  for (const it of state.menu) { const s = document.querySelector(`[data-power="${it.id}"] .stars`), price = `${it.stars} ⭐`; if (s && s.textContent !== price) s.textContent = price }
  ;[...$('counts').children].forEach((b, n) => { const c = state.counts[n]; b.children[1].textContent = c; b.classList.toggle('low', c < 6); b.classList.toggle('mine', team === n) })
  const mood = $('mood'); mood.className = 'mood' + (state.stage === 1 ? ' gold' : state.stage === 2 ? ' hell' : '')
  mood.children[0].style.width = `${state.mood}%`; mood.children[1].textContent = state.stage === 1 ? 'ЗОЛОТОЙ ВЕК' : state.stage === 2 ? 'АД' : `гармония ${state.mood}%`
  $('sky').textContent = `${SEASON[state.season]}, год ${state.year} · ${state.breeds && state.breeds.length && Date.now() % 16000 < 8000 ? state.breeds[0] : `мир №${state.number}`}` + (state.watching > 1 ? ` · смотрят ${state.watching}` : '')
  const box = $('vote'), v = state.vote, key = v ? v[1].map(c => c[0]).join() : ''
  if (key !== voteKey) { voteKey = key; voted = -1; box.replaceChildren(...(v ? v[1] : []).map(([name], n) => { const b = document.createElement('button')
    b.append(name, document.createElement('b')); b.onclick = async () => { if (await ask('vote', { choice: n })) { voted = n; showState() } }; return b })) }
  if (v) [...box.children].forEach((b, n) => { b.lastChild.textContent = v[1][n][1] || ''; b.classList.toggle('mine', voted === n) })
  else box.textContent = `Голосование за погоду через ${clock(state.next_vote)}`
}

// ---------------------------------------------------------------- what a viewer may do
// Telegram signs who the viewer is when the island is opened, and the server takes its word for a day. A page
// open for longer is refused once (401), and from then on says why at each tap without asking the server again:
// only opening the island anew brings a fresh signature. The picture and the music need none and go on.
let stale = ''
async function post(what, body) {
  if (stale) return { error: stale }
  try {
    const r = await fetch(`/api/${what}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ init: tg ? tg.initData : '', ...body }) }), said = await r.json()
    if (r.status === 401) { stale = said.error || 'Закрой остров и открой его заново'; return { error: stale } }
    return said
  } catch (e) { return { error: 'Нет связи, попробуй ещё раз' } }
}
// On the plain page an act opens the way into Telegram, and never leaves the page by itself; `want` goes along.
function needTelegram(want) { if (tg) return false; openDoor($('sheet'), state, want); return true }
// Come by a link that carried an act: its sheet is opened, or a card with the one button that does it. Never done by
// the link alone: anyone can make a link and spread it, and the one animal a viewer cares for is theirs to choose.
async function arrive([what, a, b]) {
  if (!what) return
  if (!state) await readNow()
  if (!state) return
  const power = what === 'p' && state.menu.find(i => i.id === a)
  if (power) openItem(power, b)
  else if (what === 'c' && state.kinds[a]) propose('Поболеем вместе?', state.kinds[a].many, 'Болеть', () => cheer(+a, state.kinds[a]))
  else if (what === 'a' && +a === state.number) propose('Зверь ждёт тебя', 'опека бесплатна', 'Опекать', async () => { if (await ask('adopt', { id: +b })) toast('Зверь теперь под твоей опекой') })
}
function propose(text, note, word, act) {
  const card = $('card'), box = document.createElement('div'), small = document.createElement('small'), b = document.createElement('button')
  $('caption').hidden = true; box.textContent = text; small.textContent = note; box.append(small)
  b.textContent = word; b.onclick = () => { card.hidden = true; act() }
  card.replaceChildren(box, b); card.hidden = false
  clearTimeout(card.t); card.t = setTimeout(() => card.hidden = true, 30000)
}
async function ask(what, body, want) {
  if (needTelegram(want || what)) return false
  const r = await post(what, body); if (r.error) { toast(r.error); return false }
  tg.HapticFeedback.selectionChanged(); return true
}
async function cheer(n, k) { if (await ask('cheer', { kind: n }, `c_${n}`)) { team = n; showState(); toast(`Ты болеешь: ${k.many}. Самым дружным раз в 5 минут достаётся выводок`) } }
function openItem(it, chosen) {
  const sheet = $('sheet'), box = document.createElement('div'); let kind = -1
  box.innerHTML = '<h2></h2><p></p>'; box.children[0].textContent = it.label; box.children[1].textContent = it.note
  const go = document.createElement('button'); go.className = 'go' + (it.good ? '' : ' ill'); go.textContent = `${it.good ? 'Сделать' : 'Устроить'} за ${it.stars} ⭐`
  const free = document.createElement('button'); free.className = 'go'; free.textContent = 'Бесплатно (админ)'
  // On the plain page alone, and nowhere within Telegram: there the island is paid for in Stars.
  const coin = document.createElement('button'); coin.className = 'go'; coin.textContent = 'Криптой'; coin.onclick = () => openTon(sheet, state, it, kind, toast)
  if (it.of_a_kind) { const kinds = document.createElement('div'); kinds.className = 'kinds'
    state.kinds.forEach((k, n) => { const b = document.createElement('button'), i = document.createElement('i')
      i.style.backgroundImage = `url(/art/${k.art}_atlas.png)`; b.append(i, k.many); b.disabled = it.id !== 'ark' && !state.counts[n]
      b.onclick = () => { kind = n; for (const o of kinds.children) o.classList.toggle('on', o === b); go.disabled = free.disabled = coin.disabled = false }; kinds.append(b) })
    box.append(kinds); go.disabled = !!tg; free.disabled = coin.disabled = true; if (kinds.children[chosen]) kinds.children[chosen].click() }
  const body = () => ({ power: it.id, ...(kind >= 0 ? { kind } : {}) })
  go.onclick = async () => {
    if (needTelegram(`p_${it.id}${kind >= 0 ? `_${kind}` : ''}`)) return
    go.disabled = true; const r = await post('invoice', body()); go.disabled = false
    if (r.error) return toast(r.error)
    tg.openInvoice(r.link, st => { if (st === 'paid') { sheet.hidden = true; toast('Принято. Смотри на остров') } else if (st === 'failed') toast('Оплата не прошла, звёзды на месте') })
  }
  free.onclick = async () => { const r = await post('gift', body()); if (r.error) return toast(r.error); sheet.hidden = true }
  box.append(go); if (!tg && takesTon(state)) box.append(coin); if (me.admin) box.append(free)
  sheet.replaceChildren(box); sheet.hidden = false; sheet.onclick = e => { if (e.target === sheet) sheet.hidden = true }
}
// Admins: where the video goes, and what the world has earned.
async function openStreams() {
  const sheet = $('sheet'), box = document.createElement('div'), now = await post('streams', {})
  if (now.error) return toast(now.error)
  const going = r => `Видео идёт на: ${(r.targets || []).join(', ') || 'никуда'}`
  box.innerHTML = '<h2>Эфир</h2><p></p><label class="check"><input type="checkbox"><span></span></label><p></p><textarea placeholder="rtmp://a.rtmp.youtube.com/live2/КЛЮЧ&#10;rtmps://live.twitch.tv/app/КЛЮЧ"></textarea>'
  const [, earned, open, hint, field] = box.children, tick = open.firstChild
  earned.textContent = `Заработано: ${me.earned ? me.earned.stars : 0} ⭐ за ${me.earned ? me.earned.orders : 0} вмешательств. ${going(now)}.`
  // The player's switch acts at once and by itself, and says so: it stands above the field, apart from its button.
  tick.checked = !!now.open; open.lastChild.textContent = 'Плеер по ссылке /tv/live.m3u8: делать видео и без трансляций, пока его кто-то смотрит. Применяется сразу, «Сохранить» для этого не нужно'
  tick.onchange = async () => { const r = await post('streams', { open: tick.checked }); if (r.error) { tick.checked = !tick.checked; return toast(r.error) }; toast(r.open ? 'Плеер открыт' : 'Плеер закрыт') }
  hint.textContent = 'Новые адреса трансляции с ключом, по одному в строке. «Сохранить» заменит ими нынешние, и видео пойдёт туда сразу.'
  // The field's lines go as they stand, the empty ones too, so that a line not taken is named by its number in
  // the field: the server never says a key back. With one line not taken nothing is changed, and the sheet stays.
  const set = async targets => {
    const r = await post('streams', { targets }); if (r.error) return toast(r.error)
    if ((r.refused || []).length) return toast(`Ничего не изменено: не приняты строки ${r.refused.join(', ')}. Адрес начинается с rtmp:// или rtmps://, без пробелов и кавычек, адресов не больше шести`)
    sheet.hidden = true; toast(going(r))
  }
  // Keys are never shown back, so the field opens empty: saved so, it would end every broadcast. From an empty
  // field nothing is saved, and turning the streams off is a button of its own, pressed twice.
  const save = document.createElement('button'); save.className = 'go'; save.textContent = 'Сохранить'; save.disabled = true
  field.oninput = () => { save.disabled = !field.value.trim() }
  save.onclick = () => set(field.value.split('\n'))
  box.append(save)
  if ((now.targets || []).length) { const off = document.createElement('button'); off.className = 'go'; off.textContent = 'Выключить трансляции'
    off.onclick = () => { if (off.dataset.sure) return set([]); off.dataset.sure = '1'; off.textContent = 'Точно выключить? Нажми ещё раз' }; box.append(off) }
  sheet.replaceChildren(box); sheet.hidden = false; sheet.onclick = e => { if (e.target === sheet) sheet.hidden = true }
  openDesk(box, post, toast)
}

// A drag moves the viewer's own camera, a pinch or the wheel draws it nearer; a tap picks an animal.
const fingers = new Map(); let moved = 0, spread = 0
canvas.addEventListener('pointerdown', e => { fingers.set(e.pointerId, [e.clientX, e.clientY]); moved = 0; spread = 0; canvas.setPointerCapture(e.pointerId) })
canvas.addEventListener('pointermove', e => {
  const was = fingers.get(e.pointerId); if (!was) return
  fingers.set(e.pointerId, [e.clientX, e.clientY])
  if (fingers.size === 2) { const [a, b] = [...fingers.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1])
    if (spread) viewer.roam(0, 0, d / spread, (a[0] + b[0]) / 2 * scale, (a[1] + b[1]) / 2 * scale); spread = d; moved = 99; return }
  const dx = e.clientX - was[0], dy = e.clientY - was[1]; moved += Math.abs(dx) + Math.abs(dy)
  if (moved > 8) viewer.roam(dx * scale, dy * scale, 1, 0, 0)
})
const lift = e => { fingers.delete(e.pointerId); if (moved <= 8 && e.type === 'pointerup') tap(e) }
canvas.addEventListener('pointerup', lift); canvas.addEventListener('pointercancel', lift)
canvas.addEventListener('wheel', e => { e.preventDefault(); viewer.roam(0, 0, e.deltaY < 0 ? 1.12 : .89, e.clientX * scale, e.clientY * scale) }, { passive: false })
$('back').onclick = () => { viewer.follow(); fill() }
$('map').onclick = () => viewer.map()
// A camera that has moved lacks the animals of where it now is, and one that has just set out those of where it
// is bound: they are fetched for the stretches already laid, a dozen at a time with a breath between, for the
// server is a small one, till nothing is lacking or what is lacking does not come.
let filling = false
async function fill() {
  if (filling) return
  filling = true
  for (let lacks = viewer.missing(), before = ''; lacks && lacks !== before; before = lacks, lacks = viewer.missing()) {
    await Promise.all(lacks.split(' ').map(async word => {
      const [n, name] = word.split('/'), [x, y] = name.split('_').map(Number); let body = ''
      try { const r = await fetch(`/live/${n}/${name}.json`); if (r.ok) body = await r.text() } catch (_) {}
      viewer.late(+n, x, y, body)
    }))
    await pause(100)
  }
  filling = false
}
setInterval(fill, 350)
let tapped = 0
function tap(e) {
  const twice = performance.now() - tapped < 320; tapped = performance.now()
  // From far off a tap flies down to a herd; twice in one place draws the world nearer.
  if (viewer.descend(e.clientX * scale, e.clientY * scale)) return fill()
  if (twice) { $('card').hidden = true; viewer.nearer(e.clientX * scale, e.clientY * scale); return fill() }
  // Something hidden may be there: the server says what, and whether this viewer is the first to find it.
  const secret = viewer.secret?.(e.clientX * scale, e.clientY * scale)
  if (secret) post('find', JSON.parse(secret)).then(r => { if (r.ok) toast(r.text) }).catch(() => {})
  const found = viewer.tap(e.clientX * scale, e.clientY * scale), card = $('card'); card.hidden = !found; if (!found) return
  const a = JSON.parse(found), box = document.createElement('div'), small = document.createElement('small'), b = document.createElement('button')
  $('caption').hidden = true; box.textContent = a.name; small.textContent = a.kind + (a.ward ? `, опекает ${a.ward}` : ''); box.append(small); card.replaceChildren(box)
  if (!a.ward) { b.textContent = 'Опекать'; b.onclick = async () => { if (await ask('adopt', { id: a.id }, `a_${state.number}_${a.id}`)) { card.hidden = true; toast(`${a.name} теперь под твоей опекой`) } }; card.append(b) }
  clearTimeout(card.t); card.t = setTimeout(() => card.hidden = true, 9000)
}

if (tg) {
  tg.ready(); tg.expand(); try { tg.disableVerticalSwipes(); tg.setHeaderColor('#1f3d63'); tg.setBackgroundColor('#1f3d63') } catch (e) { /* an older Telegram */ }
  post('me', { tz: -new Date().getTimezoneOffset() }).then(r => { me = r; arrive(wanted(tg)); if (!r.error) startLetters(tg, post, toast, !!(r.letters && r.letters.ask)); if (r.error && !real) toast(r.error); if (r.admin) { const b = document.createElement('button'); b.textContent = '📡'; b.setAttribute('aria-label', 'Эфир'); b.onclick = openStreams; document.querySelector('.side').append(b) } })
}
const myId = (Math.random().toString(36).slice(2) + Date.now().toString(36)).slice(0, 24)
const beat = () => { if (!document.hidden) fetch('/api/here', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ id: myId, init: tg ? tg.initData : '' }) }).catch(() => {}) }
document.addEventListener('visibilitychange', () => { if (!document.hidden) { next = 0; last = performance.now(); readNow(); beat() } })
if (!tg) resumeTon($('sheet'), toast)
// The video's code for those who pay in TON leads here.
if (location.hash === '#ton') readNow().then(() => { if (!tg && takesTon(state)) toast('Выбери силу внизу и нажми «Криптой»') })
readNow(); setInterval(() => document.hidden || readNow(), 2000); beat(); setInterval(beat, 25000); feed(); requestAnimationFrame(draw)
