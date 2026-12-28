// One's own body in one's own hands: the ladder of rungs, a growth taken back, old bodies, and three new ones of the
// same cells that turn slowly in the water until one is taken or none.
import { Body } from './body.js'
import { el, write, written } from './cards.js'
import * as editor from './editor.js'

const $ = id => document.getElementById(id), { min, max, sin, cos } = Math
const plus = (a, b, k) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
const clock = s => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
let shore = false, say, offer, note, sound, spray, price, ladder = [], ways = [], lab = null, me = null, at = 0, shown = [], kind = '', page = 0, soon = 0
export const begin = how => { ({ say, offer, note, sound, spray, price } = how); ladder = how.ladder || []; shore = !!how.shore; ways = how.ways || []; editor.begin(how) }

// ---------------------------------------------------------------- what a body is good at, against one's own
const SAYS = [['speed', 'быстрее', 'медленнее'], ['bite', 'кусает сильнее', 'кусает слабее'], ['life', 'крепче', 'слабее телом'], ['sight', 'видит дальше', 'видит хуже'], ['reach', 'крупнее', 'мельче'], ['thorn', 'колючее', 'без шипов'], ['belly', 'ест сытнее', 'ест не так сытно'], ['light', 'светит ярче', 'светит слабее']]
function unlike(can, now) {
  const all = SAYS.map(([key, more, less]) => { const a = can[key], b = now[key], k = (a + .4) / (b + .4); return [Math.abs(Math.log(k)), k > 1 ? more : less, k > 1] }).filter(([much]) => much > .1).sort((a, b) => b[0] - a[0])
  return all.length ? all.slice(0, 3) : [[0, 'почти как сейчас', true]]
}

// ---------------------------------------------------------------- the bodies on show
export const open = () => !!kind || editor.open()
/** Shows up to three bodies in the water, `of` the mutants or the old ones. */
function show(of) {
  const all = lab ? of === 'mutants' ? lab.mutants : [...lab.past].map((b, n) => ({ ...b, n })).reverse() : []; if (!all.length) return shut()
  kind = of; page = page * 3 < all.length ? page : 0; const three = all.slice(page * 3, page * 3 + 3)
  // Stiff: they hang before the eye wherever it goes, and must not trail behind it.
  shown = three.map(b => Object.assign(new Body({ line: 0, skin: 0, gen: 0, owned: true, name: '', hue: b.hue, other: b.other, rate: b.rate, cells: b.cells }), { stiff: true }))
  const box = $('lab'), row = el('div', 's-three'); box.hidden = false; $('sheet').hidden = true; document.body.classList.add('s-showing')
  row.append(...three.map((b, n) => { const one = el('div', 's-body'), list = el('ul'), take = el('button', 's-main', 'Взять'); list.append(...unlike(b.can, lab.now.can).map(([, words, good]) => el('li', good ? 'up' : 'down', words))); take.onclick = () => { say(of === 'mutants' ? { take: page * 3 + n } : { bring: b.n }); sound('grow'); shut() }; one.append(list, take); return one }))
  const stay = el('button', 's-stay', 'Оставить своё'); stay.onclick = shut
  const more = all.length > 3 ? el('button', 's-stay', 'Ещё') : ''; if (more) more.onclick = () => { page = (page + 1) * 3 < all.length ? page + 1 : 0; show(of) }
  const foot = el('div', 's-under'); foot.append(more, stay); box.replaceChildren(el('b', '', of === 'mutants' ? `${['', 'Новое тело', 'Два тела', 'Три тела'][three.length] || 'Новые тела'} из твоих клеток` : 'Прежние тела'), row, foot)
}
export function shut() { editor.leave(); kind = ''; shown = []; soon = 0; $('lab').hidden = true; document.body.classList.remove('s-showing') }
/** Tells the stage of the bodies on show: side by side before the eye, each turning. */
export function draw(stage, time, dt) {
  if (editor.open()) return editor.draw(stage, time, dt)
  const D = 13, wide = stage.wide * D * 2 / 3, tall = stage.half * D, side = innerWidth > innerHeight
  shown.forEach((b, n) => {
    // A body is held by its middle, not by its head: a long one would hang out of its place.
    if (!b.span) { const z = b.nodes.flatMap(c => [c.rest[2] - c.r, c.rest[2] + c.r]), low = min(...z), high = max(...z), across = max(...b.nodes.map(c => Math.hypot(c.rest[0], c.rest[1]) + c.r)); b.mid = (low + high) / 2; b.span = max(across, (high - low) / 2) + .3 }
    b.big = min(wide * .46, tall * (side ? .5 : .34)) / b.span; const t = time * .7 + n * 2.1, x = (n - (shown.length - 1) / 2) * wide, by = -b.mid * b.big; b.gaze = null
    b.move(plus(plus(plus(plus(stage.eye, stage.ahead, D), stage.right, x), stage.up, tall * (side ? .24 : .2)), [sin(t), 0, cos(t)], by), [sin(t), 0, cos(t)], [cos(t), 0, -sin(t)], time * b.is.rate / 6.283 % 1, .7, dt); b.draw(stage, 2, time) })
}

