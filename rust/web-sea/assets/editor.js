// The editor: one's own body, large and turning under a finger, and what may be done with each part of it. The page
// only asks for one change at a time; the server keeps the draft, and answers with the body as it would be built and
// with what that body can do.
import { Body } from './body.js'
import { el, icon } from './cards.js'

const $ = id => document.getElementById(id), { min, max, sin, cos, hypot, round, abs } = Math
const PLACES = [['front', 'Спереди'], ['back', 'Сзади'], ['sides', 'С боков'], ['around', 'Вокруг']]
const DOES = [['longer', 'Длиннее'], ['shorter', 'Короче'], ['more', 'Ещё один'], ['fewer', 'Меньше'], ['drop', 'Убрать']]
// The five bars: the server's measure, and how much of it fills half the bar. What one sees begins at 20.
const BARS = [['speed', 'Скорость', 9], ['bite', 'Укус', 4], ['life', 'Броня', 18], ['sight', 'Зрение', 18, 20], ['belly', 'Аппетит', 2]]
let say, note, sound, organs, does, now = null, me = null, body = null, held = -1, closed = '', words = '', busy = 0, sent = '', yaw = .8, tilt = .3, touched = false, big = 0

export const begin = how => { ({ say, note, sound, organs, does } = how) }
export const open = () => !!now
export function ask(what) { if (performance.now() < busy) return; busy = performance.now() + 2500; sent = what.edit; say(what) }
/** Closes it, and nothing is changed. */
export function leave() { if (now) { say({ edit: 'cancel' }); shut() } }
function shut() { now = body = null; $('editor').hidden = true; $('editor').replaceChildren(); document.body.classList.remove('s-showing') }

/** The draft as the server has it now, or why there is none. */
export function told(data, mine) {
  const was = sent; busy = 0; sent = ''; me = mine
  if (!data.body) {
    if (was === 'done' && !data.no && now && (now.anew || now.toll)) { note(now.anew ? 'Новая жизнь: тело вырастет по твоему плану' : 'Тело меняется: три секунды ты уязвим'); sound(now.anew ? 'birth' : 'grow') } else if (data.no) note(data.no)
    return now ? shut() : undefined
  }
  // An answer to what was asked before it was closed.
  if (!now && was !== 'open' && was !== 'new') return
  const what = { line: 0, skin: 0, gen: 0, owned: true, name: '', hue: data.body.hue, other: data.body.other, rate: data.body.rate, cells: data.body.cells }
  if (!now) { body = Object.assign(new Body(what), { stiff: true }); held = -1; closed = ''; yaw = .8; tilt = .3; touched = false; big = 0; $('sheet').hidden = true; build() } else { body.shape(what); if (!data.no) sound('grow') }
  now = data; words = data.no || ''; if (!data.no) { if (was === 'add') held = data.parts.length - 1; if (was === 'drop') held = -1; if (was === 'buy') { words = 'Открыто навсегда'; closed = '' } }
  if (held >= data.parts.length) held = -1
  const ends = body.nodes.flatMap(c => [c.rest[2] - c.r, c.rest[2] + c.r]); body.mid = (min(...ends) + max(...ends)) / 2; body.span = max(...body.nodes.map(c => hypot(c.rest[0], c.rest[1], c.rest[2] - body.mid) + c.r)) + .4
  fill()
}

