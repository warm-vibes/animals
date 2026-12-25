'use strict'
// The viewer of the living reserve. The server sends where the animals are, a few times a second, in small
// files that never change (/live/<n>.json); this draws the world from them at the screen's own rate: the map's
// tiles, the game's sprites gliding between two looks, the light and the weather.
const tg = window.Telegram && window.Telegram.WebApp && window.Telegram.WebApp.initData ? window.Telegram.WebApp : null
const $ = id => document.getElementById(id)
const canvas = $('world'), g = canvas.getContext('2d', { alpha: false })
const KIND = [
  { id: 'herbivore', all: 'Олени', team: '!олени', scale: .85, stride: 26, z: 0, walk: 6, run: 6 },
  { id: 'predator', all: 'Лисы', team: '!лисы', scale: .72, stride: 30, z: 2, walk: 6, run: 6 },
  { id: 'wolf', all: 'Волки', team: '!волки', scale: .92, stride: 36, z: 2, walk: 6, run: 6 },
  { id: 'hare', all: 'Зайцы', team: '!зайцы', scale: .6, stride: 22, z: 1, walk: 5, run: 6 },
  { id: 'scavenger', all: 'Тетерева', team: '', scale: .7, stride: 18, z: 1, walk: 6, run: 6 }]
const ONE = { herbivore: 'олень', predator: 'лиса', wolf: 'волк', hare: 'заяц', scavenger: 'тетерев' }
const ROW = { idle: 0, walk: 4, run: 8, eat: 12 }, CELL = 3, FRAME = 32
const SEASON = { spring: 'Весна', summer: 'Лето', autumn: 'Осень', winter: 'Зима' }
const art = src => { const i = new Image(); i.decoding = 'async'; i.src = src; return i }
for (const k of KIND) { k.img = art(`/art/${k.id}_atlas.png`); k.body = art(`/art/${k.id}_carcass_atlas.png`) }
const shadow = art('/art/shadow.png')
const ok = i => i.complete && i.naturalWidth > 0

// ---------------------------------------------------------------- the feed
// Chunks are laid end to end on one clock, the world's; `head` is what is drawn, a little behind the newest.
let looks = [], who = new Map(), bodies = [], sky = {}, said = [], next = 0, laid = 0, head = 0, rate = 1, state = null, misses = 0
const KEEP = 3.2                                   // seconds of the world kept ahead: a slow network is not seen
async function get(url) { const r = await fetch(url); if (!r.ok) throw new Error(r.status); return r.json() }
async function readNow() {
  try { state = await get('/now'); showState() } catch (e) { $('live').classList.add('off') }
}
async function feed() {
  for (;;) {
    try {
      if (!next) {
        if (!state || !state.live) { await pause(1000); continue }
        next = Math.max(state.seq - 2, state.first || 0); looks = []; laid = 0; head = 0; said = []
      }
      if (laid - head > 9 && !document.hidden) { await pause(300); continue }
      const c = await get(`/live/${next}.json`)
      for (const [t, x, y, zoom, a] of c.looks) {
        const at = new Map()
        for (let i = 0; i < a.length; i += 4) at.set(a[i], [a[i + 1], a[i + 2], a[i + 3]])
        looks.push({ t: laid + t, x, y, zoom, at })
      }
      for (const id in c.who) who.set(+id, c.who[id])
      const from = laid
      for (const s of c.said) said.push([from + s[1], s])
      bodies.push([from, c.bodies]); sky = c.sky; follow = c.follow
      laid += c.long; next++; misses = 0
      if (!head) head = Math.max(.01, laid - c.long)
    } catch (e) {
      if (++misses > 5) { next = 0; misses = 0; await readNow() }    // too far behind, or the island began anew: from its newest
      await pause(misses < 3 ? 350 : 900)
    }
  }
}
const pause = ms => new Promise(r => setTimeout(r, ms))
let follow = -1

