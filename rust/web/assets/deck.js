// The two sides and their powers. СПАСИ and СОЖГИ stand at the bottom of the screen; either opens a hand of cards,
// the living ones the world has dealt and one for each power on the server's menu, that the thumb swipes through; the card in the middle is the one
// the button below pays for.
import { $, burst, clock, el, game, left, move, on, pop, shake, stars, tell, toast } from './core.js'
import { hideAnimal } from './animal.js'
import { expect, flash } from './impact.js'
import { card, copyOf, enliven, faceOf, RARE, rankOf, sprite, verb, write } from './pixel.js'
import { drawer, layer, mind } from './sheet.js'
import { play } from './sound.js'
import { underHand } from './people.js'
import { buy, buzz, needTelegram, post, tg } from './tg.js'
import { openTon, takesTon } from './ton.js'

const tray = $('tray'), hand = $('hand'), pay = $('pay'), free = $('free'), coin = $('coin'), picker = $('picker')
let good = true, slots = [], at = -1, kind = -1, busy = false, turning = false, middles = [], step = 80, raf = 0
// Where each side was left, by the power's name.
const kept = {}
// A side opens at first on what is one touch to do, never on a power that asks a question before it can be paid for:
// good on its rain, ill on its fire, which is the finest to look at.
const FIRST = { true: 'rain', false: 'fire' }
/** The card a side will open on, among `items`: where it was left, or its first. */
function opening(which, items) {
  for (const id of [kept[which], FIRST[which]]) { const n = items.findIndex(it => it.id === id); if (n >= 0) return n }
  return Math.max(0, items.findIndex(it => !it.of_a_kind))
}
// What is asked of a power for one kind: on the button, and over the kinds to choose from.
const WHOM = { litter: ['Кому?', 'Кому подарить выводок?'], ark: ['Кого?', 'Кого призвать на остров?'], plague: ['На кого?', 'На кого наслать мор?'] }
const whomOf = it => WHOM[it.id] || ['Кого?', `${it.label}: выбери зверей`]

// A living card is of this moment: it has a reason, a rarity of its own and seconds left.
const living = () => game.state && game.state.deck || []
const side = which => [...living(), ...(game.state ? game.state.menu : [])].filter(it => it.good === which)
const isOpen = () => tray.classList.contains('on')
const chosen = () => slots[at] && slots[at].it

