// The page: the line to the sea, the hand on the helm, the camera, and what is told over the picture. The sea is the
// server's; the page draws it a fifth of a second late, all but the player's own creature, which answers the finger at
// once and is gently kept to where the server has it.
import { Stage } from './gl.js'
import { Body, hue, mix } from './body.js'
import * as acts from './acts.js'
import * as living from './living.js'
import { grove } from './grove.js'
import * as silt from './silt.js'
import * as self from './self.js'
import * as people from './people.js'
import { told as edited } from './editor.js'
import * as land from './land.js'
import * as up from './heights.js'
import { card, el, enliven, write, written } from './cards.js'

const $ = id => document.getElementById(id), { min, max, abs, hypot, sin, cos, exp, floor, round, random } = Math
const kept = name => { try { return localStorage.getItem(name) } catch { return null } }, keep = (name, v) => { try { localStorage.setItem(name, v) } catch { /* no memory here */ } }
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], plus = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k], far = (a, b) => hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]), unit = v => { const l = hypot(...v) || 1; return [v[0] / l, v[1] / l, v[2] / l] }
const plural = (n, one, few, many) => { const t = n % 100, l = n % 10; return t > 10 && t < 20 ? many : l === 1 ? one : l > 1 && l < 5 ? few : many }
const clock = s => `${floor(s / 60)}:${String(floor(s % 60)).padStart(2, '0')}`

// ---------------------------------------------------------------- who is here
const inside = /tgWebAppData=/.test(location.hash)
if (inside) await new Promise(then => { const e = el('script'); e.src = 'https://telegram.org/js/telegram-web-app.js'; e.onload = e.onerror = then; document.head.append(e); setTimeout(then, 6000) })
const tg = inside && window.Telegram && window.Telegram.WebApp || null
if (tg) {
  const newer = v => tg.isVersionAtLeast && tg.isVersionAtLeast(v)
  try { tg.ready(); tg.expand(); tg.setHeaderColor('#06283c'); tg.setBackgroundColor('#06283c') } catch { /* an older Telegram */ }
  if (newer('7.7')) try { tg.disableVerticalSwipes() } catch { /* the same */ }
  if (/android|ios/.test(tg.platform) && newer('8.0')) try { tg.onEvent('fullscreenFailed', () => {}); tg.requestFullscreen() } catch { /* the same */ }
}
const buzz = how => { try { tg.HapticFeedback[how === 'ok' ? 'notificationOccurred' : 'impactOccurred'](how === 'ok' ? 'success' : how) } catch { /* no shaking here */ } }
const signed = inside ? new URLSearchParams(location.hash.slice(1)).get('tgWebAppData') || '' : ''
const asked = location.hash.match(/dev=([\w-]+)(?::(\d))?/); if (asked) keep('sea-dev', asked[1])
const key = inside ? '' : (asked && asked[1]) || document.querySelector('meta[name=dev]').content || kept('sea-dev') || ''
let word = kept('sea-guest'); if (!word) { word = Array.from({ length: 16 }, () => floor(random() * 36).toString(36)).join(''); keep('sea-guest', word) }

// ---------------------------------------------------------------- the stage
let stage
try { stage = new Stage($('water')) } catch (e) { console.error(e); $('waitText').textContent = 'Этот телефон не умеет рисовать воду. Обнови браузер или Telegram'; throw e }
write($('logo'), 'Лагуна', { colour: 'gold', size: 5 })

// ---------------------------------------------------------------- the sea as it is told
const creatures = new Map(), crumbs = new Map(), motes = [], clouds = []
let me = null, you = null, world = null, bot = null, door = null, line = null, tries = 0, beat = 0, lag = null, tick = 0, over = false, came = false
// The player's own creature as the page swims it.
const own = { id: 0, at: null, vel: [0, 0, 0], head: [0, 0, 1], want: [0, 0, 0] }

// On land, or null: the ground, what is told of it, and how high the creature is above its place in a hop.
let L = null, isle = null, hand = () => {}
/** Out of the water or back into it: nothing seen in the one is in the other. */
function cross(now) {
  if (!!now === !!L) { L = now; if (L && land.regrown(L)) { stage.isle = isle = new land.Isle(stage); own.jolt = 1.6; buzz('heavy'); sound('grow') } return }
  if (land.regrown(now)) isle = null
  L = now; hand(L ? 'land' : 'sea'); creatures.clear(); crumbs.clear(); motes.length = clouds.length = 0; own.at = null; own.lift = own.fall = 0; lock = null; view.set = false; stage.isle = L ? isle || (isle = new land.Isle(stage)) : null
  write($('dash').querySelector('canvas'), L ? L.more.wings ? 'Полёт' : 'Бег' : 'Рывок', { size: 2 }); if (!L) stage.air.night = stage.air.blood = 0
  const veil = $('water'); if (veil.animate) veil.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 900, easing: 'ease-out' })
}

function read(bytes) {
  const d = new DataView(bytes); let o = 0
  const u8 = () => d.getUint8(o++), i8 = () => d.getInt8(o++), u16 = () => { o += 2; return d.getUint16(o - 2, true) }, u32 = () => { o += 4; return d.getUint32(o - 4, true) }
  const place = () => { o += 6; return [d.getInt16(o - 6, true) / 100, d.getInt16(o - 4, true) / 100, d.getInt16(o - 2, true) / 100] }, way = by => [i8() / by, i8() / by, i8() / by], list = each => { for (let n = u16(); n > 0; n--) each() }
  if (u8() !== 1) return
  const whole = u8(); u8(); tick = u32(); const now = performance.now(), off = now - tick * 125
  // The quickest frames tell how late the line is; it is forgotten slowly, should the clocks drift.
  lag = lag === null || off < lag || off > lag + 1500 ? off : lag + (off - lag) * .004
  if (whole) for (const c of creatures.values()) c.unseen = true
  list(() => {
    const id = u16(), at = place(), head = way(127), right = way(127), phase = u8() / 256, drive = u8() / 255, life = u8() / 255, marks = u8(), big = u8() / 40
    let c = creatures.get(id); if (!c) creatures.set(id, c = { id, body: null, past: [], from: now })
    const prior = c.past[c.past.length - 1], vel = prior && tick > prior.t ? sub(at, prior.at).map(x => x * 8 / (tick - prior.t)) : [0, 0, 0]; c.past.push({ t: tick, at, head, right, phase, drive, vel, speed: hypot(...vel) }); if (c.past.length > 7) c.past.shift()
    c.life = life; c.marks = marks; c.big = big; c.gone = 0; c.unseen = false
  })
  for (const c of creatures.values()) if (c.unseen && !c.gone) c.gone = now
  list(() => { const c = creatures.get(u16()); if (c && !c.gone) c.gone = now })
  list(() => {
    const id = u16(), what = { line: u32(), hue: u8(), other: u8(), skin: u8(), gen: u16(), whose: u8(), rate: u8() / 20 }, long = u8(); what.owned = what.whose > 0; what.status = what.whose - 1; what.name = new TextDecoder().decode(new Uint8Array(bytes, o, long)); o += long; what.cells = []
    for (let n = u8(); n > 0; n--) what.cells.push({ kind: u8(), parent: u8(), step: u8(), at: place(), r: u8() / 100, axis: way(127), flex: way(70), late: u8() / 40 })
    const c = creatures.get(id); if (c) { if (c.body && c.body.is.line === what.line) c.body.shape(what); else c.body = new Body(what) }
  })
  if (whole) crumbs.clear()
  list(() => { const n = u16(), at = place(); crumbs.set(n, { at, worth: u8(), n }) })
  list(() => { const n = u16(), by = u16(), c = crumbs.get(n); if (c) { crumbs.delete(n); if (by) { motes.push({ kind: 'eaten', at: c.at, by, life: .28, worth: c.worth }); if (by === own.id) fed(c.worth) } } })
  list(() => happens(u8(), place(), u16(), u16()))
}

function spray(at, count, colour, { speed = 5, size = .16, life = .9, rise = 0 } = {}) { for (let n = 0; n < count; n++) { const v = unit([random() - .5, random() - .5, random() - .5]).map(x => x * speed * (.4 + random())); motes.push({ at: [...at], v, life: life * (.6 + random() * .6), all: life, size: size * (.6 + random() * .8), colour, rise }) } }
function happens(what, at, a, b) {
  const A = creatures.get(a), B = creatures.get(b), mine = a === own.id || b === own.id, tone = B && B.body ? B.body.tint : [1, .5, .4]
  if (what > 8) return land.happens(what, at, A, a, b, own)
  if (what === 1) { if (A && A.body) A.body.chew = 1; if (B && B.body) B.body.hurt = 1; spray(at, 10, [1, .35, .3]); if (mine) { sound(b === own.id ? 'hurt' : 'bite'); buzz(b === own.id ? 'heavy' : 'medium') } }
  else if (what === 2) { const c = creatures.get(a); spray(at, 34, c && c.body ? c.body.tint : [1, .7, .5], { speed: 8, size: .26, life: 1.5 }); spray(at, 14, [1, 1, .9], { speed: 5, life: 1.1 }); if (c) c.gone = c.gone || performance.now() - 1e4; if (mine) sound('death') }
  else if (what === 3) { spray(at, 24, [1, .75, .85], { speed: 4, size: .2, life: 1.4 }); if (mine) { sound('birth'); buzz('ok') } }
  else if (what === 4) { spray(at, mine ? 36 : 12, [1, .85, .4], { speed: 6, size: .2, life: 1.2 }); if (mine) { sound('grow'); buzz('ok') } }
  else if (what === 5) for (let n = 0; n < 16; n++) clouds.push({ at: plus(at, [random() - .5, random() - .5, random() - .5], 5), life: 4.5, all: 4.5, size: 3 + random() * 3 })
  else if (what === 6) { spray(at, 12, [.7, 1, 1], { speed: 3, size: .14, life: 1.2, rise: 2 }); if (mine) sound('dash') }
  else if (what === 7) spray(at, 8, [1, .95, .7], { speed: 7 })
}

