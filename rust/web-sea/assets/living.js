// The living cards: made by the sea of what is happening just now, with whom and why, and gone when it is over. They
// lie on top of the hand, the player's own on one side and the world's on the other; the fixed powers are behind
// «Ещё». When a card has a strong reason it offers itself once over the water, small, and is easily put away.
import { el, icon } from './cards.js'

const $ = id => document.getElementById(id), { max, min } = Math
const TIMES = [1, 2, 5], STAKES = [10, 25, 100], APART = 40000, SHOWS = 9000
let own = [], world = [], dispute = null, got = { own: 0, world: 0 }, mine = true, chosen = null, times = 0, stake = 10, busy = false
let sell, gifts = 0, admin = false, shown = () => {}, open = () => {}, tap = () => {}, offered = 0, off = 0, key = ''
const seen = new Set()

const age = of => (performance.now() - got[of]) / 1000
const left = (card, of) => max(0, Math.ceil(card.left - age(of)))
const clock = s => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
/** What a card will do at the strength chosen: its words with the numbers of that strength in them. */
const does = (card, n) => card.note.replace(/%(\d)/g, (_, k) => card.much[k][n])
const all = () => mine ? own : world
const card = () => all().find(c => c.id === chosen)
const side = () => dispute && !mine ? dispute.sides.findIndex((_, n) => `s${dispute.id}-${n}` === chosen) : -1

/** How many there are on a side of the hand. */
export const many = self => self ? own.length : world.length + (dispute ? 1 : 0)

function pick(id) { chosen = chosen === id ? null : id; times = 0; tap(); draw(true) }
const button = (name, words, press) => { const b = el('button', name, words); b.onclick = e => { e.stopPropagation(); press() }; return b }

/** Under the card chosen: how strong, for how much, and the ways to pay. */
function terms(body, stars, label, free) {
  const box = el('div', 'l-terms'), pay = button('s-main', busy ? 'Ждём' : `${stars} ★`, () => go(false)); pay.disabled = busy
  const row = el('div', 'l-pay'); row.append(pay); if (free) row.append(button('s-main s-free', admin ? 'Даром' : `Подарок · ${gifts}`, () => go(true)))
  box.append(...body, row); return box
}
const go = async how => {
  const c = card(), n = side(); if (busy || !c && n < 0) return
  const body = c ? { card: c.id, strength: TIMES[times] } : { card: chosen, stars: stake }
  busy = true; draw(true); await sell(body, how, c ? c.name : dispute.sides[n].name); busy = false; draw(true)
}
/** The card in hand, paid for out of the balance or as a gift. */
export const buy = how => go(how)