// ---------------------------------------------------------------- the sheet
export function told(data) { lab = data; at = performance.now(); if (soon && performance.now() < soon && lab && lab.mutants.length) { soon = 0; return show('mutants') } if (kind && !(kind === 'mutants' ? lab.mutants : lab.past).length) shut(); if (!$('sheet').hidden && $('sheet').dataset.of === 'self') sheet() }
/** The three bodies are on their way: they are shown as soon as they come. */
export const await3 = () => { soon = performance.now() + 9000; setTimeout(() => say({ lab: 1 }), 500); setTimeout(() => { if (soon) say({ lab: 1 }) }, 1800) }
const left = s => max(0, Math.ceil(s - (performance.now() - at) / 1000))
export function sheet(now) {
  if (now) me = now; if (!me) return
  const box = $('sheet'), had = box.dataset.of === 'self' && !box.hidden && box.querySelector('.s-ladder'), top = had ? had.scrollTop : -1; box.dataset.of = 'self'; box.hidden = false
  const close = el('button', 's-shut', '×'); close.setAttribute('aria-label', 'Закрыть'); close.onclick = () => { box.hidden = true }
  const does = el('div', 's-does'), act = (name, words, go, off) => { const b = el('button', 's-act'); b.append(el('b', '', name), el('small', '', words)); b.disabled = !!off; b.onclick = go; return b }
  if (lab && lab.now) {
    const back = left(lab.back), look = left(lab.look), stars = price('leap')
    does.append(act('Откатить', !lab.undo ? 'пока нечего' : back ? `через ${clock(back)}` : 'вернёт последний выбор', () => { say({ undo: 1 }); box.hidden = true }, !lab.undo || back),
      act('Мутировать', !me.cells ? 'сначала стань клеткой' : lab.mutants.length ? 'три тела ждут' : look ? stars ? `сразу за ${stars}★` : `через ${clock(look)}` : 'три новых тела, даром', () => { if (lab.mutants.length) return show('mutants'); if (look) { box.hidden = true; return offer('leap') } say({ look: 1 }); await3() }, !me.cells || !lab.mutants.length && look && !stars),
      act('Прежние', lab.past.length ? back ? `через ${clock(back)}` : `помню: ${lab.past.length}` : 'пока нет', () => { page = 0; show('past') }, !lab.past.length || back))
  }
  const anew = el('button', 's-act s-anew'); anew.append(el('b', '', 'Новая жизнь'), el('small', '', `эта даст +${me.lived.pays} ДНК · всего ${me.gems}`)); anew.onclick = () => fresh(me)
  const hand = el('button', 's-act s-hands'); hand.append(el('b', '', 'Редактор'), el('small', '', me.cells ? 'собери тело сам, часть за частью' : 'сначала стань клеткой')); hand.disabled = !me.cells; hand.onclick = () => { editor.ask({ edit: 'open' }); box.hidden = true }
  const free = me.shore || shore, out = act(me.land ? 'В воду' : 'На сушу', me.land ? 'тело, ступень и ДНК останутся' : free ? 'выйти на ногах к пяти племенам' : 'откроется со ступени 6', () => { say({ land: !me.land }); box.hidden = true }, !me.cells || !free); out.classList.add('s-hands')
  const heir = me.land && me.land.heir ? act('Новая жизнь с наследством', 'ещё один орган навсегда, тотем останется', () => { say({ heir: 1 }); box.hidden = true }) : ''; if (heir) heir.classList.add('s-hands')
  const list = el('ol', 's-ladder'); list.append(...ladder.map((r, n) => { const rung = n + 1, li = el('li', rung < me.rung ? 'had' : rung === me.rung ? 'now' : rung <= me.rung + 3 ? 'next' : 'far'), words = el('div'); words.append(el('b', '', li.className === 'far' ? '· · ·' : r.name)); if (rung <= me.rung) words.append(el('span', '', r.how), ...(rung === me.rung ? [el('small', '', r.fear)] : [])); else if (li.className === 'next') words.append(el('span', '', r.gift)); li.append(written(String(rung), { size: 2, colour: rung <= me.rung ? 'gold' : 'pale' }), words); return li }))
  const round = []; if (me.rung >= me.top) { const go = el('button', 's-main', 'Начать новый круг'); go.onclick = () => { say({ again: 1 }); box.hidden = true }; round.push(el('p', '', 'Снова нить, но вся еда навсегда сытнее на четверть. Нынешнее тело останется в воде твоим родичем.'), go) }
  box.replaceChildren(close, el('h2', '', `Ступень ${me.rung} из ${me.top}${me.rounds ? ` · круг ${me.rounds + 1}` : ''}`), does, out, heir, hand, anew, ...round, list); const here = list.querySelector('.now'); list.scrollTop = top >= 0 ? top : here ? max(0, here.offsetTop - 60) : 0
}
export function press(now) { say({ lab: 1 }); sheet(now) }