// ---------------------------------------------------------------- the map
let tiles = new Map(), map = null, oldTiles = null, whole = null
function tile(kind, x, y) {
  const key = `${kind}_${x}_${y}`; let t = tiles.get(key)
  if (!t || (t.complete && !t.naturalWidth && !(frames % 120))) { t = art(`/map/${map.rev}/${key}.webp`); tiles.set(key, t) }
  return ok(t) ? t : oldTiles && oldTiles.get(key) && ok(oldTiles.get(key)) ? oldTiles.get(key) : null
}
function setMap(m) {
  if (!m || (map && map.rev === m.rev)) return
  oldTiles = map && map.seed === m.seed ? tiles : null; tiles = new Map(); map = m
  if (m.whole) { const w = art(`/map/${m.rev}/whole.webp`); w.onload = () => { whole = w; loadRest(m) } }
}
// The rest of the ground, one tile at a time, so the camera never flies over bare water.
async function loadRest(m) {
  for (let y = 0; y < m.rows; y++) for (let x = 0; x < m.columns; x++) for (const kind of ['ground', 'over']) {
    if (map !== m) return
    const key = `${kind}_${x}_${y}`; if (!tiles.has(key)) tiles.set(key, art(`/map/${m.rev}/${key}.webp`))
    try { await tiles.get(key).decode() } catch (e) { tiles.delete(key) }
  }
}
function drawWhole(v) {
  if (!whole || !map) return
  const s = map.tile * map.units / (whole.naturalWidth / map.columns)
  g.imageSmoothingEnabled = true; g.drawImage(whole, -v.left * v.k, -v.top * v.k, whole.naturalWidth * s * v.k, whole.naturalHeight * s * v.k)
}
function drawTiles(kind, v) {
  if (!map) return
  const span = map.tile * map.units
  const x0 = Math.max(0, Math.floor(v.left / span)), x1 = Math.min(map.columns - 1, Math.floor(v.right / span))
  const y0 = Math.max(0, Math.floor(v.top / span)), y1 = Math.min(map.rows - 1, Math.floor(v.bottom / span))
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
    const t = tile(kind, x, y); if (!t) continue
    const sx = Math.max(0, Math.floor((v.left - x * span) / map.units) - 1), sy = Math.max(0, Math.floor((v.top - y * span) / map.units) - 1)
    const ex = Math.min(map.tile, Math.ceil((v.right - x * span) / map.units) + 1), ey = Math.min(map.tile, Math.ceil((v.bottom - y * span) / map.units) + 1)
    if (ex <= sx || ey <= sy) continue
    const px = Math.floor((x * span + sx * map.units - v.left) * v.k), py = Math.floor((y * span + sy * map.units - v.top) * v.k)
    const qx = Math.ceil((x * span + ex * map.units - v.left) * v.k), qy = Math.ceil((y * span + ey * map.units - v.top) * v.k)
    g.drawImage(t, sx, sy, ex - sx, ey - sy, px, py, qx - px, qy - py)
  }
}