const init = () => signed || (key ? `dev:${key}:${asked && asked[2] || kept('sea-as') || 1}` : '')
function dive() {
  line = new WebSocket(new URL('sea', location.href.split('#')[0]).href.replace(/^http/, 'ws')); line.binaryType = 'arraybuffer'
  line.onopen = () => { tries = 0; line.send(JSON.stringify({ init: init(), guest: word })) }
  line.onmessage = e => {
    if (typeof e.data !== 'string') { read(e.data); if (!$('wait').classList.contains('off') && creatures.size) { $('wait').classList.add('off'); setTimeout(() => { $('wait').hidden = $('wait').classList.contains('off') }, 700); first() } return }
    const m = JSON.parse(e.data)
    if ('you' in m) { you = m.you; bot = m.bot; door = m.door; earned = m.earned; if (!you) invite(); land.begin({ tone, sound, buzz, spray, say, wake, note }); self.begin({ pay: { ask: init, tg, admin: !!you && you.admin, door: invite }, shore: !!you && (you.admin || you.dev), ladder: m.ladder, ways: m.ways, say, offer: acts.offer, price: acts.price, note, sound, organs: CELLS, does, spray: () => { if (own.at) for (let n = 0; n < 4; n++) setTimeout(() => own.at && spray(own.at, 30, hue(random() * 256, .9, .65), { speed: 9, size: .24, life: 1.6 }), n * 180) } }); people.begin({ ranks: m.ranks, hidden: !!you && you.hidden, admin: !!you && you.admin, able: !!you && !you.guest, tg, say, note, sound, ask: init, door: invite, offer: acts.offer, shop: acts.shop, buy: acts.buy, up: up.open, kin: () => $('kin').click(), land: () => { if (world && world.bay) bay() }, world: () => world }); hand = of => acts.begin({ shown: people.shown, did: (id, paid, name) => { if (id === 'leap') self.await3(); if (paid) people.thanks(name) }, menu: (m.menu || []).filter(it => it.of === of), ask: init, admin: !!you && you.admin, buzz, sound, tg, note, door: invite }); hand(L ? 'land' : 'sea'); up.begin({ say, note, sound, buzz, wake, hand: high => hand(high ? 'high' : L ? 'land' : 'sea'), offer: acts.offer, price: acts.price, free: !!you && (you.admin || you.dev), body: () => (creatures.get(own.id) || {}).body }) }
    if (m.me) { mine(m.me); if (!came) { came = true; people.arrive(tg) } }
    if (m.height) up.hear(m.height)
    if ('fed' in m) { note(m.fed ? `${m.fed[0]} сыт: +${m.fed[1]}` : 'Обед ещё не готов'); if (m.fed) sound('grow'); if ($('sheet').dataset.of === 'kin') $('sheet').hidden = true }
    if (m.lab) self.told(m.lab)
    if (m.edit) edited(m.edit, me)
    if (m.tree) { tree = m.tree; if (!$('sheet').hidden && $('sheet').dataset.of === 'kin' && document.activeElement.tagName !== 'INPUT') family() }
    if (m.world) { if (!m.world.tree && world) m.world.tree = world.tree; world = m.world; living.sea(world); silt.told(world.silt); stage.top = world.deep + 4; tell() }
    if (m.over) { over = true; me = null; own.id = 0; invite() }
  }
  line.onclose = () => { lag = null; $('wait').hidden = false; $('wait').classList.remove('off'); $('waitText').textContent = 'Связь прервалась. Ныряем снова…'; setTimeout(dive, min(8000, 700 * 2 ** tries++)) }
}
const say = what => { if (line && line.readyState === 1) line.send(JSON.stringify(what)) }
setInterval(() => say({ hi: 1 }), 15000)

// ---------------------------------------------------------------- what is told
let air = {}, marvelled = null, noted = 0, offered = '', place = '', noteOff = 0
function note(text, seconds = 5) { const n = $('note'); n.textContent = text; n.hidden = true; void n.offsetWidth; n.hidden = false; clearTimeout(noteOff); noteOff = setTimeout(() => { n.hidden = true }, max(seconds * 1000, text.length * 75)) }
/** What has just been earned goes up from the creature and is gone. */
function gained(much) {
  const [x, y] = own.at ? stage.where(...own.at) : [innerWidth / 2, innerHeight / 2], one = el('b', 's-gain', `+${much} ДНК`)
  one.style.left = `${max(60, min(innerWidth - 60, x))}px`; one.style.top = `${max(150, min(innerHeight - 200, y - 30))}px`; document.body.append(one); setTimeout(() => one.remove(), 1700)
}
function mine(now) {
  const was = me; me = now; cross(me.land || null)
  $('dna').textContent = `${me.gems} ДНК`; if (was && me.gems > was.gems) gained(me.gems - was.gems)
  if (own.id !== me.id) { own.id = me.id; own.at = null }
  write($('stage'), me.stage, { size: 3 })
  const left = max(0, me.goal - me.eaten), ready = me.offer.length > 0
  $('wantText').textContent = me.next ? me.goal > 200 ? `${floor(100 * me.eaten / me.goal)}% ступени: ${me.next.gift}` : `Ещё ${ceil(left)}: ${me.next.gift}` : 'Ты на вершине. Нажми на имя: новый круг'
  $('fill').style.transform = `scaleX(${me.next ? min(1, me.eaten / me.goal) : 1})`; $('fill').parentNode.classList.toggle('full', !me.next || left < 3)
  $('dash').style.visibility = me.rung < 3 ? 'hidden' : ''; if (was && was.id && me.rung > was.rung) { self.rise(me); if (me.rung === 3) { const d = $('dash'); d.classList.remove('born'); void d.offsetWidth; d.classList.add('born') } }
  if (self.open() && me.danger && me.danger[1]) { self.shut(); note('За тобой гонятся!') }
  living.told(me.cards, !!L); acts.given(me.gifts || 0); foodIds = new Set(me.food_ids); fearIds = new Set(me.fear_ids)
  const deed = me.deed; $('deed').hidden = !deed || deed[1] >= deed[2]; if (deed) $('deed').textContent = `Дело: ${deed[0].toLowerCase()}${deed[2] > 1 ? ` · ${deed[1]} из ${deed[2]}` : ''}`
  $('life').style.transform = `scaleX(${me.life})`; $('life').parentNode.classList.toggle('low', me.life < .4)

  const young = me.young.length; $('line').textContent = [`ступень ${me.rung} из ${me.top}`, me.cells ? `${me.cells} ${plural(me.cells, 'клетка', 'клетки', 'клеток')}` : 'ещё не клетка', young ? `${young} ${plural(young, 'детёныш', 'детёныша', 'детёнышей')}` : '', me.kills ? `съедено: ${me.kills}` : '', ...(me.ways || []).filter(w => w !== 'ferment').map(w => WAYS[w][0].toLowerCase()), me.auto ? `сама по себе: ${me.habit}` : ''].filter(Boolean).join(' · ')
  if (me.note && me.note[0] !== noted) { if (was || me.note[0] > 0 && noted) note(me.note[1], 6); noted = me.note[0] }
  // Eaten a moment ago: who did it, who goes on, and the way back while it lasts. A touch of the water is a choice too.
  if (was && me.lives > was.lives) dead()
  if (!me.fallen && $('sheet').dataset.of === 'dead') $('sheet').hidden = true
  land.told(me, was); up.sign(me); if (L) write($('dash').querySelector('canvas'), L.more.wings ? 'Полёт' : 'Бег', { size: 2 })
  // The body's sheet, while it is open, says what is true now.
  if (was && !$('sheet').hidden && $('sheet').dataset.of === 'self' && (was.rung !== me.rung || was.cells !== me.cells || was.gems !== me.gems || !was.land !== !me.land || !was.shore !== !me.shore)) { say({ lab: 1 }); self.sheet(me) }
  if (me.shore && !me.land && !kept('sea-shore')) { keep('sea-shore', 1); marvel('Суша открыта: у тебя будут ноги. Нажми на своё имя и выйди на берег') }
  const offer = JSON.stringify(me.offer); if (offer !== offered) { offered = offer; deal() }
}
const ceil = left => { const n = max(1, Math.ceil(left - .01)); return `${n} ${plural(n, 'крошка', 'крошки', 'крошек')}` }
function tell() {
  const s = world.show, box = $('show'), n = world.next; if (!s) box.dataset.off = ''; box.hidden = !s || !!L || box.dataset.off === s.id
  // How near the water is to opening: as near as what it lacks most.
  if (world.bay && !L) $('bay').textContent = n ? `${world.bay} → ${n.name} ${floor(100 * min(1, world.oxygen / n.oxygen, world.mass / n.mass, world.ways.length / n.ways))}%` : world.bay
  if (world.wonder && world.wonder[0] !== marvelled) { if (marvelled !== null && world.wonder[1]) marvel(world.wonder[1]); marvelled = world.wonder[0] }
  if (!$('sheet').hidden && $('sheet').dataset.of === 'bay') bay()
  acts.goes(world.mods || []); const goes = id => (world.mods || []).some(m => m.id === id); air = { blood: goes('blood'), murk: goes('murk') }
  if (s) { const [name, left, hint] = box.children; name.textContent = s.on ? s.name : `Скоро: ${s.name.toLowerCase()}`; left.textContent = clock(s.left); hint.textContent = s.hint }
}

