// The acts paid for in stars, and free for an admin: the island's fanned hand. The card in the middle is the one the
// button pays for, and under the hand stands what will happen, and to whom.
import * as living from './living.js'
import { ART, card, el, enliven, RARE, rarity, write } from './cards.js'

const $ = id => document.getElementById(id), { max, min, abs, round } = Math
const LAST = {}
let own = true, slots = [], at = -1, middles = [], step = 80, raf = 0, busy = false, menu = [], ask, did = () => {}, shown = () => {}, admin = false, buzz, sound, tg, note, door

const isOpen = () => $('tray').classList.contains('on')
const chosen = () => slots[at] && slots[at].it
function lay() {
  $('hand').replaceChildren(); at = -1
  slots = menu.filter(it => it.own === own).map((it, n) => { const slot = el('div', 's-slot'), b = el('button'); slot.append(b); $('hand').append(slot); b.onclick = () => { if (n !== at) goTo(n) }; return { it, slot, b } })
  for (const s of slots) { card(s.b, { good: s.it.own, rank: rarity(s.it.stars), name: s.it.label, price: s.it.stars, icon: ART[s.it.id] ? s.it.id : 'rare' }); s.b.setAttribute('aria-label', `${s.it.label}, ${s.it.stars}`) }
  measure(); const n = max(0, slots.findIndex(s => s.it.id === LAST[own])); $('hand').scrollLeft = scrollFor(n < 1 && !LAST[own] ? min(1, slots.length - 1) : n); fan()
}
function measure() { middles = slots.map(s => s.slot.offsetLeft + s.slot.offsetWidth / 2); step = middles.length > 1 ? middles[1] - middles[0] : 80 }
const scrollFor = n => (middles[n] || 0) - $('hand').clientWidth / 2
const goTo = n => { if (slots[n]) $('hand').scrollTo({ left: scrollFor(n), behavior: 'smooth' }) }
function fan() {
  raf = 0; const middle = $('hand').scrollLeft + $('hand').clientWidth / 2; let best = -1, near = 99
  slots.forEach((s, n) => { const d = (middles[n] - middle) / step, far = min(3, abs(d)), up = max(0, 1 - far); if (far < near) { near = far; best = n }
    s.b.style.transform = `translate3d(0,${((1 - up) * 9 + max(0, far - 1) * 9 - up * 5).toFixed(1)}px,0) rotate(${(max(-3, min(3, d)) * 5).toFixed(2)}deg) scale(${(.95 + up * .12).toFixed(3)})`; s.b.querySelector('.foil i').style.transform = `translateX(${(max(-1.5, min(1.5, d)) * 30).toFixed(1)}%)`; s.slot.style.zIndex = 10 - round(far) })
  if (best !== at) { const first = at < 0; if (slots[at]) slots[at].slot.classList.remove('c'); at = best; if (slots[at]) { slots[at].slot.classList.add('c'); LAST[own] = slots[at].it.id; enliven(slots[at].b) } say(); if (!first) { buzz('light'); sound('tick') } }
}
$('hand').addEventListener('scroll', () => { if (!raf) raf = requestAnimationFrame(fan) }, { passive: true })
$('hand').addEventListener('wheel', e => { if (abs(e.deltaY) > abs(e.deltaX)) $('hand').scrollLeft += e.deltaY }, { passive: true })
addEventListener('resize', () => { if (isOpen() && more()) lay() })
function say() {
  const it = chosen(); shown(it); $('pay').disabled = $('free').disabled = !it || busy; if (!it) return
  $('actRank').textContent = `${it.label} · ${RARE[rarity(it.stars)].toLowerCase()}`; $('actNote').textContent = `${it.note}. ${it.hope}.`
  write($('payVerb'), busy ? 'Ждём' : it.own ? 'Взять' : 'Устроить', { size: 2 }); write($('payPrice'), `${it.stars}*`, { colour: 'gold', size: 2 }); const some = it.own && it.id !== 'return' ? gifts : 0; $('free').hidden = !admin && !some; $('free').textContent = admin ? 'Даром' : `Подарок · ${some}`
}
/** Opens the hand: on its living cards, or on the fixed ones when one of them is asked for by name or no other lies there. */
function open(which, id, live) { if (!menu.length) return; own = which; const more = id ? !live : live === undefined ? !living.many(own) && !living.many(!own) : !live; if (id && !live) LAST[own] = id; living.away(); $('tray').classList.toggle('more', more); $('more').textContent = more ? 'Живые карты' : 'Ещё силы'; $('tray').classList.add('on'); $('tray').classList.toggle('all', !own); $('veil').classList.add('on'); $('tabOwn').setAttribute('aria-pressed', own); $('tabAll').setAttribute('aria-pressed', !own); if (more) lay(); else living.turn(own, live && id); sound('deal') }
export function shut() { if (!isOpen()) return; $('tray').classList.remove('on'); $('veil').classList.remove('on'); enliven(null) }
const more = () => $('tray').classList.contains('more')
$('tabOwn').onclick = () => open(true, null, !more()); $('tabAll').onclick = () => open(false, null, !more()); $('more').onclick = () => open(own, null, more()); $('trayShut').onclick = $('veil').onclick = shut
addEventListener('keydown', e => { if (e.key === 'Escape') shut() })