// ---------------------------------------------------------------- the hand
function lay() {
  const items = side(good)
  // The card a side opens on has a neighbour on either hand: it is seen at once that there are more, and where.
  if (items.length > 2 && items[0].id === FIRST[good]) items.splice(0, 2, items[1], items[0])
  hand.replaceChildren(); at = -1; kind = -1
  slots = items.map((it, n) => {
    const slot = el('div', 'slot'), b = el('button')
    slot.append(b); hand.append(slot)
    b.onclick = () => { if (n !== at) goTo(n); else if (it.of_a_kind) pick(); else pop(pay, 1.06) }
    return { it, slot, b }
  })
  for (const s of slots) face(s)
  measure()
  hand.scrollLeft = scrollFor(opening(good, items)); fan()
}
function face(s) {
  card(s.b, { good: s.it.good, rank: rankOf(s.it), name: s.it.label, price: s.it.stars, ...faceOf(s.it, game.state) })
  s.b.classList.toggle('alive', !!s.it.expires_in)
  s.b.setAttribute('aria-label', `${s.it.label}, ${stars(s.it.stars)}`)
}
function measure() {
  middles = slots.map(s => s.slot.offsetLeft + s.slot.offsetWidth / 2)
  step = middles.length > 1 ? middles[1] - middles[0] : 80
}
const scrollFor = n => (middles[n] || 0) - hand.clientWidth / 2
const goTo = n => { if (slots[n]) hand.scrollTo({ left: scrollFor(n), behavior: 'smooth' }) }
/** Fans the cards by where the thumb has brought them: the middle one stands up, the rest lean away. */
function fan() {
  raf = 0
  const middle = hand.scrollLeft + hand.clientWidth / 2
  let best = -1, near = 99
  slots.forEach((s, n) => {
    const d = (middles[n] - middle) / step, far = Math.min(3, Math.abs(d)), up = Math.max(0, 1 - far)
    if (far < near) { near = far; best = n }
    s.b.style.transform = `translate3d(0,${((1 - up) * 9 + Math.max(0, far - 1) * 9 - up * 5).toFixed(1)}px,0) rotate(${(Math.max(-3, Math.min(3, d)) * 5).toFixed(2)}deg) scale(${(.95 + up * .12).toFixed(3)})`
    s.b.querySelector('.foil i').style.transform = `translateX(${(Math.max(-1.5, Math.min(1.5, d)) * 30).toFixed(1)}%)`
    s.slot.style.zIndex = 10 - Math.round(far)
  })
  if (best !== at) choose(best)
}
hand.addEventListener('scroll', () => { if (!raf) raf = requestAnimationFrame(fan) }, { passive: true })
function choose(n) {
  const first = at < 0
  if (slots[at]) slots[at].slot.classList.remove('c')
  at = n; kind = -1; shutPicker()
  const s = slots[n]; if (!s) return say()
  s.slot.classList.add('c'); kept[good] = s.it.id; enliven(s.b); say()
  if (!first) { play('tick'); buzz('pick') }
}
// A mouse has no thumb: its wheel and the arrow keys go through the hand too.
hand.addEventListener('wheel', e => { if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) hand.scrollLeft += e.deltaY }, { passive: true })
addEventListener('keydown', e => { if (isOpen() && $('sheet').hidden && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) goTo(at + (e.key === 'ArrowLeft' ? -1 : 1)) })
addEventListener('resize', () => { if (isOpen()) { for (const s of slots) face(s); measure(); hand.scrollLeft = scrollFor(at); fan() } })

/** Writes what the middle card does and what the button is for. */
function say() {
  const it = chosen(); tell('card', it)
  const need = it && it.of_a_kind && kind < 0 && !!tg, rank = it ? rankOf(it) : 0
  // The arrows are those at the foot of the card: here they are told to be its strength.
  $('noteRank').textContent = !it ? '' : `${RARE[rank]} · ${it.expires_in ? lasts(it) : `сила ${(it.good ? '▲' : '▼').repeat(rank + 1)}`}`; $('noteRank').dataset.rank = rank
  $('noteText').textContent = !it ? '' : it.reason ? `${it.reason.replace(/[.!]?$/, '.')} ${it.note}` : it.note
  pay.disabled = free.disabled = coin.disabled = !it || busy
  if (!it) return
  write($('payVerb'), !tg ? 'В Telegram' : need ? whomOf(it)[0] : verb(it.icon || it.id, it.good), { size: 2 }); write($('payPrice'), `${it.stars}*`, { colour: 'gold', size: 2 })
  pay.setAttribute('aria-label', need ? whomOf(it)[1] : `${it.label}, ${stars(it.stars)}`)
  $('payKind').replaceChildren(...(kind >= 0 ? [sprite(game.state.kinds[kind].art, 1)] : [])); $('payKind').hidden = kind < 0
  free.hidden = !game.me.admin; coin.hidden = !!tg || !takesTon(game.state)
}
/** How long a living card stays on the table, as the server last told of it. */
function lasts(it) {
  const now = living().find(one => one.id === it.id), s = now ? left(now.expires_in) : 0
  return s ? `ещё ${clock(s)}` : 'уходит'
}
on('second', () => { const it = isOpen() && chosen(); if (it && it.expires_in) say() })