/** A moment for everybody who is in the water. */
function marvel(text) {
  const box = $('wonder'), [head, ...rest] = text.split(/[:!] ?/).filter(Boolean); box.replaceChildren(written(head.length > 18 ? 'Событие' : head, { colour: 'gold', size: 3 }), el('p', '', head.length > 18 ? text : rest.join(': ') || text))
  box.hidden = true; void box.offsetWidth; box.hidden = false; clearTimeout(marvel.t); marvel.t = setTimeout(() => { box.hidden = true }, 6500); sound('grow')
  if (own.at) for (let n = 0; n < 5; n++) setTimeout(() => own.at && spray(plus(own.at, [random() - .5, random() * .6, random() - .5], 12), 16, hue(random() * 256, .9, .65), { speed: 6, size: .24, life: 1.6 }), n * 220)
}
/** The way to the tree of the wild, and the tree. */
function wild() { const b = el('button', 's-switch', 'Древо: кто от кого'); b.onclick = () => { $('sheet').dataset.of = 'tree'; $('sheet').hidden = false; $('sheet').replaceChildren(...grove(world && world.tree, world && world.fate, () => { $('sheet').hidden = true })); $('sheet').scrollTop = 0 }; return b }
/** How the water stands, and what it needs to open further. */
function bay() {
  const box = $('sheet'), n = world.next, row = (name, now, all, words) => { const r = el('div', 's-row'), bar = el('div', 's-pips'), i = el('i'); i.style.transform = `scaleX(${min(1, now / all)})`; bar.append(i); r.append(el('span', '', name), el('b', '', words), bar); return r }
  box.dataset.of = 'bay'; box.hidden = false
  const shut = el('button', 's-shut', '×'); shut.setAttribute('aria-label', 'Закрыть'); shut.onclick = () => { box.hidden = true }
  box.replaceChildren(shut, el('h2', '', world.bay), el('p', '', n ? `Когда жизни станет достаточно, откроется новая вода, ${n.name.toLowerCase()}: шире, глубже, тела крупнее.` : 'Вода открыта до самых глубин.'), ...(n ? [row('Кислород', world.oxygen, n.oxygen, `${(world.oxygen * 100).toFixed(1)} из ${round(n.oxygen * 100)}%`), row('Живых клеток', world.mass, n.mass, `${world.mass} из ${n.mass}`), row('Способов жить', world.ways.length, n.ways, `${world.ways.length} из ${n.ways}`)] : []), wild(), el('p', 's-dim', `Живут за счёт: ${world.ways.join(', ') || 'пока ничего'}. Кислород выделяют зелёные.`))
}
/** The end of one body, and the two ways on from it. */
function dead() {
  const box = $('sheet'), way = acts.price('return'), [how, ...then] = (me.note ? me.note[1] : 'Твоё тело погибло').split('. ')
  box.dataset.of = 'dead'; box.hidden = false; $('note').hidden = true
  const on = el('button', 's-main', me.cells ? `Дальше: ${me.nick}, ${me.cells} ${plural(me.cells, 'клетка', 'клетки', 'клеток')}` : 'Дальше: новая нить'); on.onclick = () => { box.hidden = true }
  const back = el('button', 's-main s-free', `Вернуться в то тело · ${way}★`); back.onclick = () => { box.hidden = true; acts.offer('return') }
  const anew = el('button', 's-main s-free', 'Новая жизнь'); anew.onclick = () => self.fresh(me)
  box.replaceChildren(el('h2', '', how), el('p', '', then.join('. ')), on, anew, ...(way && me.fallen ? [back] : []))
}
/** The line: who was whose child, who lives, and the highest lines of the water. */
let tree = null, earned = null, foodIds = new Set(), fearIds = new Set()
function family() {
  const box = $('sheet'), at = box.dataset.of === 'kin' && box.scrollTop, all = tree ? tree.family : [], kids = id => all.filter(k => k.parent === id && k.id !== id), roots = all.filter(k => !all.some(p => p.id === k.parent && p !== k))
  box.dataset.of = 'kin'; box.hidden = false
  const shut = el('button', 's-shut', '×'); shut.setAttribute('aria-label', 'Закрыть'); shut.onclick = () => { box.hidden = true }
  const node = (k, deep) => { const li = el('li', k.died ? 'gone' : ''), row = el('div', 's-kid'), face = el('i'), c = hue(k.hue, .8, k.died ? .35 : .58).map(x => round(x * 255)); face.style.background = `radial-gradient(circle at 35% 28%,#fff8,transparent 40%),rgb(${c})`; const big = min(34, 16 + k.cells * .7); face.style.width = face.style.height = `${big}px`
    row.append(face, el('b', me && k.id === me.id ? 'me' : '', k.name), el('small', '', `${k.cells ? `${k.cells} ${plural(k.cells, 'клетка', 'клетки', 'клеток')}` : 'нить'}${k.died ? k.by ? ` · съел ${k.by}` : ' · погиб' : me && k.id === me.id ? ' · это ты' : ''}`)); li.append(row)
    const young = deep < 9 ? kids(k.id) : []; if (young.length) { const ul = el('ul'); ul.append(...young.map(y => node(y, deep + 1))); li.append(ul) } return li }
  const list = el('ul', 's-tree'); list.append(...roots.map(k => node(k, 0)))
  const name = el('form', 's-name'), input = el('input'), save = el('button', '', 'Назвать'); input.value = me ? me.nick : ''; input.maxLength = 14; input.setAttribute('aria-label', 'Имя существа'); name.append(input, save); name.onsubmit = e => { e.preventDefault(); if (input.value.trim()) { say({ name: input.value }); input.blur(); setTimeout(() => say({ tree: 1 }), 2300) } }
  const top = el('ol', 's-top10'); top.append(...(world && world.top || []).map(t => { const li = el('li', me && t.name === me.name && t.name !== 'Аноним' ? 'me' : ''); li.append(people.named(t.name, t.status), el('span', '', `${t.cells} ${plural(t.cells, 'клетка', 'клетки', 'клеток')} · в воде ${t.alive} · съел ${t.kills}`)); return li }))
  const letters = el('button', 's-switch', tree && tree.quiet ? 'Письма о роде: выключены' : 'Письма о роде: включены'); letters.onclick = () => { say({ quiet: !tree.quiet }); tree.quiet = !tree.quiet; family() }
  box.replaceChildren(shut, el('h2', '', 'Твой род'), people.doors(you && !you.guest ? me : null), ...(world && world.tree ? [wild()] : []), ...(me ? [name] : []), list, ...(world && world.top && world.top.length ? [el('h2', '', 'Крупнейшие роды'), top] : []), ...(tg && tree ? [letters] : []), ...(earned ? [el('p', 's-dim', `Продано за звёзды: ${earned[1]} на ${earned[0]}★. Видят только админы.`)] : [])); if (at) box.scrollTop = at
}
$('kin').onclick = () => { family(); say({ tree: 1 }) }; write($('kin').firstChild, 'Род', { size: 1.5 })
$('self').onclick = () => { if (me) { acts.shut(); self.press(me) } }
$('bay').onclick = () => { if (L) say({ land: false }); else if (world && world.bay) bay() }

// The next cell: three cards, and where on the body it goes.
const CELLS = {
  eye: ['Глаз', 'видишь дальше'], tail: ['Хвост', 'толкает вперёд'], jaw: ['Пасть', 'кусаешь других'], spike: ['Шип', 'ранит того, кто укусит'], shell: ['Панцирь', 'укусы слабее, но тяжёлый'], light: ['Фонарь', 'еда липнет издалека'], belly: ['Живот', 'крошки сытнее'], bud: ['Почка', 'больше детёнышей'], fin: ['Плавник', 'резче поворот'], gas: ['Пузырь', 'тянет вверх'], grip: ['Присоска', 'быстро ползёт по дну'], flesh: ['Тело', 'длиннее и крепче'],
  gland: ['Железа', { front: 'яд в укусе', sides: 'клеит обидчика', back: 'чернила при укусе', around: 'клей и чернила' }],
}
const WAYS = { light: ['Зелень', 'кормится светом у поверхности', 'wayLight'], breath: ['Дыхание', 'крошки сытнее там, где есть кислород', 'wayBreath'], vent: ['Жар', 'кормится у горячих жерл на дне', 'wayVent'], guest: ['Гость', 'съешь зелёного, и он будет кормить тебя', 'wayGuest'] }
const PLACES = { front: 'Спереди', sides: 'С боков', back: 'Сзади', around: 'Вокруг' }
const RARITY = { eye: 0, tail: 0, belly: 0, flesh: 0, fin: 0, jaw: 1, spike: 1, light: 1, gas: 1, grip: 1, shell: 2, gland: 2, bud: 2 }
const does = (kind, at) => { const [, what] = CELLS[kind]; if (typeof what === 'object') return what[at]
  if (kind === 'tail' && at !== 'back') return { front: 'спереди толкает назад', sides: 'помогает поворачивать', around: 'гребёт венчиком' }[at]; if (kind === 'jaw' && at !== 'front') return 'цапает тех, кто рядом'; if (kind === 'spike') return `ранит, если укусят ${{ front: 'спереди', back: 'сзади', sides: 'сбоку', around: 'где угодно' }[at]}`; return what }
const cells = n => `+${n} ${plural(n, 'клетка', 'клетки', 'клеток')}`
function deal() {
  const box = $('pick'), was = box.hidden; box.hidden = !me.offer.length; if (box.hidden) return enliven(null)
  if (was) { place = ''; sound('deal') }
  $('pickTitle').textContent = 'Что вырастить?'
  $('cards').replaceChildren(...me.offer.map((o, n) => { const b = el('button', 's-one'), face = el('span'); b.append(face, el('small')); b.onclick = () => { say({ c: n, ...(place ? { p: place } : {}) }); box.hidden = true; buzz('light') }; b.face = face; return b }))
  me.offer.forEach((o, n) => { const b = $('cards').children[n]; if (o.how === 'way') return card(b.face, { good: true, rank: 3, name: WAYS[o.kind][0], icon: WAYS[o.kind][2] }); card(b.face, { good: true, rank: o.how === 'add' ? RARITY[o.kind] : 3, name: o.how === 'longer' ? 'Длиннее' : o.how === 'more' ? 'Ещё луч' : CELLS[o.kind][0], icon: o.kind }) })
  enliven($('cards').children[1].face)
  $('places').replaceChildren(...['', 'front', 'sides', 'back', 'around'].map(p => { const b = el('button', '', p ? PLACES[p] : 'Сама'); b.onclick = () => { place = p; where() }; b.dataset.p = p; return b })); where()
}
function where() {
  for (const b of $('places').children) b.setAttribute('aria-pressed', b.dataset.p === place)
  me.offer.forEach((o, n) => { if (o.how === 'way') { const small = $('cards').children[n].lastChild; small.textContent = WAYS[o.kind][1]; return }
    const at = place || o.place, b = $('cards').children[n], name = CELLS[o.kind][0].toLowerCase(), n0 = o.how !== 'add' || !place || place === o.place ? o.more : { front: 1, back: 1, sides: 2, around: 5 }[place]
    b.lastChild.textContent = `${o.how === 'longer' ? `${name}: каждый ряд длиннее` : o.how === 'more' ? `${name}: ещё один по кругу` : does(o.kind, at)}, ${cells(n0)}`; b.setAttribute('aria-label', b.lastChild.textContent) })
}

function invite() {
  acts.shut(); const box = $('sheet'); box.dataset.of = 'invite'; box.hidden = false
  box.replaceChildren(el('h2', '', over ? 'Понравилось?' : you && you.guest ? 'Силы продаются в Telegram' : 'Лагуна живёт'), el('p', '', over ? 'Здесь ты играл гостем. В Telegram у тебя будет своё существо и свой род: он живёт, даже когда тебя нет.' : you && you.guest ? 'Здесь ты гость. Там у тебя будет свой род, и платить можно звёздами.' : 'Смотри сколько хочешь. Играть можно в Telegram.'))
  if (bot) { const go = el('a', 's-main', 'Играть в Telegram'); go.href = door ? `${door}web` : `https://t.me/${bot}`; go.target = '_blank'; box.append(go) } else { const go = el('button', 's-main', you && !over ? 'Дальше' : 'Смотреть'); go.onclick = () => { box.hidden = true }; box.append(go) }
}

// Three words of guidance, each until it is done, once in a lifetime.
const HINTS = [[() => easy ? 'Веди одним пальцем: плывёшь туда, куда тянешь' : 'Она живёт сама. Коснись еды или зверя: пойдёт за ним', () => swum > 1.2 || tapsDone > 0], [() => 'Хочешь сам? Возьми круги внизу', () => easy || swum > 1.2 || looked > .8 || performance.now() - hintAt > 9000], [() => 'Светлые крошки: еда', () => ate >= 3], [() => 'Держи «Рывок»: нитро. В повороте заносит, и потом толкает', () => dashed]]
let tapsDone = 0
let hinted = +(kept('sea-hints4') || 0), swum = 0, ate = 0, dashed = false, hintAt = 0
function first() { hintAt = performance.now() }
function hints(now) {
  const box = $('hint'); if (L || hinted >= 4 || !me || !hintAt) return box.hidden = true
  const [text, done] = HINTS[hinted]
  if (done()) { hinted++; keep('sea-hints4', hinted); box.hidden = true; hintAt = now + 600; return }
  // The third waits for the first real danger, and leaves by itself.
  const due = hinted < 3 ? now > hintAt + 500 : me.danger && me.cells > 0
  if (due && box.hidden && $('pick').hidden) { box.textContent = text(); box.hidden = false; if (hinted === 3) setTimeout(() => { dashed = true }, 7000) }
}