// ---------------------------------------------------------------- the animals
const seen = new Map()                              // id → how it was drawn last: where, facing, ground covered
const curve = (a, b, c, d, t) => { const u = t * t, w = u * t; return .5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * u + (3 * b - a - 3 * c + d) * w) }
function animals(i, k, dt) {
  const L = looks, a = L[i], b = L[i + 1], p = L[i - 1] || a, n = L[i + 2] || b, gap = Math.max(.01, b.t - a.t), out = []
  for (const [id, q] of b.at) {
    const s = a.at.get(id) || q, before = (p.at.get(id) || s), after = (n.at.get(id) || q), card = who.get(id)
    if (!card || card[0] < 0) continue
    const far = Math.abs(q[0] - s[0]) + Math.abs(q[1] - s[1]) > 260
    const x = far ? q[0] : curve(before[0], s[0], q[0], after[0], k), y = far ? q[1] : curve(before[1], s[1], q[1], after[1], k)
    const dx = q[0] - s[0], dy = q[1] - s[1], speed = far ? 0 : Math.hypot(dx, dy) / gap
    let m = seen.get(id)
    if (!m) seen.set(id, m = { x, y, face: 0, gone: id * 9.7, phase: id * .37, born: now })
    m.gone += Math.min(60, Math.hypot(x - m.x, y - m.y)); m.x = x; m.y = y; m.at = now
    if (speed > 3) {                                // the wider way wins by a margin, so a diagonal does not flicker
      if (Math.abs(dx) > Math.abs(dy) * 1.25) m.face = dx > 0 ? 3 : 2
      else if (Math.abs(dy) > Math.abs(dx) * 1.25) m.face = dy > 0 ? 0 : 1
    }
    const moving = speed >= 8, doing = moving ? (q[2] === 2 || speed >= 85 ? 'run' : 'walk') : q[2] === 1 ? 'eat' : 'idle'
    m.phase += dt * 4
    out.push({ id, x, y, m, doing, card, kind: KIND[card[0]] })
  }
  return out.sort((u, v) => u.y - v.y)
}
function drawAnimal(a, v) {
  const s = a.kind.scale * CELL * a.card[1] / 100, w = FRAME * s * v.k, img = a.kind.img
  const fade = Math.min(1, (now - a.m.born) / 400)
  const frames = a.doing === 'walk' ? a.kind.walk : a.doing === 'run' ? a.kind.run : 4
  const frame = a.doing === 'walk' || a.doing === 'run' ? Math.floor(a.m.gone / a.kind.stride * frames) % frames : Math.floor(a.m.phase) % 4
  const x = (a.x - v.left) * v.k, y = (a.y - v.top) * v.k
  a.sx = x; a.sy = y; a.w = w
  if (!ok(img)) return
  g.globalAlpha = fade
  g.drawImage(img, frame * FRAME, (ROW[a.doing] + a.m.face) * FRAME, FRAME, FRAME, Math.round(x - w / 2), Math.round(y - w / 2), Math.ceil(w), Math.ceil(w))
  g.globalAlpha = 1
}
function drawShadow(a, v) {
  const s = .34 * CELL * a.card[1] / 100 * a.kind.scale * 1.2 * v.k
  g.drawImage(shadow, (a.x - v.left) * v.k - 24 * s, (a.y - v.top) * v.k + 9 * CELL * a.kind.scale * v.k - 12 * s, 48 * s, 24 * s)
}
function label(text, x, y, size, color) {
  g.font = `700 ${size}px -apple-system,"Segoe UI",Roboto,sans-serif`; g.textAlign = 'center'
  g.lineWidth = size / 4; g.strokeStyle = 'rgba(20,14,6,.8)'; g.lineJoin = 'round'; g.strokeText(text, x, y); g.fillStyle = color; g.fillText(text, x, y)
}

// ---------------------------------------------------------------- the weather
const drops = Array.from({ length: 160 }, () => [Math.random(), Math.random(), .6 + Math.random() * .8])
const puffs = Array.from({ length: 9 }, () => [Math.random(), Math.random(), .5 + Math.random() * .7])
const mist = (() => { const c = document.createElement('canvas'); c.width = c.height = 128; const x = c.getContext('2d'), r = x.createRadialGradient(64, 64, 4, 64, 64, 64)
  r.addColorStop(0, 'rgba(240,244,248,.5)'); r.addColorStop(1, 'rgba(240,244,248,0)'); x.fillStyle = r; x.fillRect(0, 0, 128, 128); return c })()
function weather(W, H, v) {
  const l = sky.light || [1, 1, 1]
  if (Math.min(...l) < .98) {
    g.globalCompositeOperation = 'multiply'; g.fillStyle = `rgb(${l.map(c => Math.round(255 * Math.min(1, c))).join()})`; g.fillRect(0, 0, W, H)
    g.globalCompositeOperation = 'source-over'
  }
  const t = now / 1000, wrap = (a, m) => ((a % m) + m) % m
  if (sky.fog > .02) { g.globalAlpha = Math.min(1, sky.fog); for (const [x, y, s] of puffs) { const r = H * s
    g.drawImage(mist, wrap(x * (W + r) + t * 14 * s * D - v.left * v.k * .6, W + r) - r, wrap(y * (H + r) - v.top * v.k * .6, H + r) - r, r, r) } g.globalAlpha = 1 }
  if (sky.rain > .02) { g.strokeStyle = 'rgba(205,225,255,.5)'; g.lineWidth = 1.4 * D; g.beginPath()
    for (let i = 0; i < drops.length * Math.min(1, sky.rain); i++) { const [x, y, s] = drops[i], py = wrap(y * H + t * 900 * s * D, H + 40) - 20, px = wrap(x * W - t * 160 * D, W)
      g.moveTo(px, py); g.lineTo(px - 3 * D, py + 15 * s * D) } g.stroke() }
  if (sky.snow > .02) { g.fillStyle = 'rgba(255,255,255,.85)'
    for (let i = 0; i < drops.length * Math.min(1, sky.snow); i++) { const [x, y, s] = drops[i]
      g.fillRect(wrap(x * W + Math.sin(t * s + i) * 18 * D, W), wrap(y * H + t * 70 * s * D, H), 3 * s * D, 3 * s * D) } }
  if (sky.heat > .02) { g.fillStyle = `rgba(255,170,60,${.13 * Math.min(1, sky.heat)})`; g.fillRect(0, 0, W, H) }
}