// ---------------------------------------------------------------- the page of it
const at = {}
function build() {
  const box = $('editor'), row = (name, ...all) => { const d = el('div', name); d.append(...all); return d }
  document.body.classList.add('s-showing'); box.hidden = false
  at.title = el('b'); at.count = el('span', 'e-count'); at.dna = el('span', 'e-count e-dna'); at.bars = el('div', 'e-bars'); at.view = el('div', 'e-view'); at.name = el('p', 'e-name'); at.places = el('div', 'e-row'); at.does = el('div', 'e-row'); at.tray = el('div', 'e-tray')
  const no = el('button', 's-stay', 'Отмена'); no.onclick = leave
  at.done = el('button', 's-main'); at.done.onclick = () => ask({ edit: 'done' })
  at.tray.dataset.at = 0
  box.replaceChildren(row('e-top', row('e-head', at.title, at.dna, at.count), at.bars), at.view, row('e-foot', at.name, at.places, at.does, at.tray, row('e-end', no, at.done)))
  // One finger turns it; a touch that did not go anywhere picks the part under it.
  let from = null
  at.view.onpointerdown = e => { if (from) return; from = { id: e.pointerId, x: e.clientX, y: e.clientY, far: 0 }; try { at.view.setPointerCapture(e.pointerId) } catch { /* it has left */ } }
  at.view.onpointermove = e => { if (!from || e.pointerId !== from.id) return; const dx = e.clientX - from.x, dy = e.clientY - from.y; from.far += hypot(dx, dy); from.x = e.clientX; from.y = e.clientY; if (from.far < 8) return; touched = true; yaw += dx * .011; tilt = max(-1.4, min(1.4, tilt + dy * .009)) }
  at.view.onpointerup = e => { if (from && from.id === e.pointerId && from.far < 8) pick(e.clientX, e.clientY); if (from && from.id === e.pointerId) from = null }
  at.view.onpointercancel = e => { if (from && from.id === e.pointerId) from = null }
}
function fill() {
  at.dna.textContent = `${now.gems} ДНК`; at.title.textContent = now.anew ? `Новая жизнь: ${now.anew}` : 'Редактор'; at.count.textContent = `${now.cells} из ${now.most}`; at.count.classList.toggle('full', now.cells >= now.most)
  const can = now.body.can, part = ([key, , half, from = 0], of) => { const x = max(0, of[key] - from); return x / (x + half) }
  at.bars.replaceChildren(...BARS.map(bar => {
    const [key, name] = bar, one = el('div', 'e-bar'), way = el('i'), fill = el('u'), was = el('s'), by = can[key] - now.was[key]
    fill.style.transform = `scaleX(${part(bar, can)})`; was.style.left = `${part(bar, now.was) * 100}%`; way.append(fill, was)
    one.append(el('span', '', name), way, el('em', by > .05 ? 'up' : by < -.05 ? 'down' : '', String(round(can[key] * 10) / 10).replace('.', ','))); return one
  }))
  const p = now.parts[held], button = (name, go, off) => { const b = el('button', 'e-do', name); b.disabled = !!off; b.onclick = go; return b }
  if (closed) {
    const it = now.tray.find(t => t.kind === closed), lack = it.gems - now.gems, [name] = organs[closed]
    at.name.textContent = words || `${name}: ${does(closed, 'sides')}. ${lack > 0 ? `Есть ${now.gems} из ${it.gems} ДНК, её дают ступени, дела и добыча` : `У тебя ${now.gems} ДНК`}`
    at.places.replaceChildren(button(lack > 0 ? `Не хватает ${lack} ДНК` : `Открыть навсегда за ${it.gems} ДНК`, () => ask({ edit: 'buy', kind: closed }), lack > 0)); at.does.replaceChildren(button('Не сейчас', () => { closed = ''; words = ''; fill() }))
  } else if (p) {
    const trunk = held === 0
    at.name.textContent = words || (trunk ? 'Туловище: на нём растёт всё остальное' : `${organs[p.kind][0]}: ${does(p.kind, p.place)}`)
    at.places.replaceChildren(...PLACES.map(([id, name]) => { const b = button(name, () => ask({ edit: 'move', n: held, to: id }), trunk); b.setAttribute('aria-pressed', !trunk && p.place === id); return b }))
    at.does.replaceChildren(...DOES.map(([id, name]) => button(name, () => ask({ edit: id, n: held }), id === 'shorter' && p.long < 2 || trunk && id !== 'longer' && id !== 'shorter' || id === 'fewer' && p.times < 2 || id === 'more' && p.times > 7)))
  } else {
    const later = !now.anew && me && me.cells < now.cells ? ` Сейчас клеток ${me.cells}, остальные дорастут` : now.anew ? ' Начнёшь с нити и вырастешь в это тело' : ''
    at.name.textContent = words || `Нажми на часть тела или добавь орган.${later}`; at.places.replaceChildren(); at.does.replaceChildren()
  }
  const left = at.tray.scrollLeft, down = at.tray.scrollTop
  at.tray.replaceChildren(...now.tray.map(t => {
    const b = el('button', `e-organ${t.gems ? ' shut' : ''}${closed === t.kind ? ' on' : ''}`); b.append(icon(t.kind), el('b', '', organs[t.kind][0]), el('small', '', t.gems ? `${t.gems} ДНК` : t.cells > 1 ? `${t.cells} клетки` : '1 клетка'))
    b.onclick = () => { words = ''; if (t.gems) { closed = t.kind; held = -1; return fill() } closed = ''; ask({ edit: 'add', kind: t.kind }) }; return b
  })); at.tray.scrollLeft = left; at.tray.scrollTop = down
  at.done.replaceChildren(el('b', '', now.anew ? 'Начать жизнь' : 'Готово'), el('small', '', now.anew ? 'даром' : now.toll ? `${now.toll} ДНК и ¼ еды · 3 секунды` : 'ничего не изменено'))
}
let seen = null
function pick(x, y) {
  if (!seen || !body) return
  // The nearest to the eye of those under the finger; a small one is given a finger's breadth.
  let best = null
  body.nodes.forEach((n, i) => { if (!n.p) return; const [a, b, far] = seen.where(...n.p), r = n.R / far / seen.half * innerHeight / 2, off = hypot(a - x, b - y) - r * 1.25; if (off < 18) { const worth = max(0, off) + far * 4; if (!best || worth < best[0]) best = [worth, now.of[i]] } })
  words = ''; closed = ''; held = best ? best[1] : -1; if (best) sound('deal'); fill()
}