// ---------------------------------------------------------------- the helm: two thumbs
// The left one swims: up the page is onward, down is back, the sides are sideways, as the camera looks. The right one
// rises and dives, and turns the view. Each stick is born where its thumb comes down in its half of the water; at
// rest both lie at the bottom to be seen. Let go, and the creature stands. A short tap on a crumb, a creature or a
// sign at the edge: swim there by itself. After a while without a hand its own instincts take over.
/** Easy: one thumb anywhere, the eye stands above and never turns, how deep is the creature's own business. */
let easy = kept('sea-steer') === 'easy'
const RIM = 46, DEAD = 5, TAP = 260, CRUISE = 700
let lock = null, heed = 0, pull = null, touched = -1e9, sent = [0, 0, 0], sentAt = 0, looked = 0
const keys = {}, thumbs = [$('stick'), $('stick2')].map(at => ({ at, id: null, x: 0, y: 0, dx: 0, dy: 0, from: 0, went: false }))
/** Which way the view goes round, how far it leans up, and whether somebody has the helm. */
const nose = { yaw: 0, up: 0, on: false }
// The signs at the edge of the page that may be tapped: where they stand, and where they lead.
const signs = [{ sign: 'goal', on: false, x: 0, y: 0, at: null }, { sign: 'food', on: false, x: 0, y: 0, at: null }]
const water = $('water')
const still = e => { if (e.cancelable) e.preventDefault() }
// Safari's own ideas of what a finger on a page means: a magnifier, a zoom, a swipe back, a page that bounces.
for (const on of ['touchstart', 'touchmove', 'touchend']) water.addEventListener(on, still, { passive: false })
for (const on of ['gesturestart', 'gesturechange', 'contextmenu', 'selectstart', 'dblclick']) addEventListener(on, e => { if (e.target.tagName !== 'INPUT') still(e) }, { passive: false })
function tapped(x, y) {
  let best = 54, what = null
  for (const m of signs) if (m.on && hypot(m.x - x, m.y - y) < 48) return m
  const near = (it, at, weight, wide = 0) => { const [px, py, z] = stage.where(...at); if (z < 1) return; const off = max(0, hypot(px - x, py - y) - wide / z) * weight + z * .15; if (off < best) { best = off; what = it } }
  for (const c of crumbs.values()) if (far(c.at, own.at) < 60) near(c, c.at, 1)
  for (const c of creatures.values()) if (c.id !== own.id && c.shown && c.body && !c.gone && far(c.shown, own.at) < 70) near(c, c.shown, .8, c.body.reach * c.big * innerHeight * .6)
  // Nothing there: the place itself, as far off as the eye is behind.
  if (what) return what
  if (L) { const at = land.ground(stage.eye, stage.through(x, y)); at[1] = own.at[1]; return { spot: true, at } }
  const at = plus(own.at, unit(sub(plus(stage.eye, stage.through(x, y), view.back + 22), own.at)), 24); at[1] = max(1.5, min((world ? world.deep : 34) - 2, at[1])); return { spot: true, at }
}
/** Draws a stick where its thumb is, or at rest at the bottom of its half. */
function show(t) {
  t.at.hidden = easy && (t === thumbs[1] || !t.went); if (!t.went) { t.x = t === thumbs[0] ? 66 : innerWidth - 66; t.y = $('want').getBoundingClientRect().top - 66; t.dx = t.dy = 0 }
  t.at.style.transform = `translate(${t.x}px,${t.y}px)`; t.at.firstElementChild.style.transform = `translate(${t.dx}px,${t.dy}px)`; t.at.classList.toggle('on', t.went)
}
const rest = () => thumbs.forEach(t => { if (!t.went) show(t) })
addEventListener('resize', rest); setInterval(rest, 1000); rest()
water.addEventListener('pointerdown', e => {
  wake(); if ($('sheet').dataset.of !== 'invite') $('sheet').hidden = true
  const t = thumbs[easy || e.clientX < innerWidth / 2 ? 0 : 1]
  // A second finger, wherever it lands, is a dash.
  if (t.id !== null) { if (easy) { second = e.pointerId; burn(true) } return }
  Object.assign(t, { id: e.pointerId, bx: e.clientX, by: e.clientY, from: performance.now(), went: false })
  try { water.setPointerCapture(e.pointerId) } catch { /* it has left */ }
})
water.addEventListener('pointermove', e => {
  const t = thumbs.find(t => t.id === e.pointerId); if (!t) return
  if (!t.went) { if (hypot(e.clientX - t.bx, e.clientY - t.by) < DEAD) return; t.went = true; felt.holds++; t.x = t.bx; t.y = t.by; lock = null; buzz('light') }
  let dx = e.clientX - t.x, dy = e.clientY - t.y; const l = hypot(dx, dy)
  if (l > RIM) { const k = 1 - RIM / l; t.x += dx * k; t.y += dy * k; dx -= dx * k; dy -= dy * k }
  t.dx = dx; t.dy = dy; show(t)
})
const felt = { cancels: 0, holds: 0, gap: 0, n: 0, slow: 0, off: 0 }
const lift = e => {
  if (e.type === 'pointercancel') felt.cancels++
  if (e.pointerId === second) { second = null; burn(false) }
  const t = thumbs.find(t => t.id === e.pointerId); if (!t) return
  if (e.type === 'pointerup' && !t.went && own.at && performance.now() - t.from < TAP) { lock = tapped(t.bx, t.by); if (lock) { buzz('light'); tapsDone++; if (!lock.sign) spray(lock.shown || lock.at, 10, [.7, 1, .95], { speed: 2.5, size: .16, life: .6 }) } }
  t.id = null; t.went = false; show(t)
}
for (const on of ['pointerup', 'pointercancel', 'lostpointercapture']) water.addEventListener(on, lift)
addEventListener('keydown', e => { if (e.target.tagName === 'INPUT') return; keys[e.code] = true; if (e.code === 'Space' && !e.repeat) burn(true) }); addEventListener('keyup', e => { keys[e.code] = false; if (e.code === 'Space') burn(false) })
const loose = () => { burn(false); for (const t of thumbs) { t.id = null; t.went = false; show(t) } for (const k in keys) keys[k] = false }
const MODES = [['self', 'Сама', 'Живёт без тебя, пока не возьмёшь', 'Ест, растёт и убегает сама. Коснись еды или зверя: пойдёт за ним. Возьми круги: левый плывёт, правый вверх, вниз и поворот. Отпустил: снова сама.'], ['easy', 'Один палец', 'Запасной способ', 'Камера сверху. Веди пальцем: плывёшь туда, куда тянешь.']]
/** Which way to swim is chosen on a sheet that says what each is for. */
function helm() {
  const box = $('sheet'); acts.shut(); box.dataset.of = 'helm'; box.hidden = false
  box.replaceChildren(el('h2', '', 'Управление'), ...MODES.map(([id, name, short, long]) => { const b = el('button', 's-mode'); b.setAttribute('aria-pressed', (id === 'easy') === easy); b.append(el('b', '', name), el('i', '', short), el('span', '', long)); b.onclick = () => { easy = id === 'easy'; keep('sea-steer', id); loose(); nose.on = false; document.body.classList.toggle('easy', easy); box.hidden = true; note(`${name}: ${short.toLowerCase()}`) }; return b }), el('small', '', 'Нитро держи: чем дольше заносит в повороте, тем сильнее толчок'))
}
// All that is said and asked over the water can be put away: one of them by a short tap on it, which still goes through to
// the water, the goal at the foot down to its two lines and the cards to their question, and all at once by the eye, until it is touched again.
let bare = kept('sea-bare') === '1'
function bared() { document.body.classList.toggle('bare', bare); const b = $('bare'); b.setAttribute('aria-pressed', !bare); b.setAttribute('aria-label', bare ? 'Показать подсказки и цели' : 'Скрыть подсказки и цели') }
$('bare').onclick = () => { bare = !bare; keep('sea-bare', bare ? 1 : 0); if (bare) living.away(); bared() }; bared()
$('want').classList.toggle('folded', kept('sea-fold') === '1')
let press = null
document.addEventListener('pointerdown', e => { press = { id: e.pointerId, x: e.clientX, y: e.clientY, at: performance.now(), on: e.target } }, true)
document.addEventListener('pointerup', e => {
  const p = press; press = null; if (p && p.id === e.pointerId && performance.now() - p.at < 300 && hypot(e.clientX - p.x, e.clientY - p.y) < 12 && !p.on.closest('#offer') && living.away()) return; if (!p || bare || p.id !== e.pointerId || performance.now() - p.at > 300 || hypot(e.clientX - p.x, e.clientY - p.y) > 12 || p.on.closest('button, a, .s-sheet, .s-tray, .s-editor')) return
  for (const id of ['wonder', 'rise', 'note', 'hint', 'doom', 'tale', 'show', 'pickTitle', 'want']) {
    const box = $(id), r = box.getBoundingClientRect(); if (box.hidden || up.active() && (id === 'want' || id === 'pickTitle') || !r.width || e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) continue
    if (id === 'pickTitle') $('pick').classList.toggle('folded'); else if (id === 'want') keep('sea-fold', box.classList.toggle('folded') ? 1 : 0); else { box.hidden = true; if (id === 'doom' || id === 'tale') box.dataset.off = box.dataset.of; if (id === 'show' && world && world.show) box.dataset.off = world.show.id }
    return
  }
}, true)
$('helm').onclick = helm; document.body.classList.toggle('easy', easy)
addEventListener('blur', loose); document.addEventListener('visibilitychange', () => { if (document.hidden) loose() })
/** The nitro, for as long as it is held: the same numbers as in sea.rs. */
let second = null
const BURNS = .42, FILLS = .11, SLIDES = 2.2, ASIDE = .86
function burn(on) {
  // On land a tap of it is a hop, and held it is a run.
  if (!on) { if (own.burn) { own.burn = false; say({ b: false }); if (L && performance.now() - own.lit < 230 && !own.lift) { own.fall = L.more.jump; own.lift = .01 } } return }
  if (!me || me.rung < 3 && !L || own.burn) return
  if ((own.nitro || 0) < .13) { buzz('light'); return }
  own.burn = true; own.lit = performance.now(); own.jolt = L ? .4 : 1; say({ b: true }); dashed = hinted >= 3 || dashed; buzz('medium'); sound('dash'); wake()
}
$('dash').addEventListener('pointerdown', e => { e.preventDefault(); try { $('dash').setPointerCapture(e.pointerId) } catch { /* it has left */ } burn(true) })
for (const up of ['pointerup', 'pointercancel', 'lostpointercapture']) $('dash').addEventListener(up, () => burn(false))
/** What the nitro does to the creature this frame: how well it holds the water, and the slide. */
function nitro(dt, pace) {
  own.nitro = own.nitro ?? me.nitro ?? 0
  const beats = L && L.more.wings && own.burn && performance.now() - own.lit > 230; if (own.burn) { own.nitro -= BURNS * (beats ? .5 : 1) * dt; if (own.nitro <= 0) burn(false) } else own.nitro += (me.rung >= 7 ? 1.6 : 1) * FILLS * dt
  if (!own.burn) own.nitro += ((me.nitro ?? 0) - own.nitro) * min(1, dt * .8)
  const fast = hypot(...own.vel), way = unit(own.want), going = unit(own.vel), aside = way[0] * going[0] + way[1] * going[1] + way[2] * going[2]
  if (nose.on && (own.burn || own.slide > 0) && hypot(...own.want) > .3 && fast > 7 && aside < ASIDE) { own.slide = min(1.6, (own.slide || 0) + dt); own.nitro += .6 * dt } else {
    if (own.slide >= .5) { own.vel = plus(own.vel, way, pace * .5 * own.slide); own.jolt = 1; own.kick = own.slide; buzz('heavy'); tone(220, 1100, .35, .16, 'sawtooth'); spray(own.at, 40, heat(own.slide), { speed: 9, size: .24, life: .9 }) }
    own.slide = 0
  }
  own.nitro = max(0, min(1, own.nitro)); own.rush = (own.rush || 0) + ((own.burn ? 1 : own.kick > 0 ? .8 : 0) - (own.rush || 0)) * (1 - exp(-dt * 7)); own.kick = max(0, (own.kick || 0) - dt * 1.6); own.jolt = max(0, (own.jolt || 0) - dt * 3.2)
  $('dash').style.setProperty('--rest', 1 - own.nitro); $('dash').classList.toggle('lit', !!own.burn); roar(own.rush, own.slide)
}
/** A slide's sparks: blue, then gold, then rose, as it grows. */
const heat = t => t < .5 ? [.4, .85, 1] : t < 1 ? [1, .78, .3] : [1, .4, .75]
let wind = null
function roar(rush, slide) {
  if (!ears || !loud) { if (wind) wind.gain.gain.value = 0; return }
  if (!wind) { const long = ears.sampleRate * 2, b = ears.createBuffer(1, long, ears.sampleRate), d = b.getChannelData(0); for (let n = 0; n < long; n++) d[n] = random() * 2 - 1; const from = ears.createBufferSource(), band = ears.createBiquadFilter(), gain = ears.createGain(); from.buffer = b; from.loop = true; band.type = 'bandpass'; band.Q.value = .9; gain.gain.value = 0; from.connect(band).connect(gain).connect(ears.destination); from.start(); wind = { band, gain } }
  wind.gain.gain.value = rush * .13 + min(1, slide) * .07; wind.band.frequency.value = 260 + rush * 900 + slide * 500
}
for (const b of [$('dash'), $('acts')]) for (const on of ['touchstart', 'touchend']) b.addEventListener(on, e => { if (b.id === 'dash') still(e) }, { passive: false })
for (const c of [$('dash').querySelector('canvas')]) write(c, 'Рывок', { size: 2 })

