// The editor: one's own body, large and turning under a finger, and what may be done with each part of it. The page
// only asks for one change at a time; the server keeps the draft, and answers with the body as it would be built and
// with what that body can do.
import { Body } from './body.js'
import { el, icon } from './cards.js'
import { buy, swatch } from './skins.js'

const $ = id => document.getElementById(id), { min, max, sin, cos, hypot, round, abs } = Math
// The five bars: the server's measure, and how much of it fills half the bar. What one sees begins at 20.
const BARS = [['speed', 'Скорость', 9], ['bite', 'Укус', 4], ['life', 'Броня', 18], ['sight', 'Зрение', 18, 20], ['belly', 'Аппетит', 2]]
let say, note, sound, organs, does, pay = {}, now = null, me = null, body = null, held = -1, closed = '', words = '', busy = 0, sent = '', yaw = .8, tilt = .3, touched = false, big = 0

export const begin = how => { ({ say, note, sound, organs, does, pay } = how) }
export const open = () => !!now
export function ask(what) { if (performance.now() < busy) return; busy = performance.now() + 2500; sent = what.edit; say(what) }
/** Closes it, and nothing is changed. */
export function leave() { if (now) { say({ edit: 'cancel' }); shut() } }
function shut() { now = body = null; $('editor').hidden = true; $('editor').replaceChildren(); document.body.classList.remove('s-showing') }

/** The draft as the server has it now, or why there is none. */
export function told(data, mine) {
  const was = sent; busy = 0; sent = ''; me = mine
  if (!data.body) {
    if (was === 'done' && !data.no && now && (now.anew || !now.same)) { note(now.anew ? 'Новая жизнь: тело вырастет по твоему плану' : 'Тело меняется: три секунды ты уязвим'); sound(now.anew ? 'birth' : 'grow') } else if (data.no) note(data.no)
    return now ? shut() : undefined
  }
  // An answer to what was asked before it was closed.
  if (!now && was !== 'open' && was !== 'new') return
  const what = { line: 0, skin: data.skin ? 10 + data.skin : 0, gen: 0, owned: true, name: '', hue: data.body.hue, other: data.body.other, rate: data.body.rate, cells: data.body.cells }
  if (!now) { body = Object.assign(new Body(what), { stiff: true }); held = -1; closed = ''; yaw = .8; tilt = .3; touched = false; big = 0; $('sheet').hidden = true; build() } else { body.shape(what); if (!data.no) sound('grow') }
  now = data; words = data.no || ''; if (!data.no) { if (was === 'add') held = data.parts.length - 1; if (was === 'sell' || was === 'back') held = -1; if (was === 'throw') words = data.skin ? `Выпал ${data.skins[data.skin - 1][0]}!` : ''; if (was === 'buy') { words = 'Открыто навсегда'; closed = '' } }
  if (held >= data.parts.length) held = -1
  const ends = body.nodes.flatMap(c => [c.rest[2] - c.r, c.rest[2] + c.r]); body.mid = (min(...ends) + max(...ends)) / 2; body.span = max(...body.nodes.map(c => hypot(c.rest[0], c.rest[1], c.rest[2] - body.mid) + c.r)) + .4
  if (trial >= 0 && !data.no) wear(trial)
  fill()
}