// ---------------------------------------------------------------- the picture
let D = 1, now = performance.now(), last = now, drawn = [], frames = 0
function size() { D = Math.min(2, window.devicePixelRatio || 1); canvas.width = Math.round(innerWidth * D); canvas.height = Math.round(innerHeight * D) }
addEventListener('resize', size); size()
function draw(t) {
  requestAnimationFrame(draw)
  const dt = Math.min(.1, (t - last) / 1000); last = t; now = t
  const ahead = laid - head
  if (looks.length < 3) return
  // The world's own pace, which a busy server slows, nudged to keep what is ahead at KEEP: slower, never in jerks.
  const pace = state && state.speed > .1 ? Math.min(1, state.speed) : 1, want = Math.max(.12, Math.min(1.25, pace * (1 + (ahead - KEEP) * .14)))
  rate += (want - rate) * Math.min(1, dt * 1.5); head = Math.min(laid - .001, head + dt * rate)
  while (looks.length > 4 && looks[2].t < head) looks.shift()
  let i = 0; while (i < looks.length - 2 && looks[i + 1].t <= head) i++
  const a = looks[i], b = looks[i + 1], p = looks[i - 1] || a, n = looks[i + 2] || b, k = Math.min(1, Math.max(0, (head - a.t) / Math.max(.01, b.t - a.t)))
  const cx = curve(p.x, a.x, b.x, n.x, k), cy = curve(p.y, a.y, b.y, n.y, k), zoom = a.zoom + (b.zoom - a.zoom) * k
  const W = canvas.width, H = canvas.height
  const K = Math.max(W / 1700, Math.min(W / 720, H / 900), H / 1900) * zoom   // about 720 world units across a phone
  const v = { k: K, left: cx - W / 2 / K, top: cy - H * .47 / K }; v.right = v.left + W / K; v.bottom = v.top + H / K
  g.fillStyle = '#1f3d63'; g.fillRect(0, 0, W, H); drawWhole(v); g.imageSmoothingEnabled = K * 3 < 1
  drawTiles('ground', v)
  while (bodies.length > 1 && bodies[1][0] <= head) bodies.shift()
  const lie = bodies.length ? bodies[0][1] : []
  for (let j = 0; j < lie.length; j += 4) { const q = KIND[lie[j + 2]]; if (!q || !ok(q.body)) continue
    const w = FRAME * q.scale * CELL * K; g.drawImage(q.body, lie[j + 3] * FRAME, 0, FRAME, FRAME, (lie[j] - v.left) * K - w / 2, (lie[j + 1] - v.top) * K - w / 2, w, w) }
  drawn = animals(i, k, dt)
  if (ok(shadow)) { g.globalAlpha = .5; for (const x of drawn) drawShadow(x, v); g.globalAlpha = 1 }
  for (const x of drawn) drawAnimal(x, v)
  drawTiles('over', v)
  weather(W, H, v)
  if (zoom > .6) for (const x of drawn) if (x.card[3] || x.id === picked || x.id === follow) {
    const y = x.sy - x.w * .5; label(x.card[2], x.sx, y, 13 * D, x.card[3] ? '#ffd45e' : '#fff'); if (x.card[3]) label(x.card[3], x.sx, y - 15 * D, 11 * D, '#fff') }
  while (said.length && said[0][0] <= head) tell(said.shift()[1])
  if (++frames % 300 === 0) for (const [id, m] of seen) if (now - m.at > 20000) { seen.delete(id); if (!drawn.some(q => q.id === id)) who.delete(id) }
  if (!$('wait').classList.contains('gone') && (whole || (map && !map.whole && [...tiles.values()].some(ok)))) $('wait').classList.add('gone')
}