/** How a thumb leans, from -1 to 1 to the right and up; nothing within a few points of its middle. */
function lean(n) {
  const t = thumbs[n]
  if (t.went) { const l = hypot(t.dx, t.dy), k = max(0, l - 6) / (RIM - 6); return l ? [t.dx / l * k, -t.dy / l * k] : [0, 0] }
  const k = (a, b) => (keys[a] ? 1 : 0) - (keys[b] ? 1 : 0)
  return n ? [k('ArrowRight', 'ArrowLeft'), k('ArrowUp', 'ArrowDown')] : [k('KeyD', 'KeyA'), k('KeyW', 'KeyS')]
}
const round1 = a => Math.atan2(sin(a), cos(a))
function steer(now, dt) {
  let want = [0, 0, 0]; const [side, on] = lean(0), [round, rise] = lean(1), busy = side || on || round || rise
  if (busy || lock || thumbs.some(t => t.id !== null)) touched = now
  if (!own.at || !me || now - touched > CRUISE) { if (nose.on && me) { say({ l: 1 }); sent = [0, 0, 0] } nose.on = false; lock = null } else {
    if (!nose.on) { nose.on = true; nose.yaw = easy ? 0 : view.yaw; nose.up = 0 }
    if (busy) lock = null
    if (side || on) swum += dt
    if (round || rise) looked += dt
    // Going aside the view comes round a little by itself, so that one thumb is enough for a long way.
    if (easy) { nose.yaw = 0; nose.up = 0 } else nose.yaw = round1(nose.yaw + (Math.sign(round) * abs(round) ** 1.4 * 2.4 + side * .8 * (on < -.4 ? 0 : 1)) * dt)
    if (!easy) nose.up += (rise - nose.up) * (1 - exp(-dt * 6))
    const f = [sin(nose.yaw), 0, cos(nose.yaw)], r = [cos(nose.yaw), 0, -sin(nose.yaw)]
    want = [f[0] * on + r[0] * side, rise, f[2] * on + r[2] * side]
    if (easy) {
      // Whatever is to be eaten near its way, above or below, it goes level with; with nothing near, it keeps to the
      // middle of the water, where most of the food hangs.
      if (now >= heed) { heed = now + 90; pull = null; let best = 1e9; const l0 = hypot(want[0], want[2]); for (const c of crumbs.values()) { const d = sub(c.at, own.at), l = hypot(d[0], d[2]); if (l > 20) continue; const a = l0 && l > 1 ? (d[0] * want[0] + d[2] * want[2]) / (l * l0) : 1, score = l * (2.2 - a * 1.2) + abs(d[1]) * .8; if (a > .2 && score < best) { best = score; pull = c } } }
      const top = (world ? world.deep : 34) - 9, d = pull && crumbs.has(pull.n) ? sub(pull.at, own.at) : null, l = d ? hypot(d[0], d[2]) : 0
      const sink = d ? max(-1, min(1, d[1] / max(1.4, l * .8))) : max(-.3, min(.3, (top * .55 - own.at[1]) * .06))
      if (side || on) { want[1] = own.at[1] > top ? min(sink, -.2) : sink; if (d && l > .5) { const w = hypot(want[0], want[2]), help = .35; want[0] = want[0] * (1 - help) + d[0] / l * w * help; want[2] = want[2] * (1 - help) + d[2] / l * w * help } }
    }
    // While the right thumb does not say how deep, a crumb on the way does.
    const flat = hypot(want[0], want[2])
    if (!easy && flat > .2 && !rise) {
      if (now >= heed) { heed = now + 100; pull = null; let best = 15; for (const c of crumbs.values()) { const d = sub(c.at, own.at), l = hypot(d[0], d[2]); if (l < best && abs(d[1]) < 9 && (d[0] * want[0] + d[2] * want[2]) / (l * flat || 1) > .85) { best = l; pull = c } } }
      if (pull && crumbs.has(pull.n)) { const d = sub(pull.at, own.at), l = max(1.5, hypot(d[0], d[2])); want = [want[0] * .7 + d[0] / l * flat * .3, max(-.8, min(.8, d[1] / l)), want[2] * .7 + d[2] / l * flat * .3] }
    }
    if (lock) {
      const gone = lock.spot ? far(lock.at, own.at) < 3 : lock.sign ? !lock.on : lock.at && !lock.shown ? !crumbs.has(lock.n) : lock.gone || !creatures.has(lock.id)
      if (gone) lock = null; else { const d = sub(lock.shown || lock.at, own.at); want = unit(d)
        // Whoever cannot be eaten is followed at a distance, not swum into.
        if (lock.shown && !(me.food_ids || []).includes(lock.id)) { const room = lock.body.reach * lock.big + 5, l = hypot(...d); want = want.map(x => x * max(0, min(1, (l - room) / 4))) }
        if (!easy && hypot(d[0], d[2]) > 2) nose.yaw += round1(Math.atan2(d[0], d[2]) - nose.yaw) * min(1, dt * 4) }
    }
    if (own.at[1] < 1.6) want[1] = max(0, want[1])
    if (world && world.deep && own.at[1] > world.deep - 1.6) want[1] = min(0, want[1])
    const l = hypot(...want); if (l > 1) want = want.map(x => x / l)
  }
  if (L) { want[1] = 0; if (lock && lock.sign !== 'goal' && !lock.spot) { const l = hypot(want[0], want[2]); if (l > .05) want = [want[0] / l, 0, want[2] / l] } }
  own.want = want
  const turned = hypot(...sub(want, sent))
  // At the helm it says so even while it stands: silence would wake the instincts.
  if (me && nose.on && (turned > .02 && now - sentAt > 110 || now - sentAt > 1200)) { sent = want; sentAt = now; say({ s: want.map(x => round2(x)) }) }
}
const round2 = x => Math.round(x * 1000) / 1000

// ---------------------------------------------------------------- sounds, small and wet
let ears = null, loud = kept('sea-sound') !== '0', pitch = 0
function wake() { if (!ears && loud) try { ears = new (window.AudioContext || window.webkitAudioContext)() } catch { /* no sound here */ } if (ears && ears.state === 'suspended') ears.resume(); if (ears && loud) band() }