async function post(what, body) {
  try { const r = await fetch(`api/${what}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ init: ask(), ...body }) }); return await r.json().catch(() => ({ error: 'Вода не ответила' })) } catch { return { error: 'Нет связи' } }
}
/** Waits for the sea to do what was paid for; says so if the stars came back. */
async function settle(id, what, paid, label) { for (let n = 0; n < 20; n++) { await new Promise(then => setTimeout(then, 1100 + n * 250)); const r = await post('order', { id }); if (r.state === 'done') return did(what, paid, label); if (r.state === 'back') return note(`Не вышло: ${r.why}. Звёзды возвращаются`) } }
async function press(how) { const it = chosen(); if (!it || busy) return; busy = true; say(); await sell({ power: it.id }, how, it.label, it.id); busy = false; say() }
/** Sells one thing, a power or a living card: for stars, out of the balance, or for nothing. */
async function sell(what, how, label, id = '') {
  const gift = how === true, balance = how === 'balance'
  if (!gift && !balance && !admin && !tg) return door()
  buzz('medium'); const r = await post('cast', { ...what, gift, balance })
  if (r.error) return note(r.error)
  if (r.link) { if (!tg || !tg.openInvoice) return note('Обнови Telegram, чтобы платить звёздами'); tg.openInvoice(r.link, how => { if (how === 'paid') { shut(); note(`${label}: сейчас случится`); settle(r.order, id, true, label) } }); return }
  shut(); settle(r.order, id, false, label)
}
$('pay').onclick = () => press(false); $('free').onclick = () => press(true)

/** What goes on by somebody's will, whose it is, and the way to end it. */
export function goes(mods) {
  const box = $('mods'), key = mods.map(m => m.id).join(); if (box.dataset.of !== key) { box.dataset.of = key; box.replaceChildren(...mods.map(() => { const b = el('button'); b.append('', el('em')); b.onclick = () => open(false, 'calm'); return b })) }
  const calm = menu.find(it => it.id === 'calm'); mods.forEach((m, n) => { const b = box.children[n]; b.firstChild.data = `${m.name} · ${m.by} · ${m.left} с `; b.lastChild.textContent = calm ? `Стоп ${calm.stars}★` : '' })
}
let gifts = 0
/** How many free acts wait: shown on the button that opens the hand. */
export function given(n) { if (n === gifts) return; if (n > gifts) $('acts').classList.add('gift'); gifts = n; $('acts').dataset.gifts = n || ''; living.given(n); if (isOpen() && more()) say() }
/** Not sold for now: measured, it was not worth its price. */
const OFF = ['return']
export function begin(how) { ({ menu, ask, did, shown, admin, buzz, sound, tg, note, door } = how); menu = menu.filter(it => it.id !== 'skin' && (admin || !OFF.includes(it.id))); $('acts').hidden = !menu.length; write($('acts').querySelector('canvas'), 'Силы', { size: 2 }); $('acts').onclick = () => open(living.many(true) || !living.many(false)); living.begin({ sell, admin, shown, open: id => open(true, id, true), tap: () => { buzz('light'); sound('tick') } }) }
/** Opens an act by its name, as when the page itself offers it. */
export const offer = id => { const it = menu.find(one => one.id === id); if (it) open(it.own, id) }
/** The hand as it was left; and the card in its middle, bought another way. */
export const shop = () => open(own)
export const buy = how => more() ? press(how) : living.buy(how)
/** What an act costs; nothing when it is not sold here. */
export const price = id => { const it = menu.find(one => one.id === id); return it ? it.stars : 0 }