// ---------------------------------------------------------------- for whom
const picking = () => picker.classList.contains('on')
function shutPicker() { if (picking()) { picker.classList.remove('on'); mind() } }
layer(7, picking, shutPicker)
function pick() {
  const it = chosen(), { state } = game; if (!it) return
  play('tap')
  $('pickTitle').textContent = whomOf(it)[1]
  $('pickKinds').replaceChildren(...state.kinds.map((k, n) => {
    const b = el('button', 'whom')
    b.append(sprite(k.art, 1.5), el('small', '', k.many)); b.disabled = it.id !== 'ark' && !state.counts[n]
    b.onclick = () => { kind = n; shutPicker(); say(); play('coin'); buzz('pick'); pop(pay, 1.08) }; return b
  }))
  picker.classList.add('on'); mind()
}
$('pickShut').onclick = shutPicker

// ---------------------------------------------------------------- opening, turning over, shutting
function wear() {
  tray.classList.toggle('ill', !good); document.body.classList.toggle('forIll', !good)
  $('tabGood').setAttribute('aria-pressed', good); $('tabIll').setAttribute('aria-pressed', !good)
}
/** Opens a side's hand, on a power if one is named, and for a kind if one is: `true` is good, `false` ill. */
export function openDeck(which, power = '', whom = -1) {
  if (!side(which).length) return
  hideAnimal(); good = which; if (power) kept[which] = power
  wear(); tray.classList.add('on'); $('veil').classList.add('on'); document.body.classList.add('dealing')
  lay(); play('flip'); buzz(); mind()
  slots.forEach((s, n) => move(s.slot, [{ transform: 'translateY(120px)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 360, delay: Math.abs(n - at) * 45, easing: 'cubic-bezier(.2,1.3,.4,1)', fill: 'backwards' }))
  if (whom >= 0 && chosen() && chosen().of_a_kind && game.state.kinds[whom]) { kind = whom; say() }
}
/** Opens a power's card by its name, as a link to it does. */
export function openPower(id, whom = -1) { const it = game.state && [...living(), ...game.state.menu].find(one => one.id === id); if (it) openDeck(it.good, id, whom) }
export function shutDeck() {
  if (!isOpen()) return
  shutPicker(); prices(); tray.classList.remove('on'); $('veil').classList.remove('on'); document.body.classList.remove('dealing'); enliven(null); mind()
}
layer(6, isOpen, shutDeck)
drawer(tray, [$('trayGrab'), tray.querySelector('.tabs'), tray.querySelector('.note')], shutDeck)
on('power', openPower)
$('veil').onclick = () => { play('tap'); shutDeck() }
$('trayShut').onclick = () => { play('tap'); shutDeck() }

/** Turns the hand over to the other side: each card goes edge on and comes back another. */
async function turn(which) {
  if (which === good || turning || busy) return
  turning = true; play('flip'); buzz()
  const lifts = () => slots.map(s => s.b.firstChild), about = n => Math.abs(n - at) * 35
  const all = (from, to, easing) => Promise.all(lifts().map((node, n) => { const a = move(node, [{ transform: `perspective(500px) rotateY(${from}deg)` }, { transform: `perspective(500px) rotateY(${to}deg)` }], { duration: 150, delay: about(n), easing, fill: 'both' }); return a ? a.finished.then(() => { if (!to) a.cancel() }, () => {}) : null }))
  await all(0, 90, 'ease-in')
  good = which; wear(); lay()
  await all(-90, 0, 'cubic-bezier(.34,1.56,.64,1)')
  turning = false
}
$('tabGood').onclick = () => turn(true); $('tabIll').onclick = () => turn(false)
$('faceGood').onclick = () => openDeck(true); $('faceIll').onclick = () => openDeck(false)

// ---------------------------------------------------------------- paying
const order = () => ({ power: chosen().id, ...(kind >= 0 ? { kind } : {}) })
async function press(how) {
  const it = chosen(); if (!it || busy) return
  if (needTelegram(`p_${it.id}${kind >= 0 ? `_${kind}` : ''}`)) return
  if (it.of_a_kind && kind < 0) { play('no'); shake(pay); return pick() }
  const s = slots[at], whom = kind
  busy = true; say(); pay.classList.add('charging'); play('charge'); buzz()
  const done = await how(order(), `p_${it.id}${whom >= 0 ? `_${whom}` : ''}`)
  busy = false; pay.classList.remove('charging'); say()
  if (!done) return
  // The deed is done where the live camera looks, a few seconds from now: the viewer is taken there to see it, and
  // the news of it will be known for theirs.
  const rank = rankOf(it)
  expect(it.id, 180, it); tell('home'); play(it.good ? 'good' : 'bad'); buzz('ok'); flash(it.good ? '#ffe27a' : '#ff5a26', .2 + rank * .08)
  if (isOpen()) { burst(s.b, it.good, 12 + rank * 6); cast(s.b, it.good, rank); shutDeck() }
  toast('Принято. Смотри на остров')
}
pay.onclick = () => { const it = chosen(); press(async (body, want) => { const done = await buy('invoice', body, want); if (done && it) tell('paid', it.label); return done }) }
underHand(() => press(async body => { const r = await post('invoice', { ...body, balance: true }); if (r.error) toast(r.error); return !r.error }))
// On the plain page alone, and nowhere within Telegram: there the island is paid for in Stars.
coin.onclick = () => { const it = chosen(); if (!it || busy) return; if (it.of_a_kind && kind < 0) return pick(); openTon(game.state, it, kind, toast) }
free.onclick = () => press(async body => { const r = await post('gift', body); if (r.error) toast(r.error); return !r.error })

/** The card flies off to the rope that good and ill pull. */
function cast(host, fair, rank) {
  const from = host.getBoundingClientRect(), rope = $(document.body.classList.contains('bout') ? 'boutPaws' : 'knot'), to = rope.firstElementChild.getBoundingClientRect(), ghost = copyOf(host)
  ghost.className = 'ghost'; ghost.style.cssText = `left:${from.left}px;top:${from.top}px;width:${from.width}px;height:${from.height}px`
  $('fx').append(ghost)
  const dx = to.left + to.width / 2 - from.left - from.width / 2, dy = to.top + to.height / 2 - from.top - from.height / 2
  const flight = move(ghost, [{ transform: 'none', opacity: 1 }, { transform: 'scale(1.14)', opacity: 1, offset: .28 }, { transform: `translate(${dx}px,${dy}px) scale(.08) rotate(24deg)`, opacity: .3 }], { duration: 650, easing: 'cubic-bezier(.5,0,.8,.4)' })
  const hit = () => { const gem = rope.firstElementChild.firstElementChild || rope.firstElementChild; ghost.remove(); pop(gem, 1.4); burst(gem, fair, 6 + rank * 4) }
  if (flight) flight.onfinish = hit; else hit()
}

// ---------------------------------------------------------------- the menu as it is
// The server may change a price, or take a power off for a while, with the page open: the cards say so at once,
// though not under the finger of one who is paying.
let menu = ''
/** Under each side's word stands the price of the card it opens on, and no other. */
function prices() {
  for (const [which, node] of [[true, 'priceGood'], [false, 'priceIll']]) { const items = side(which); if (items.length) write($(node), `${items[opening(which, items)].stars}*`, { colour: 'gold', size: 2 }) }
}
function read() {
  // Each second a living card is a second older: that alone lays nothing anew.
  const now = JSON.stringify([living().map(it => ({ ...it, expires_in: 1 })), game.state.menu])
  if (now === menu || busy || turning) return
  menu = now
  prices()
  if (!isOpen()) return
  const was = chosen(), whom = kind
  lay(); if (was && chosen() && chosen().id === was.id) { kind = whom; say() } else if (was && was.expires_in) toast('Эта карта ушла. На столе другие')
}
on('state', read)
on('me', () => { if (isOpen()) say() })