// ---------------------------------------------------------------- the music: the island's orchestra, heard under water
// Two rooms play all the time and only their doors move: in the one a calm piece and a bright one take turns, in the
// other the dark one waits for a hunter, a red moon or a night. Each piece fades in over the end of the one before.
let halls = null
function band() {
  if (halls) return
  const hall = (...names) => { const gain = ears.createGain(); gain.gain.value = 0; gain.connect(ears.destination); return { gain, names, turn: 0, next: 0, tunes: {} } }
  halls = { peace: hall('sea_calm', 'sea_golden'), dread: hall('sea_hell') }
  setInterval(() => {
    if (!ears || ears.state !== 'running') return
    const hunted = !!me && (!!(me.danger && me.danger[1]) || air.blood || !!(world && world.show && world.show.on && world.show.id === 'night')), now = ears.currentTime, open = loud ? 1 : 0
    halls.peace.gain.gain.setTargetAtTime(open * (hunted ? .12 : .5), now, hunted ? .5 : 2.5); halls.dread.gain.gain.setTargetAtTime(open * (hunted ? .5 : 0), now, hunted ? .7 : 3)
    for (const h of Object.values(halls)) if (now > h.next - 5) turn(h)
  }, 500)
}
async function turn(h) {
  const name = h.names[h.turn++ % h.names.length]; h.next = 1e9
  try {
    const tune = h.tunes[name] || (h.tunes[name] = await ears.decodeAudioData(await (await fetch(new URL(`${name}.mp3`, import.meta.url))).arrayBuffer()))
    const from = ears.createBufferSource(), at = ears.currentTime + .1; from.buffer = tune; from.connect(h.gain); from.start(at + (h.last ? max(0, h.last - at - 4) : 0)); h.last = at + (h.last ? max(0, h.last - at - 4) : 0) + tune.duration; h.next = h.last
  } catch { h.next = ears.currentTime + 20 }
}
function tone(from, to, long, vol = .12, type = 'sine', after = 0) { if (!ears || !loud) return; const t = ears.currentTime + after, o = ears.createOscillator(), g = ears.createGain(); o.type = type; o.frequency.setValueAtTime(from, t); o.frequency.exponentialRampToValueAtTime(to, t + long); g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(vol, t + .01); g.gain.exponentialRampToValueAtTime(.0001, t + long); o.connect(g).connect(ears.destination); o.start(t); o.stop(t + long + .02) }
function sound(what) {
  if (what === 'eat') { pitch = min(12, pitch + 1); tone(330 * 2 ** (pitch / 12), 660 * 2 ** (pitch / 12), .11) } else if (what === 'grow') [0, 4, 7, 12].forEach((n, i) => tone(392 * 2 ** (n / 12), 396 * 2 ** (n / 12), .4, .09, 'triangle', i * .07)); else if (what === 'birth') [0, 5, 9].forEach((n, i) => tone(523 * 2 ** (n / 12), 700 * 2 ** (n / 12), .22, .08, 'sine', i * .1))
  else if (what === 'bite') tone(190, 70, .16, .2, 'square'); else if (what === 'hurt') tone(130, 48, .3, .3, 'sawtooth'); else if (what === 'death') tone(300, 40, 1.1, .25, 'triangle'); else if (what === 'dash') tone(180, 620, .22, .1); else if (what === 'tick') tone(900, 700, .03, .04); else if (what === 'deal') [0, 7].forEach((n, i) => tone(520 * 2 ** (n / 12), 540 * 2 ** (n / 12), .16, .08, 'triangle', i * .08))
}
setInterval(() => { pitch = max(0, pitch - 2) }, 1200)
$('sound').setAttribute('aria-pressed', loud); $('sound').onclick = () => { loud = !loud; keep('sea-sound', loud ? 1 : 0); $('sound').setAttribute('aria-pressed', loud); wake() }
function fed(worth) { ate++; sound('eat'); if (worth > 1) buzz('light'); const f = $('fill').parentNode; if (f.animate) f.animate([{ transform: 'scaleY(1.7)' }, { transform: 'none' }], { duration: 220 }) }

// ---------------------------------------------------------------- the sand and what stands on it
const gardens = new Map()
function garden(i, k) {
  const name = `${i},${k}`; let g = gardens.get(name); if (g && world) return g
  let s = (i * 73856093 ^ k * 19349663) >>> 0 || 1; const r = () => (s = s * 16807 % 2147483647) / 2147483647; r()
  g = []; const x = (i + r()) * 17, z = (k + r()) * 17, sort = r(), link = (a, b) => { g[a].near.push(b); g[b].near.push(a) }
  if (hypot(x, z) < (world ? world.wide : 80) + 12) {
    if (sort < .34) for (let n = 0; n < 4; n++) { g.push({ at: [x + (r() - .5) * 3.4, r() * .7, z + (r() - .5) * 3.4], r: 1 + r() * 1.7, c: mix([.3, .36, .42], [.42, .38, .36], r()), kind: 6, near: [] }); if (n) link(n, n - 1) }
    else if (sort < .62) { const c = hue(r() * 256, .6, .6), arms = 3 + floor(r() * 3); g.push({ at: [x, .3, z], r: 1.1, c, kind: 6, near: [] }); for (let a = 0; a < arms; a++) { const t = a / arms * 6.28 + r(), lean = .35 + r() * .4; let last = 0; for (let n = 1; n < 5; n++) { g.push({ at: [x + cos(t) * lean * n, .4 + n * .85, z + sin(t) * lean * n], r: .55 - n * .05, c: mix(c, [1, .95, .85], n * .13), kind: 6, near: [] }); link(last, g.length - 1); last = g.length - 1 } } }
    else if (sort < .85) for (let a = 0; a < 3; a++) { const bx = x + (r() - .5) * 3, bz = z + (r() - .5) * 3, tall = 10 + floor(r() * 8), c = mix([.12, .5, .3], [.5, .62, .2], r()); for (let n = 0; n < tall; n++) { g.push({ at: [bx, n * .66, bz], r: .5 - n * .02, c: mix(c, [.75, .9, .4], n / tall * .6), kind: 6, near: [], sway: n * n * .008, turn: a * 2 + x }); if (n) link(g.length - 1, g.length - 2) } }
  }
  gardens.set(name, g); if (gardens.size > 600) gardens.delete(gardens.keys().next().value); return g
}
function sand(time, sight) {
  const a = stage.ahead, e = stage.eye; if (e[1] > sight * 1.5) return
  const reach = min(4, Math.ceil(sight / 17)), i0 = floor(e[0] / 17), k0 = floor(e[2] / 17)
  for (let i = -reach; i <= reach; i++) for (let k = -reach; k <= reach; k++) {
    const x = (i0 + i + .5) * 17 - e[0], z = (k0 + k + .5) * 17 - e[2]; if (x * a[0] + z * a[2] - e[1] * a[1] < -14) continue
    // What would stand between the eye and the creature is not there.
    const g = garden(i0 + i, k0 + k), first = stage.n; if (g.length && hypot(g[0].at[0] - e[0], g[0].at[2] - e[2]) < view.back * .85 && e[1] < 14) continue
    for (const s of g) { const w = s.sway ? [sin(time * .7 + s.turn + s.at[1] * .25) * s.sway, cos(time * .5 + s.turn) * s.sway * .6] : [0, 0]; stage.add(s.at[0] + w[0], s.at[1], s.at[2] + w[1], s.r, ...s.c, s.kind, ...[0, 1, 2, 3].map(n => s.near[n] === undefined ? -1 : first + s.near[n]), 0, 1, 0, 0) }
  }
}
const dust = Array.from({ length: 260 }, () => [random() * 48, random() * 48, random() * 48, .02 + random() * .035, random() * 6.3])

// ---------------------------------------------------------------- the camera: behind, and never in a hurry
const view = { yaw: 0, yawV: 0, tilt: -.16, tiltV: 0, back: 9, lift: .1, on: null, set: false }
let idle = 0
function camera(at, head, reach, dt) {
  // With the hand off for a while it comes round to look the creature in the face.
  idle = nose.on || !me ? 0 : idle + dt; const about = idle > 4 ? min(2.5, (idle - 4) * .5) : 0
  const want = Math.atan2(head[0], head[2]) + about; let d = want - view.yaw; d = Math.atan2(sin(d), cos(d))
  if (!view.set) { view.yaw = want; view.on = [...at]; view.set = true; d = 0 }
  const flat = hypot(head[0], head[2]), k = flat > .25 ? 4.4 : .6
  // Behind a ship it sits fast: what is on the right of the page is to the right of the nose, always.
  const tilt = nose.on ? -.26 + nose.up * .34 : -.3 + max(-.75, min(.6, Math.asin(max(-1, min(1, head[1]))) * .62))
  if (L && !easy) view.lean = .17 + .2 * (view.throng || 0); else view.lean = 0
  if (easy && me) {
    // It stands above and a little behind, looks one way for ever, and only follows.
    view.yaw += round1(-view.yaw) * (1 - exp(-dt * 5)); view.yawV = view.tiltV = 0; view.tilt += (-.92 - view.tilt) * (1 - exp(-dt * 4))
  } else if (nose.on) { view.yaw += round1(nose.yaw - view.yaw) * (1 - exp(-dt * 10)); view.yawV = 0; view.tilt += (tilt - view.lean - view.tilt) * (1 - exp(-dt * 7)); view.tiltV = 0 } else {
    view.yawV += (d * k - view.yawV * 4.2) * dt; view.yaw += view.yawV * dt
    view.tiltV += ((tilt - view.lean - view.tilt) * 4 - view.tiltV * 4) * dt; view.tilt += view.tiltV * dt
  }
  // Among a tribe the eye stands higher and farther off, so that nobody is before it.
  if (L && me) { let n = 0; for (const c of creatures.values()) if (c.id !== own.id && c.shown && !c.gone && far(c.shown, at) < 12) n++; view.throng = (view.throng || 0) + (min(1, n / 4) - (view.throng || 0)) * (1 - exp(-dt * 1.5)) } else view.throng = 0
  const back = (6.5 + reach * 3.3) * (easy && me ? 1.75 : 1) * (1 + .22 * view.throng); view.back += (back - view.back) * (1 - exp(-dt * 1.2)); view.on = view.on.map((x, i) => x + (at[i] - x) * (1 - exp(-dt * 9)))
  const ahead = [sin(view.yaw) * cos(view.tilt), sin(view.tilt), cos(view.yaw) * cos(view.tilt)], right = [cos(view.yaw), 0, -sin(view.yaw)], up = [ahead[1] * right[2] - ahead[2] * right[1], ahead[2] * right[0] - ahead[0] * right[2], ahead[0] * right[1] - ahead[1] * right[0]]
  // While the cards are out the creature stands above them.
  view.lift += ((!$('sheet').hidden && $('sheet').dataset.of === 'self' ? -.3 : easy && me ? $('pick').hidden ? 0 : .1 : $('pick').hidden ? L ? -.12 : .1 : .2) - view.lift) * (1 - exp(-dt * 2.5))
  const eye = plus(plus(view.on, ahead, -view.back), up, view.back * view.lift); eye[1] = max(self.open() && !L ? 12 : .8, eye[1]); // over the sand while bodies are on show, or it would hide their bellies
  if (L) eye[1] = max(eye[1], land.floorAt(eye[0], eye[2]) + 1.3)
  stage.close = view.back * .62
  // Speed is seen: the view widens, and a start or a throw shakes it a little.
  const rush = me ? own.rush || 0 : 0, jolt = me ? (own.jolt || 0) ** 2 * .22 : 0; if (jolt > .002) { eye[0] += (random() - .5) * jolt; eye[1] += (random() - .5) * jolt; eye[2] += (random() - .5) * jolt }
  stage.begin(eye, right, up, ahead, Math.tan((innerHeight > innerWidth ? .58 : .46) * (1 + .24 * rush)))
}