// ---------------------------------------------------------------- what is said over the picture
let capTimer, banTimer
const BIG = new Set(['donation', 'extinct', 'ward_death', 'ward_born', 'vote', 'team', 'adopt'])
function tell(s) {
  if (s[0] === 'cap') { const c = $('caption'); c.textContent = s[2]; c.hidden = !s[2] || !$('card').hidden; clearTimeout(capTimer); capTimer = setTimeout(() => c.hidden = true, 1000 * Math.max(4, s[3])); return }
  if (!BIG.has(s[3])) return
  const b = $('banner'); b.hidden = true; void b.offsetWidth; b.textContent = s[2]; b.className = 'banner ' + s[3]; b.hidden = false
  clearTimeout(banTimer); banTimer = setTimeout(() => b.hidden = true, 5500)
  if (s[3] === 'donation' && tg) tg.HapticFeedback.notificationOccurred('success')
}
function toast(text) { const t = $('toast'); t.textContent = text; t.hidden = false; clearTimeout(toast.t); toast.t = setTimeout(() => t.hidden = true, 3200) }
const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

let team = '', voted = -1, voteKey = '', built = ''
function showState() {
  $('live').classList.toggle('off', !state.live)
  setMap(state.map)
  const c = state.counts || {}, s = state.sky || {}
  if (!built) { built = '1'
    $('counts').replaceChildren(...KIND.map(k => { const b = document.createElement('button'), i = document.createElement('i'), n = document.createElement('span')
      i.style.backgroundImage = `url(/art/${k.id}_atlas.png)`; b.append(i, n); b.dataset.id = k.id; b.setAttribute('aria-label', k.all)
      b.onclick = () => k.team ? cheer(k) : toast(`Тетеревов: ${(state.counts || {}).scavenger}`); return b }))
    $('menu').replaceChildren(...Object.entries(state.menu || {}).map(([power, it]) => { const b = document.createElement('button')
      b.innerHTML = '<span></span><span class="hold"></span><span class="stars"></span>'; b.children[0].textContent = it.label; b.children[2].textContent = `${it.stars} ⭐`
      b.dataset.power = power; b.onclick = () => openItem(power); return b })) }
  for (const b of $('counts').children) { const n = c[b.dataset.id]; b.children[1].textContent = n ?? '–'; b.classList.toggle('low', n < 12); b.classList.toggle('mine', team === b.dataset.id) }
  for (const b of $('menu').children) { const w = (state.cooling || {})[b.dataset.power] || 0; b.children[1].textContent = w > 1 ? `очередь ${clock(w)}` : '' }
  $('sky').textContent = `${SEASON[s.season] || ''}, год ${s.year || 1}` + (s.rain > .1 ? ', дождь' : s.snow > .1 ? ', снег' : s.fog > .1 ? ', туман' : s.heat > .1 ? ', жара' : '') + (state.watching > 1 ? ` · смотрят ${state.watching}` : '')
  const q = state.waiting || []; $('queue').hidden = !q.length
  if (q.length) $('queue').textContent = `В очереди: ${q.slice(0, 2).map(o => `${o.user} — ${((state.menu || {})[o.power] || {}).label || ''}`.trim()).join(', ')}${q.length > 2 ? ` и ещё ${q.length - 2}` : ''}`
  const v = state.vote || {}, box = $('vote'), key = v.choices ? v.choices.map(x => x[0]).join() : ''
  if (key !== voteKey) { voteKey = key; voted = -1; box.replaceChildren(...(v.choices || []).map(([name], n) => { const b = document.createElement('button')
    b.append(name, document.createElement('b')); b.onclick = async () => { if (await say(`!${n + 1}`)) { voted = n; showState() } }; return b })) }
  if (v.choices) [...box.children].forEach((b, n) => { b.lastChild.textContent = v.choices[n][1] || ''; b.classList.toggle('mine', voted === n) })
  else box.textContent = v.next != null ? `Голосование за погоду через ${clock(v.next)}` : ''
}