// ---------------------------------------------------------------- the page of it
const at = {}
// What is under the finger while it goes: a new organ out of the tray, or a part of the body; and where it would grow.
let drag = null, skins = false, trial = -1
const price = n => now.sells[n] || 0
function build() {
  const box = $('editor'), row = (name, ...all) => { const d = el('div', name); d.append(...all); return d }
  document.body.classList.add('s-showing'); box.hidden = false; drag = null; skins = false; trial = -1
  at.title = el('b'); at.count = el('span', 'e-count'); at.dna = el('span', 'e-count e-dna'); at.bars = el('div', 'e-bars'); at.view = el('div', 'e-view'); at.name = el('p', 'e-name'); at.places = el('div', 'e-row'); at.does = el('div', 'e-row'); at.tray = el('div', 'e-tray'); at.ghost = el('div', 'e-ghost'); at.ghost.hidden = true
  at.back = el('button', 'e-back', '↶'); at.back.setAttribute('aria-label', 'Шаг назад'); at.back.onclick = () => ask({ edit: 'back' })
  at.tabs = [['Части', false], ['Окрас', true]].map(([name, on]) => { const b = el('button', 'e-tab', name); b.onclick = () => { skins = on; held = -1; closed = ''; words = ''; if (!on) wear(-1); fill() }; b.on = on; return b })
  const no = el('button', 's-stay', 'Отмена'); no.onclick = leave
  at.done = el('button', 's-main'); at.done.onclick = () => ask({ edit: 'done' })
  box.replaceChildren(row('e-top', row('e-head', at.title, at.dna, at.count), at.bars), at.view, row('e-foot', at.name, at.places, at.does, row('e-tabs', ...at.tabs, at.back), at.tray, row('e-end', no, at.done)), at.ghost)
  // A finger on a part takes the part along; on the water it turns the body; one that went nowhere picks what is under it.
  let from = null
  at.view.onpointerdown = e => { if (from || drag) return; const n = under(e.clientX, e.clientY); from = { id: e.pointerId, x: e.clientX, y: e.clientY, far: 0, n: skins ? -1 : n }; try { at.view.setPointerCapture(e.pointerId) } catch { /* it has left */ } }
  at.view.onpointermove = e => {
    if (!from || e.pointerId !== from.id) return
    const dx = e.clientX - from.x, dy = e.clientY - from.y; from.far += hypot(dx, dy); from.x = e.clientX; from.y = e.clientY; if (from.far < 9) return
    if (from.n > 0) { if (!drag) { held = from.n; closed = ''; words = ''; take({ n: from.n, kind: now.parts[from.n].kind }); fill() } return carry(e.clientX, e.clientY) }
    touched = true; yaw += dx * .011; tilt = max(-1.4, min(1.4, tilt + dy * .009))
  }
  at.view.onpointerup = e => { if (!from || from.id !== e.pointerId) return; const was = from; from = null; if (drag) return drop(e.clientX, e.clientY); if (was.far < 9 && !skins) { words = ''; closed = ''; held = was.n; if (held >= 0) sound('deal'); fill() } }
  at.view.onpointercancel = e => { if (from && from.id === e.pointerId) { from = null; lose() } }
}
function take(what) { drag = what; at.ghost.replaceChildren(icon(what.kind), el('b')); at.ghost.hidden = false; $('editor').classList.add('e-dragging'); sound('tick') }
function lose() { drag = null; at.ghost.hidden = true; $('editor').classList.remove('e-dragging') }
/** Follows the finger, and says what would come of letting go here. */
function carry(x, y) {
  drag.spot = spot(x, y); const over = !!drag.spot, n = drag.n
  at.ghost.style.transform = `translate(${x}px,${y}px)`; at.ghost.classList.toggle('on', over); at.ghost.classList.toggle('off', !over && n > 0)
  at.ghost.lastElementChild.textContent = over ? 'Сюда' : n > 0 ? price(n) ? `Продать +${price(n)} ДНК` : 'Убрать' : 'Неси на тело'
}
function drop(x, y) {
  carry(x, y); const { n, kind, spot: to } = drag; lose()
  if (to) return ask(n > 0 ? { edit: 'move', n, at: to.at } : { edit: 'add', kind, at: to.at })
  if (n > 0) ask({ edit: 'sell', n })
}
/** An organ out of the tray: along the tray the finger scrolls it, across it takes the organ. */
function lift(b, kind) {
  let from = null
  b.onpointerdown = e => { if (!drag) from = { id: e.pointerId, x: e.clientX, y: e.clientY } }
  b.onpointermove = e => {
    if (!from || from.id !== e.pointerId) return
    if (!drag) { if (hypot(e.clientX - from.x, e.clientY - from.y) < 9) return; try { b.setPointerCapture(e.pointerId) } catch { /* it has left */ } take({ n: -1, kind }) }
    carry(e.clientX, e.clientY)
  }
  b.onpointerup = e => { const was = from; from = null; if (was && drag) { b.moved = true; setTimeout(() => { b.moved = false }, 60); drop(e.clientX, e.clientY) } }
  b.onpointercancel = () => { if (from && drag) lose(); from = null }
}
/** A skin tried on, or what is worn in truth with -1: only this page sees it. */
function wear(n) { trial = n; const on = n >= 0 ? n : now ? now.skin : 0; if (body) body.is.skin = on ? 10 + on : 0 }
const wait = s => s > 60 ? `через ${Math.ceil(s / 60)} мин` : `через ${s} с`
function fill() {
  at.dna.textContent = now.sold ? `${now.gems} +${now.sold} ДНК` : `${now.gems} ДНК`; at.title.textContent = now.anew ? `Новая жизнь: ${now.anew}` : 'Редактор'; at.count.textContent = `клеток ${now.cells} из ${now.most}`; at.count.classList.toggle('full', now.cells >= now.most)
  for (const b of at.tabs) b.setAttribute('aria-pressed', b.on === skins); at.back.disabled = !now.back
  const can = now.body.can, part = ([key, , half, from = 0], of) => { const x = max(0, of[key] - from); return x / (x + half) }
  at.bars.replaceChildren(...BARS.map(bar => {
    const [key, name] = bar, one = el('div', 'e-bar'), way = el('i'), fill = el('u'), was = el('s'), by = can[key] - now.was[key]
    fill.style.transform = `scaleX(${part(bar, can)})`; was.style.left = `${part(bar, now.was) * 100}%`; way.append(fill, was)
    one.append(el('span', '', name), way, el('em', by > .05 ? 'up' : by < -.05 ? 'down' : '', String(round(can[key] * 10) / 10).replace('.', ','))); return one
  }))
  const button = (name, go, off, look = '') => { const b = el('button', `e-do ${look}`, name); b.disabled = !!off; b.onclick = go; return b }
  if (skins) colours(button); else parts(button)
  const cost = [now.toll ? `−${now.toll} ДНК` : '', now.sold ? `+${now.sold} ДНК` : '', now.toll ? '¼ еды' : ''].filter(Boolean).join(' · ')
  at.done.replaceChildren(el('b', '', now.anew ? 'Начать жизнь' : now.same ? 'Закрыть' : 'Готово'), el('small', '', now.anew ? 'даром' : now.same ? 'тело прежнее' : cost || 'даром'))
}
function parts(button) {
  const p = now.parts[held]
  if (closed) {
    const it = now.tray.find(t => t.kind === closed), lack = it.gems - now.gems, [name] = organs[closed]
    at.name.textContent = words || `${name}: ${does(closed, 'sides')}. ${lack > 0 ? `Не хватает ${lack} ДНК: продай ненужную часть` : `У тебя ${now.gems} ДНК`}`
    at.places.replaceChildren(button(`Открыть навсегда · ${it.gems} ДНК`, () => ask({ edit: 'buy', kind: closed }), lack > 0, 'e-gold')); at.does.replaceChildren(button('Не сейчас', () => { closed = ''; words = ''; fill() }))
  } else if (p) {
    const trunk = held === 0, does1 = (id, name, off) => button(name, () => ask({ edit: id, n: held }), off)
    at.name.textContent = words || (trunk ? 'Туловище: на нём растёт всё остальное' : `${organs[p.kind][0]}: ${does(p.kind, p.place)}`)
    at.places.replaceChildren(does1('shorter', 'Короче', p.long < 2), does1('longer', 'Длиннее'), ...trunk ? [] : [does1('fewer', '−1', p.times < 2), does1('more', '+1', p.times > 7)])
    at.does.replaceChildren(...trunk ? [] : [button('Кольцом', () => ask({ edit: 'move', n: held, to: p.place === 'around' ? 'sides' : 'around' })), button(price(held) ? `Продать · +${price(held)} ДНК` : 'Убрать', () => { const n = held; held = -1; ask({ edit: 'sell', n }) }, false, 'e-sell')])
    if (!trunk) at.does.firstChild.setAttribute('aria-pressed', p.place === 'around')
  } else {
    const later = !now.anew && me && me.cells < now.cells ? ` Сейчас клеток ${me.cells}, остальные дорастут` : now.anew ? ' Начнёшь с нити и вырастешь в это тело' : ''
    at.name.textContent = words || `Тащи орган на тело. Часть тела тоже можно тащить, а стащишь прочь: продашь.${later}`; at.places.replaceChildren(); at.does.replaceChildren()
  }
  tray(now.tray.map(t => {
    const b = el('button', `e-organ${t.gems ? ' shut' : ''}${closed === t.kind ? ' on' : ''}`); b.append(icon(t.kind), el('b', '', organs[t.kind][0]), el('small', '', t.gems ? `${t.gems} ДНК` : t.cells > 1 ? `${t.cells} клетки` : '1 клетка'))
    b.onclick = () => { if (b.moved) return; words = ''; if (t.gems) { closed = t.kind; held = -1; return fill() } closed = ''; ask({ edit: 'add', kind: t.kind }) }; if (!t.gems) lift(b, t.kind); return b
  }))
}
function colours(button) {
  const on = trial >= 0 ? trial : now.skin, it = now.skins[on - 1], mine = !on || it[2]
  at.name.textContent = words || (!on ? 'Свой цвет, без узора' : mine ? `${it[0]}: твой навсегда` : on === now.skin && trial < 0 ? `${it[0]}: выпал случайно, до новой смены` : `${it[0]}: ${it[1]}★, и он твой навсегда, в каждой новой жизни`)
  at.places.replaceChildren(!mine ? button(pay.admin ? 'Взять даром' : `Купить · ${it[1]}★`, () => buy(on, { ...pay, note, did: () => { sound('birth'); trial = -1; words = `${it[0]} твой навсегда`; ask({ edit: 'dress', n: on }) } }), false, 'e-gold') : on !== now.skin ? button('Надеть', () => { trial = -1; ask({ edit: 'dress', n: on }) }) : '')
  at.does.replaceChildren(); at.places.append(button(now.throw ? now.gems >= now.throws ? `Случайный · ${now.throws} ДНК` : `Случайный ${wait(now.throw)}` : 'Случайный · даром', () => { trial = -1; words = ''; ask({ edit: 'throw' }) }, now.throw && now.gems < now.throws, 'e-dice'))
  tray([null, ...now.skins].map((s, n) => {
    const b = el('button', `e-organ e-skin${on === n ? ' on' : ''}`); b.append(swatch(n), el('b', '', s ? s[0] : 'Свой'), el('small', '', !s || s[2] ? now.skin === n ? 'на тебе' : 'твой' : `${s[1]}★`))
    b.onclick = () => { words = ''; wear(n); sound('tick'); fill() }; return b
  }))
}
function tray(all) { const left = at.tray.scrollLeft, down = at.tray.scrollTop; at.tray.replaceChildren(...all); at.tray.scrollLeft = left; at.tray.scrollTop = down }