// ---------------------------------------------------------------- each frame
const RUNGS = [[2, 1, 2], [1.5, 1, 2], [1.25, 0, 2], [1, 0, 1], [.75, 0, 1]]
let tried = 0, enough = 21, rung = matchMedia('(pointer: coarse)').matches ? 2 : 0, last = performance.now(), spent = 0, frames = 0, sight = 40, names = []
function mark(n) { while (names.length <= n) { const s = el('span'); s.append('', el('small')); $('marks').append(s); names.push(s) } return names[n] }
function put(node, x, y) { node.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px)` }
/** Points at a place from the edge of the page, or stands over it. */
function point(node, at, always) {
  let [x, y, z] = stage.where(...at); const w = innerWidth, h = innerHeight, low = L ? 340 : 190, out = z < 0 || x < 30 || x > w - 30 || y < 120 || y > h - low
  if (!out && !always) { node.hidden = true; return false }
  let dx = x - w / 2, dy = y - h / 2; if (z < 0) { dx = -dx; dy = abs(dy) + h * .3 }
  const l = hypot(dx, dy) || 1, k = out ? min((w / 2 - 34) / max(1, abs(dx)), (h / 2 - (dy > 0 ? low - 20 : 170)) / max(1, abs(dy))) : 1
  node.hidden = false; node.at = [w / 2 + dx * k, h / 2 + dy * k]; put(node, ...node.at); node.firstElementChild.style.rotate = `${out ? Math.atan2(dx / l, -dy / l) : Math.PI}rad`; return true
}

// How it runs on this phone, once in twenty seconds of play, for whoever mends it: numbers alone, nothing of who plays.
setInterval(() => { if (!me || felt.n < 60 || document.hidden) return; const f = felt; fetch(`now?how=fps${round(1000 / (f.gap / f.n))}-slow${round(100 * f.slow / f.n)}-rung${rung}-off${f.off.toFixed(1)}-holds${f.holds}-cancels${f.cancels}-${easy ? 'easy' : 'two'}-${innerWidth}x${innerHeight}@${devicePixelRatio}-${inside ? 'tg' : 'web'}`).catch(() => {}); Object.assign(felt, { cancels: 0, holds: 0, gap: 0, n: 0, slow: 0, off: 0 }) }, 20000)
if (key) window.fly = { own, nose, view, say, isle: () => L, me: () => me, halls: () => halls, ears: () => ears }
/** What a rung has given that is no organ, seen about the body: breath in bubbles, venom in drops, a reef lord's ring of
 *  lights, and a leviathan's two. */
function signsOf(rung, c, r, time) {
  if (rung >= 9 && random() < .09) motes.push({ at: plus(c.shown, c.head, r * .8), v: [(random() - .5) * 1.4, 1.5, (random() - .5) * 1.4], life: 2, all: 2, size: .12 + random() * .16, colour: [.75, 1, 1], rise: 2.4 })
  if (rung >= 13 && random() < .12) motes.push({ at: plus(c.shown, [random() - .5, random() - .5, random() - .5], r * 1.2), v: [0, -.4, 0], life: 1.5, all: 1.5, size: .16, colour: [.6, 1, .25], rise: -1 })
  const ring = (many, wide, tilt, turn, size, colour) => { for (let n = 0; n < many; n++) { const a = n / many * 6.283 + time * turn; stage.spark(c.shown[0] + cos(a) * wide, c.shown[1] + sin(a) * wide * tilt, c.shown[2] + sin(a) * wide, size, ...colour, .9); stage.spark(c.shown[0] + cos(a) * wide, c.shown[1] + sin(a) * wide * tilt, c.shown[2] + sin(a) * wide, -size * 4, ...colour, .25) } }
  if (rung >= 15) ring(6, r * .75 + 1, .3, .8, .2, [1, .82, .35])
  if (rung >= 17) ring(10, r * .95 + 1.6, -.35, -.55, .26, [.5, .95, 1])
}

function frame(now) {
  requestAnimationFrame(frame)
  const gap = now - last; last = now; if (gap > 400) { frames = spent = 0; return }
  const dt = min(.12, gap / 1000), time = now / 1000; if (lag === null) return
  felt.gap += gap; felt.n++; if (gap > 40) felt.slow++; felt.off = max(felt.off, own.off || 0)
  spent += gap; if (++frames >= 24) {
    const took = spent / frames, set = n => { rung = n; const [scale, fine] = RUNGS[rung]; stage.scale = min(scale, devicePixelRatio || 1); stage.fine = fine }
    // A step down that brought nothing is taken back: the phone holds itself to so many frames, as when it saves its
    // battery, and a worse picture does not change that.
    if (tried) { if (took > tried * .86) { set(max(0, rung - 1)); enough = max(enough, took * 1.25) } tried = 0 } else if (took > enough && rung < RUNGS.length - 1) { tried = took; set(rung + 1) }
    frames = spent = 0
  }
  if (up.active()) { motes.length = clouds.length = 0; return up.frame(stage, time, dt) }
  const when = (now - lag) / 125 - 2.4
  for (const c of creatures.values()) {
    if (c.gone && now - c.gone > 900) { creatures.delete(c.id); continue }
    const p = c.past; let k = p.length - 1; while (k > 0 && p[k].t > when) k--
    const a = p[k], b = p[min(k + 1, p.length - 1)], part = b.t > a.t ? max(0, min(1, (when - a.t) / (b.t - a.t))) : 0
    c.shown = mix(a.at, b.at, part); c.head = mix(a.head, b.head, part); c.right = mix(a.right, b.right, part); c.phase = a.phase; c.drive = a.drive; c.phaseAt = a.t
    if (b === a && when > a.t) c.shown = plus(c.shown, a.vel, min(2, when - a.t) * .125)
  }
  // The player's own.
  let lead = creatures.get(own.id)
  if (lead && me) {
    const newest = lead.past[lead.past.length - 1]
    if (!own.at || far(own.at, newest.at) > 14) { own.at = [...newest.at]; own.vel = [...newest.vel]; own.head = [...newest.head]; own.trail = null; own.err = null }
    // The same law as the server's for a creature under a hand (HELM_EASE and CRUISE in sea.rs): so its own place and
    // the server's agree, and nothing is pulled back.
    const flown = nose.on && !me.auto, pace = max(6, me.cruise || me.pace) * (own.burn ? 2 : 1), flow = me.flow || [0, 0, 0], goal = flown ? own.want.map((x, i) => x * pace + flow[i]) : newest.vel, e = 1 - exp(-(flown ? own.burn || own.slide > 0 ? SLIDES : 6 : 2.4) * dt)
    nitro(dt, pace)
    own.vel = own.vel.map((v, i) => v + (goal[i] - v) * e); own.at = plus(own.at, own.vel, dt)
    if (flown) {
      // What else moves it there moves it here: bodies that are in the way, the round edge, the floor under a large one.
      const wide = lead.body ? lead.body.reach * lead.big : .5
      for (const c of creatures.values()) if (c !== lead && c.shown && c.body && !c.gone && c.big <= lead.big * 2) { const gap = far(c.shown, own.at), room = (c.body.reach * c.big + wide) * .55; if (gap < room && gap > .01) own.at = plus(own.at, unit(sub(own.at, c.shown)), (room - gap) * (1 - exp(-1.8 * dt))) }
      if (world && world.wide) { const wide = L ? L.wide + min((own.lift || 0) * 4, 16) : world.wide, out = hypot(own.at[0], own.at[2]); if (out > wide) { own.at = [own.at[0] * wide / out, own.at[1], own.at[2] * wide / out] } }
      own.at[1] = max(min(4, wide * .45) + .5, own.at[1])
      // What the server says is where the creature was a while ago, by as much as the way there and back takes. It is
      // held against the player's own past, not its present: along a way both agree on nothing is ever pulled back.
      const trail = own.trail || (own.trail = []); trail.push([now, own.at]); while (trail[0][0] < now - 1300) trail.shift()
      if (newest.t !== own.heard) { own.heard = newest.t; let best = 1e9; for (const [, at] of trail) { const d = far(at, newest.at); if (d < best) { best = d; own.err = sub(newest.at, at) } } own.off = best }
      const part = (own.err || [0, 0, 0]).map(x => x * (1 - exp(-dt * (own.off > 3 ? 5 : 2)))); own.err = sub(own.err || [0, 0, 0], part); own.at = plus(own.at, part); for (const one of trail) one[1] = plus(one[1], part)
    } else { own.trail = null; own.err = null; const there = plus(newest.at, newest.vel, .125 * min(3, max(0, (now - lag) / 125 - newest.t + .8))); own.at = mix(own.at, there, 1 - exp(-dt * 3.5)) }
    if (L) { const beats = L.more.wings && own.burn && now - own.lit > 230; if (beats) own.fall = min(4.5, (own.fall || 0) + 30 * dt); if (own.lift || own.fall) { own.lift = min(9, (own.lift || 0) + own.fall * dt); if (!beats) own.fall = max(L.more.wings ? -2.2 : -40, own.fall - 20 * dt); if (own.lift <= 0) own.lift = own.fall = 0 } own.ride = (own.ride || L.ride) + (L.ride - (own.ride || L.ride)) * min(1, dt * 4); own.at[1] = land.floorAt(own.at[0], own.at[2]) + own.ride + (own.lift || 0); lead.lift = own.lift || 0; lead.surge = own.rush }
    else own.at[1] = max(.8, min(world && world.deep ? world.deep - 1 : 1e3, own.at[1]))
    const speed = hypot(...own.vel); if (flown ? hypot(own.want[0], own.want[2]) > .15 : speed > .8) own.head = unit(mix(own.head, flown ? unit([own.want[0], own.want[1] * .6, own.want[2]]) : own.vel.map(x => x / speed), 1 - exp(-dt * (flown ? 9 : 3))))
    lead.shown = own.at
    if (L && own.rush > .25 && !own.lift) spray([own.at[0], land.floorAt(own.at[0], own.at[2]) + .2, own.at[2]], 1, own.slide > 0 ? heat(own.slide) : [.8, .7, .48], { speed: 2.5, size: .3, life: .6 })
    if (!L && own.rush > .25) { const tail = plus(own.at, own.head, -(lead.body ? lead.body.reach * .7 : .6)), c = own.slide > 0 ? heat(own.slide) : [.55, .95, 1]; for (let n = 0; n < (own.slide > 0 ? 3 : 2); n++) motes.push({ at: plus(tail, [random() - .5, random() - .5, random() - .5], .7), v: own.vel.map(x => -x * .12 + (random() - .5) * 2), life: .55, all: .55, size: .2 + random() * .2, colour: c, rise: .4 }) }
  } else if (!me) { lead = null; for (const c of creatures.values()) if (c.shown && c.body && !c.gone && (!lead || c.body.is.cells.length + (c.id === view.star ? 9 : 0) > lead.body.is.cells.length + (lead.id === view.star ? 9 : 0))) lead = c; if (lead) view.star = lead.id }
  if (!lead || !lead.shown || !lead.body) return
  const reach = lead.body.reach * (lead.big || 1); sight += ((L ? 75 : (me ? me.sight : 40) + reach * 3) * (stage.air.night > .5 ? .8 : 1) - sight) * min(1, dt)
  const s = world && world.show; for (const what of ['blood', 'murk']) stage.air[what] += ((air[what] ? what === 'murk' ? .92 : 1 : 0) - stage.air[what]) * min(1, dt * 1.5)
  stage.air.night += ((s && s.on && s.id === 'night' ? 1 : 0) - stage.air.night) * min(1, dt * .8)
  if (L) { const [dark, dusk] = land.hour(); stage.air.night = dark; stage.air.blood = dusk; stage.air.murk = land.flooded() }
  camera(lead.shown, me ? own.head : lead.head, reach, dt); steer(now, dt)

  const fogged = sight * 1.5, e = stage.eye, live = []
  for (const c of creatures.values()) if (c.shown && c.body) { const d = far(c.shown, e), z = (c.shown[0] - e[0]) * stage.ahead[0] + (c.shown[1] - e[1]) * stage.ahead[1] + (c.shown[2] - e[2]) * stage.ahead[2]; c.away = d; c.body.big = c.big * (c.gone ? max(.01, 1 - (now - c.gone) / 500) : min(1, (now - c.from) / 400 + .05)); if (z > -c.body.reach * c.big && d < fogged) live.push(c); else c.body.nodes[0].p = null }
  if (L) isle.shade(live.filter(c => (c.marks & 192) !== 192).sort((a, b) => a.away - b.away).map(c => [c.shown[0], 0, c.shown[2], c.body.reach * c.big * .8 + .3]))
  // While bodies are on show the water is empty but for them.
  if (self.open()) { live.length = 0; stage.ghost = 0; self.draw(stage, time, dt) }
  live.sort((a, b) => a.away - b.away)
  for (const c of live) {
    const b = c.body, size = b.reach * c.big / c.away; b.gaze = null
    if (size > .035) { let near = 12; for (const o of live) if (o !== c && o.body.is.cells.length) { const d = far(o.shown, c.shown) - o.body.reach; if (d < near) { near = d; b.gaze = o.shown } } }
    // Whatever stands between the eye and the creature led is drawn as its edge alone.
    if (c !== lead) { const D = sub(c.shown, e), L = sub(lead.shown, e), l = hypot(...L), along = (D[0] * L[0] + D[1] * L[1] + D[2] * L[2]) / l, off = hypot(...sub(D, L.map(x => x / l * along))), R = b.reach * c.big; const hides = along < l && along > -R && off < R + reach * .5 || c.away - R < view.back * .35; b.ghost = (b.ghost || 0) + ((hides ? 1 : 0) - (b.ghost || 0)) * min(1, dt * 7) }
    stage.ghost = b.ghost > .03 ? b.ghost : 0; b.side = !me || c === lead ? 0 : foodIds.has(c.id) ? -1 : fearIds.has(c.id) ? -2 : 0
    const first = stage.n, statue = (c.marks & 192) === 192, [at, head, right] = L && !statue ? land.carry(b, c, dt, time) : [c.shown, c.head, c.right]
    b.move(at, head, right, c.phase + (when - c.phaseAt) * .125 * (b.is.rate || 5) * (.35 + .65 * c.drive) / 6.283, c.drive, dt); if (L && c !== lead && b.ghost > .45) continue
    b.draw(stage, min(RUNGS[rung][2], c === lead || size > (L ? .17 : .11) ? 2 : size > (L ? .06 : .035) ? 1 : 0), time)
    if (L) { if (!statue) land.legs(stage, b, c, first, dt, min(RUNGS[rung][2], c === lead || size > .17 ? 2 : size > .06 ? 1 : 0), (c.marks & 192) === 64); land.dress(stage, b, c, time) }
    // Whose creature this is must never be a question: a warm light goes with it.
    if (c === lead && me) { const r = b.reach * c.big; stage.spark(...c.shown, -(r * 2 + 1.6), 1, .9, .6, .17); if (!L) signsOf(me.rung, c, r, time) }
    if (b.is.status > 0) people.aura(stage, c.shown, b.reach * c.big, b.is.status, time)
    if (c.marks & 1) { const r = b.reach * c.big + .7; stage.spark(...c.shown, -r * 1.5, .5, .95, 1, .16 + .05 * sin(time * 5)) }
    if (c.marks & 8 && random() < .2) spray(c.shown, 1, [.6, 1, .3], { speed: 1.5, rise: 1.5 })
    if (!b.is.cells.length) stage.spark(...b.nodes[1].p, -3.2, ...b.tint, .3 + .08 * sin(time * 4))
  }
  stage.ghost = 0; if (L) { if (!self.open()) isle.draw(stage, time, view.back); land.air(stage, dt, time); land.tale(stage, time); land.stones(stage); for (const c of crumbs.values()) land.fruit(stage, c.at, .36) } else { sand(time, sight); silt.draw(stage, time, sight, world ? world.wide : 80, view.back) }
  if (!L) for (const c of crumbs.values()) { const d = far(c.at, e); if (d > fogged) continue; const w = sin(time * 1.6 + c.n) * .16, beat = .85 + .15 * sin(time * 3 + c.n * 1.7), y = c.at[1] + w; if (c.worth > 1) { stage.spark(c.at[0], y, c.at[2], .58, 1, .5, .38, beat, .8); stage.spark(c.at[0], y, c.at[2], -1.5, 1, .4, .3, .22) } else { stage.spark(c.at[0], y, c.at[2], max(.3, d * .0085), 1, .88, .42, beat, .8); stage.spark(c.at[0], y, c.at[2], -1.15, .95, .85, .4, .2) } }
  // Smoke and sparks over the vents.
  if (!L) for (const [n, [x, z]] of (world && world.vents || []).entries()) { if (hypot(x - e[0], z - e[2]) > fogged) continue
    for (let k = 0; k < 14; k++) { const up = (time * .16 + k / 14 + n * .3) % 1, turn = k * 2.4 + time * .4, w = .5 + up * 3.2; stage.spark(x + cos(turn) * w, .6 + up * 15, z + sin(turn) * w, -(1.2 + up * 3.4), .09, .05, .08, (1 - up) * .75, 1); if (k % 2) stage.spark(x + sin(turn * 1.7) * w * .6, .6 + up * 11, z + cos(turn * 1.3) * w * .6, .22, 1, .5, .15, 1 - up) }
    stage.spark(x, 1, z, -6, 1, .32, .1, .5 + .1 * sin(time * 5)); for (let k = 0; k < 5; k++) { const t = k * 1.257; stage.add(x + cos(t) * 2.1, .5 + (k % 2) * .8, z + sin(t) * 2.1, 1.5 - (k % 3) * .2, .2, .15, .18, 6, k ? stage.n - 1 : -1) } }
  if (!L) for (const [x, y, z, r, t] of dust) { const w = (a, b) => b + ((a - b) % 48 + 48 + 24) % 48 - 24, X = w(x + time * .25, e[0]), Y = w(y + sin(time * .3 + t) * .8, e[1]), Z = w(z, e[2]); stage.spark(X, Y, Z, r, .7, .95, .9, .55)
    // Under nitro the dust is drawn out into lines along the way.
    if (me && own.rush > .3) for (let k = 1; k < 4; k++) { const back = k * .022 * own.rush; stage.spark(X + own.vel[0] * back, Y + own.vel[1] * back, Z + own.vel[2] * back, r * (1 - k * .18), .7, .95, .9, .5 * own.rush) } }
  for (let n = motes.length - 1; n >= 0; n--) {
    const m = motes[n]; m.life -= dt; if (m.life <= 0) { motes.splice(n, 1); continue }
    if (m.kind) { const by = creatures.get(m.by); if (by && by.shown) m.at = mix(m.at, plus(by.shown, by.head, by.body ? by.body.reach * .5 : 0), min(1, dt * 11)); stage.spark(...m.at, .34 * (m.life / .28 + .2), 1, .93, .6, 1); continue }
    m.at = plus(m.at, m.v, dt); m.at[1] += m.rise * dt; m.v = m.v.map(x => x * exp(-dt * 2.4)); stage.spark(...m.at, m.size, ...m.colour, min(1, m.life / m.all * 1.6))
  }
  for (let n = clouds.length - 1; n >= 0; n--) { const c = clouds[n]; c.life -= dt; if (c.life <= 0) { clouds.splice(n, 1); continue } stage.spark(...c.at, -c.size * (1.4 - c.life / c.all * .7), .03, .02, .07, min(1, c.life / c.all * 1.5) * .9, 1) }
  stage.end(time, sight)

  // Names, and what to mind.
  let n = 0; const threat = me && me.danger
  for (const c of live) { if (n >= 7) break; const is = c.body.is, foe = threat && threat[0] === c.id, kin = me && is.line === me.line && c !== lead
    if (c === lead || L && (!is.owned || is.name.startsWith(`${me.name} · `)) || !(is.owned || foe || is.name === 'Гигант' || c.marks & 128) || c.away > sight * .9 || c.gone) continue
    const [x, y, z] = stage.where(c.shown[0], c.shown[1] + c.body.reach * c.big * .85 + .4, c.shown[2]); if (z < 1 || y < 100) continue
    const m = mark(n++); m.hidden = false; m.className = foe ? 'foe' : kin ? 'kin' : ''; m.firstChild.data = foe && !is.owned ? `Хищник ${is.name}` : is.name; m.lastChild.textContent = L ? (is.line >= 4e9 && is.line < 4e9 + 9 ? 'спутник' : '') : foe && threat[1] ? 'охотится на тебя' : kin ? 'твой детёныш' : is.cells.length ? `${is.cells.length} ${plural(is.cells.length, 'клетка', 'клетки', 'клеток')}` : 'нить'; m.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px) translate(-50%,-100%)` }
  if (lock && !lock.sign && (lock.at || lock.shown)) { const [x, y] = stage.where(...(lock.shown || lock.at)), m = mark(n++); m.hidden = false; m.className = 'lock'; m.firstChild.data = ''; m.lastChild.textContent = ''; put(m, x, y) }
  for (; n < names.length; n++) names[n].hidden = true
  const foe = threat && creatures.get(threat[0]); if (foe && foe.shown) { point($('danger'), foe.shown, false); $('danger').classList.toggle('near', threat[1]) } else $('danger').hidden = true
  const goal = L && land.aim(own); land.heads(stage, live, lead, creatures)
  if (L) { if (goal && point($('goal'), goal.at, true)) $('goal').lastElementChild.textContent = `${goal.name} · ${round(goal.far)} м`; else $('goal').hidden = true }
  else if (s && s.id === 'feast' && me) { const at = s.at, d = far(at, own.at || at); if (d > 16 && point($('goal'), at, true)) $('goal').lastElementChild.textContent = `Пир · ${round(d)} м`; else $('goal').hidden = true } else $('goal').hidden = true
  signs[0].on = !$('goal').hidden; if (signs[0].on) { [signs[0].x, signs[0].y] = $('goal').at; signs[0].at = L ? goal.at : s.at }
  // While they are small, the way to the nearest crumb is shown whenever none is before their eyes.
  let food = null; if (me && !L && me.cells < 4 && own.at && $('pick').hidden) { let best = 60, seen = 0; for (const c of crumbs.values()) { const d = far(c.at, own.at); if (d < best) { best = d; food = c } if (d < 26) { const [x, y, z] = stage.where(...c.at); if (z > 0 && x > 30 && x < innerWidth - 30 && y > 120 && y < innerHeight - 190) seen++ } } if (seen > 1) food = null }
  if (food && point($('food'), food.at, true)) { signs[1].on = true; [signs[1].x, signs[1].y] = $('food').at; signs[1].at = food.at } else { $('food').hidden = true; signs[1].on = false }
  hints(now)
}
window.sea = { read, crumbs, stage, creatures, own, view, get me() { return me }, get rung() { return rung } }
dive(); requestAnimationFrame(frame)