/** Tells the stage of the body, in the room the page leaves for it. */
export function draw(stage, time, dt) {
  seen = stage; if (!body || !now) return
  const D = 13, { right: R, up: U, ahead: A } = stage, place = at.view.getBoundingClientRect(), wide = stage.wide * D, tall = stage.half * D, room = place.height / innerHeight, across = place.width / innerWidth
  if (!touched) yaw += dt * .35
  const to = min(wide * across * .92, tall * room * .95) / body.span; big = big ? big + (to - big) * min(1, dt * 8) : to; body.big = big; body.gaze = null
  // Turned about its own height by `yaw`, and that height towards the eye by `tilt`.
  const vec = (r, u, a) => [0, 1, 2].map(n => R[n] * r + U[n] * u + A[n] * a), up = vec(0, cos(tilt), -sin(tilt)), head = vec(sin(yaw), -sin(tilt) * cos(yaw), -cos(tilt) * cos(yaw))
  const right = [up[1] * head[2] - up[2] * head[1], up[2] * head[0] - up[0] * head[2], up[0] * head[1] - up[1] * head[0]], y = (1 - (place.top + place.height / 2) / innerHeight * 2) * tall, x = ((place.left + place.width / 2) / innerWidth * 2 - 1) * wide
  const mid = stage.eye.map((e, n) => e + A[n] * D + U[n] * y + R[n] * x - head[n] * body.mid * big)
  body.move(mid, head, right, time * body.is.rate / 6.283 % 1, .6, dt); body.nodes.forEach((n, i) => { n.side = held >= 0 && now.of[i] === held ? -3 : 0 }); body.draw(stage, 2, time)
  if (held >= 0) for (const n of body.nodes) if (n.side && n.p) stage.spark(...n.p, -n.R * 2.1, 1, .82, .3, .3 + .1 * sin(time * 5))
}