let seen = null
/** The part under the finger, or -1: the nearest to the eye; a small one is given a finger's breadth. */
function under(x, y) {
  if (!seen || !body) return -1
  let best = null
  body.nodes.forEach((n, i) => { if (!n.p) return; const [a, b, far] = seen.where(...n.p), r = n.R / far / seen.half * innerHeight / 2, off = hypot(a - x, b - y) - r * 1.2, of = now.of[i]; if (off < 14) { const worth = max(0, off) + far * 4 + (of ? 0 : 3); if (!best || worth < best[0]) best = [worth, of] } })
  return best ? best[1] : -1
}
/** The spot of the trunk under the finger, in the body's own measure and in the water; none when it is far from it. */
function spot(x, y) {
  const room = at.view.getBoundingClientRect(); if (!seen || !body || x < room.left || x > room.right || y < room.top || y > room.bottom) return null
  const d = seen.through(x, y), e = seen.eye; let best = null
  body.nodes.forEach((n, i) => {
    if (!n.p || now.of[i]) return
    const v = [0, 1, 2].map(k => n.p[k] - e[k]), b = v[0] * d[0] + v[1] * d[1] + v[2] * d[2], off = Math.sqrt(max(0, v[0] ** 2 + v[1] ** 2 + v[2] ** 2 - b * b)), t = off < n.R ? b - Math.sqrt(n.R * n.R - off * off) : b, worth = max(0, off - n.R) * 100 + t
    if (!best || worth < best[0]) best = [worth, off - n.R, [0, 1, 2].map(k => e[k] + d[k] * t), n]
  })
  if (!best || best[1] > body.nodes[0].R * 1.6) return null
  const [, , w, n] = best, out = [0, 1, 2].map(k => w[k] - n.p[k]), l = hypot(...out) || 1, on = [0, 1, 2].map(k => n.p[k] + out[k] / l * n.R), from = on.map((c, k) => c - body.at[k])
  return { on, at: [body.right, body.up, body.head].map(a => round((from[0] * a[0] + from[1] * a[1] + from[2] * a[2]) / body.big * 100) / 100) }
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
  // Where it would grow, and its other half.
  if (drag && drag.spot) { const { on, at: [x] } = drag.spot, over = head.map((h, n) => right[n]); stage.spark(...on, .5, .4, 1, .6, .9 + .1 * sin(time * 9)); stage.spark(...on, -1.6, .4, 1, .6, .5); if (abs(x) > .3 * body.nodes[0].r) stage.spark(...on.map((c, n) => c - over[n] * 2 * x * big), .5, .4, 1, .6, .7) }
  if (held >= 0) for (const n of body.nodes) if (n.side && n.p) stage.spark(...n.p, -n.R * 2.1, 1, .82, .3, .3 + .1 * sin(time * 5))
}