// ---------------------------------------------------------------- what a viewer may do
async function post(path, body) {
  try { const r = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ init: tg ? tg.initData : '', ...body }) }); return await r.json() }
  catch (e) { return { error: 'Нет связи, попробуйте ещё раз' } }
}
function needTelegram() {
  if (tg) return false
  location.href = `https://t.me/${(state && state.bot) || 'animals_reserve_bot'}?start=site`; return true
}
async function say(text) {
  if (needTelegram()) return false
  const r = await post('/api/say', { text }); if (r.error) { toast(r.error); return false }
  tg.HapticFeedback.selectionChanged(); return true
}
async function cheer(k) { if (await say(k.team)) { team = k.id; showState(); toast(`Вы болеете: ${k.all.toLowerCase()}. Самые дружные получают подарок раз в 5 минут`) } }
let me = {}
function openItem(power) {
  const it = state.menu[power], sheet = $('sheet'), box = document.createElement('div'); let kind = ''
  box.innerHTML = '<h2></h2><p></p>'; box.children[0].textContent = it.label; box.children[1].textContent = it.note[0].toUpperCase() + it.note.slice(1)
  const go = document.createElement('button'); go.className = 'go'; go.textContent = tg ? `Запустить за ${it.stars} ⭐` : 'Открыть в Telegram'
  if (it.species) { const kinds = document.createElement('div'); kinds.className = 'kinds'
    for (const id of it.species) { const k = KIND.find(x => x.id === id), b = document.createElement('button'), i = document.createElement('i')
      i.style.backgroundImage = `url(/art/${id}_atlas.png)`; b.append(i, k.all); b.disabled = !((state.counts || {})[id] > 0)
      b.onclick = () => { kind = id; for (const o of kinds.children) o.classList.toggle('on', o === b); go.disabled = free.disabled = false }; kinds.append(b) }
    box.append(kinds); go.disabled = !!tg }
  const free = document.createElement('button'); free.className = 'go'; free.textContent = 'Бесплатно (админ)'; free.disabled = !!it.species
  go.onclick = async () => {
    if (needTelegram()) return
    go.disabled = true; const r = await post('/api/invoice', { power, species: kind }); go.disabled = false
    if (r.error) return toast(r.error)
    tg.openInvoice(r.link, st => { if (st === 'paid') { sheet.hidden = true; toast('Спасибо! Сила уже в очереди, смотрите на остров') } else if (st === 'failed') toast('Оплата не прошла, звёзды на месте') })
  }
  free.onclick = async () => { const r = await post('/api/gift', { power, species: kind }); if (r.error) return toast(r.error); sheet.hidden = true; toast('Запущено') }
  box.append(go); if (me.admin) box.append(free)
  sheet.replaceChildren(box); sheet.hidden = false; sheet.onclick = e => { if (e.target === sheet) sheet.hidden = true }
}
let picked = -1
canvas.addEventListener('click', e => {
  const x = e.clientX * D, y = e.clientY * D; let best = null, d = 46 * D
  for (const a of drawn) { const q = Math.hypot(a.sx - x, a.sy - y); if (q < d) { d = q; best = a } }
  const card = $('card'); picked = best ? best.id : -1; card.hidden = !best; if (!best) return
  $('caption').hidden = true
  const box = document.createElement('div'), small = document.createElement('small'), b = document.createElement('button')
  box.textContent = best.card[2] || ONE[best.kind.id]; small.textContent = ONE[best.kind.id] + (best.card[3] ? `, опекает ${best.card[3]}` : ''); box.append(small); card.replaceChildren(box)
  if (!best.card[3] && best.card[2]) { b.textContent = 'Опекать'; b.onclick = async () => { if (await say(`!имя ${best.card[2]}`)) { card.hidden = true; toast(`${best.card[2]} под вашей опекой, если успели первыми`) } }; card.append(b) }
  clearTimeout(card.t); card.t = setTimeout(() => { card.hidden = true; picked = -1 }, 9000)
})

if (tg) {
  tg.ready(); tg.expand(); try { tg.disableVerticalSwipes(); tg.setHeaderColor('#24361a'); tg.setBackgroundColor('#24361a') } catch (e) { /* an older Telegram */ }
  post('/api/me').then(r => me = r)
}
const myId = Math.random().toString(36).slice(2) + Date.now().toString(36)
const beat = () => { if (!document.hidden) fetch('/api/here', { method: 'POST', body: JSON.stringify({ id: myId }) }).catch(() => {}) }
document.addEventListener('visibilitychange', () => { if (!document.hidden) { next = 0; last = performance.now(); readNow(); beat() } })
readNow(); setInterval(() => document.hidden || readNow(), 2000); beat(); setInterval(beat, 25000); feed(); requestAnimationFrame(draw)