/** Another life: what this one came to, and the way of the next. A touch of a way is the one confirmation. */
export function fresh(now) {
  me = now || me; const box = $('sheet'), l = me.lived, close = el('button', 's-shut', '×'), all = el('div', 's-ways'), hand = el('button', 's-act s-hands'), says = el('p', 's-dim'); let byHand = false; box.dataset.of = 'fresh'; box.hidden = false; close.setAttribute('aria-label', 'Закрыть'); close.onclick = () => { box.hidden = true }
  all.append(...ways.map(([id, name, words]) => { const b = el('button', 's-act'); b.append(el('b', '', name), el('small', '', words)); b.onclick = () => { box.hidden = true; if (byHand) return editor.ask({ edit: 'new', way: id }); say({ fresh: id }); sound('birth') }; return b }))
  const choose = on => { byHand = on; hand.setAttribute('aria-pressed', on); hand.replaceChildren(el('b', '', on ? '✓ Собрать в редакторе' : 'Собрать в редакторе'), el('small', '', 'даром, до начала жизни')); says.textContent = on ? 'Кем начать? Нажмёшь, и откроется редактор.' : 'Кем начать? Нажмёшь, и новая нить уже в воде.' }; hand.onclick = () => choose(!byHand); choose(false)
  box.replaceChildren(close, el('h2', '', 'Новая жизнь'), el('p', '', `Эта закончится: ступень ${me.rung}, ${clock(l.seconds)}, съедено ${l.eaten}, добычи ${l.kills}. Получишь +${l.pays} ДНК.`), hand, says, all)
}

/** A rung is reached: for a couple of seconds its name, what is new, and how it is used. */
export function rise(now) {
  const r = ladder[now.rung - 1]; if (!r) return
  const box = $('rise'), name = el('canvas'); write(name, r.name, { colour: 'gold', size: r.name.length > 9 ? 3 : 4 })
  box.replaceChildren(el('small', '', `Ступень ${now.rung}`), name, el('b', '', r.gift[0].toUpperCase() + r.gift.slice(1)), el('span', '', r.how)); box.hidden = true; void box.offsetWidth; box.hidden = false; clearTimeout(rise.t); rise.t = setTimeout(() => { box.hidden = true }, 3000); sound('grow'); spray()
}