function row(c, of) {
  const on = c.id === chosen, box = el('div', `l-card${on ? ' on' : ''}${c.hot ? ' hot' : ''}${c.own ? '' : ' ill'}`), head = button('l-head', '', () => pick(c.id)), words = el('span', 'l-words')
  words.append(el('b', '', c.name), el('small', '', c.why)); const time = el('i', '', clock(left(c, of))); time.dataset.id = c.id
  const end = el('span', 'l-end'); end.append(el('em', '', `${c.stars * (on ? TIMES[times] : 1)}★`), time)
  head.setAttribute('aria-expanded', on); head.append(icon(c.icon), words, end); box.append(head)
  if (on) {
    const force = el('div', 'l-force'); force.append(...TIMES.map((t, n) => { const b = button('', `×${t}`, () => { times = n; tap(); draw(true) }); b.setAttribute('aria-pressed', n === times); return b }))
    box.append(terms([el('p', '', `${does(c, times)}.`), force], c.stars * TIMES[times], c.name, admin || c.own && gifts > 0 && !times))
  }
  return box
}
function quarrel() {
  const box = el('div', 'l-dispute'), d = dispute, sum = max(1, d.sides[0].sum + d.sides[1].sum), time = el('i', '', d.left > 0 ? clock(left(d, 'world')) : 'считаем'); time.dataset.id = 'dispute'
  const head = el('div', 'l-vs'); head.append(el('b', '', 'Спор'), time)
  const sides = el('div', 'l-sides'); sides.append(...d.sides.map((s, n) => {
    const id = `s${d.id}-${n}`, b = button(`l-side${id === chosen ? ' on' : ''}`, '', () => pick(id)), bar = el('u'); bar.style.width = `${100 * s.sum / sum}%`
    b.append(el('b', '', s.name), el('small', '', s.note), el('em', '', `${s.sum}★`), bar, el('small', '', s.by.map(([who, n]) => `${who} ${n}★`).join(', ') || 'Пока никто'))
    return b
  }))
  box.append(head, sides)
  const n = side(); if (n >= 0 && d.left > 0) {
    const s = d.sides[n], force = el('div', 'l-force'), other = el('input'); other.type = 'number'; other.min = 5; other.max = 2500; other.value = stake; other.inputMode = 'numeric'; other.setAttribute('aria-label', 'Сколько звёзд')
    other.onchange = () => { stake = max(5, min(2500, Math.round(+other.value) || 10)); draw(true) }
    force.append(...STAKES.map(t => { const b = button('', `${t}★`, () => { stake = t; tap(); draw(true) }); b.setAttribute('aria-pressed', t === stake); return b }), other)
    box.append(terms([el('p', '', `Соберёт больше звёзд: сбудется большое. Соберёт меньше: звёзды не вернутся, но сбудется малое. ${s.small}.`), force], stake, s.name, admin))
  }
  return box
}
/** Draws the hand's living part anew when it has changed, and only its clocks when it has not. */
export function draw(force) {
  const box = $('living'); if (!$('tray').classList.contains('on') || $('tray').classList.contains('more')) return
  if (box.contains(document.activeElement) && document.activeElement.tagName === 'INPUT' && !force) return
  const now = JSON.stringify([mine, chosen, times, stake, busy, gifts, all().map(c => [c.id, c.why]), dispute && !mine && [dispute.id, dispute.sides, dispute.left > 0]])
  if (now !== key || force) {
    key = now; const at = box.scrollTop
    box.replaceChildren(...(dispute && !mine ? [quarrel()] : []), ...all().map(c => row(c, mine ? 'own' : 'world')), ...(many(mine) ? [] : [el('p', 's-dim', mine ? 'Пока всё спокойно. Карты появятся, когда что-то случится' : 'В воде пока тихо. Карты появятся, когда что-то случится')]))
    box.scrollTop = at; const c = card(), n = side(); shown(c ? { id: c.id, stars: c.stars * TIMES[times], label: c.name } : n >= 0 ? { id: chosen, stars: stake, label: dispute.sides[n].name } : null)
  }
  for (const i of box.querySelectorAll('[data-id]')) { const c = i.dataset.id === 'dispute' ? dispute : all().find(one => one.id === i.dataset.id); if (c) i.textContent = i.dataset.id === 'dispute' && !left(c, 'world') ? 'считаем' : clock(left(c, mine ? 'own' : 'world')) }
}
setInterval(draw, 1000)

/** Turns to one side of the hand; with nothing chosen, the first card stands open. */
export function turn(self, id) { mine = self; chosen = id || (all()[0] || {}).id || null; times = 0; key = ''; draw(true) }

/** What the sea says of the player's own cards. The strong ones offer themselves. */
export function told(cards, quiet) {
  if (!cards) return
  own = cards; got.own = performance.now(); if (offered && !own.some(c => c.id === offered)) away()
  const hot = own.find(c => c.hot && !seen.has(c.why)), now = performance.now()
  if (hot && !quiet && !offered && now - off > APART && !document.body.classList.contains('bare') && $('sheet').hidden && $('pick').hidden && !$('tray').classList.contains('on')) offer(hot)
  $('acts').dataset.living = many(true) + many(false) ? 1 : ''; draw()
}
/** The disaster that is coming or goes on: its name, how long, and who will live through it. */
function doom(now) {
  const box = $('doom'); if (!now) box.dataset.off = ''; box.hidden = !now || box.dataset.off === now.id + now.on; if (!now) return
  const [name, time, who] = box.children; box.dataset.of = now.id + now.on; name.textContent = now.on ? now.name : `${now.name} идёт`; time.textContent = clock(now.left); who.textContent = `${now.who}.${now.on ? ' Твоего зверя ранит, но не убьёт.' : ''}`
}
export function sea(w) { doom(w.fate && w.fate.now); world = w.cards || []; dispute = w.dispute || null; got.world = performance.now(); if (!mine && chosen && !card() && side() < 0 && !busy) chosen = null; $('acts').dataset.dispute = dispute && dispute.left > 0 ? 1 : ''; draw() }

function offer(c) {
  offered = c.id; seen.add(c.why); if (seen.size > 60) seen.clear()
  const b = $('offer'), words = el('span'); words.append(el('b', '', c.name), el('small', '', c.why)); b.replaceChildren(icon(c.icon), words, el('em', '', `${c.stars}★`)); b.hidden = false; tap()
  clearTimeout(offer.t); offer.t = setTimeout(away, SHOWS); b.onclick = () => { const id = c.id; away(); open(id) }
}
/** Puts the small card away; true when there was one. */
export function away() { if (!offered) return false; offered = 0; off = performance.now(); clearTimeout(offer.t); $('offer').hidden = true; return true }

export function given(n) { gifts = n; draw() }
export function begin(how) { ({ sell, admin, shown, open, tap } = how) }
