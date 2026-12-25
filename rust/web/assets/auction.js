// The auction: one thing the island will do, or a few to choose from, and the largest bid when the time runs out
// decides.
//
// `/now` tells of it as `auction`, and nothing is shown while there is none:
//   { id, ends_in, leader, amount, lot, lots: [{ id, label, power, good }], next }
//   id        this auction and no other; sent back with a bid
//   ends_in   seconds left; the server may add some when a bid comes at the last moment
//   leader    the name of who leads, or null;  amount  their bid in Stars, or 0;  lot  the `id` of what they bid on
//   lots      what may be bid on; `power` is a power's name from the menu, for its picture
//   next      the least bid that would lead now
// A bid is POST /api/bid { init, auction: id, lot, stars }, answered { link } to pay by, or { error }. The page says
// that the Stars of whoever is outbid come back: the server must see to it.
import { $, burst, clock, el, game, left, on, pop, shake, spaced, toast } from './core.js'
import { iconOf, look, dress, write, written } from './pixel.js'
import { openSheet, shutSheet } from './sheet.js'
import { play } from './sound.js'
import { buy, buzz } from './tg.js'

const bar = $('auction')
let now = null, longest = 1, mine = null, panel = null, picked = null

const lotOf = a => a.lots.find(l => l.id === a.lot) || a.lots[0]
const least = a => Math.max(1, a.next || a.amount + 1)

on('state', () => {
  const a = game.state.auction, was = now
  if (!a || !a.lots || !a.lots.length || a.ends_in <= 0) { now = null; bar.hidden = true; if (panel) { panel = null; shutSheet() } return }
  now = a
  const lot = lotOf(a)
  if (!was || was.id !== a.id) { longest = a.ends_in; mine = null; picked = null }
  longest = Math.max(longest, a.ends_in)
  if (was && was.id === a.id && was.amount !== a.amount) pop($('bidNow'), 1.25)
  bar.hidden = false; bar.classList.toggle('ill', !lot.good)
  dress($('bidIcon'), look(lot.power, lot.good))
  $('bidLot').textContent = lot.label; $('bidWho').textContent = a.leader || 'Ставок ещё нет'
  write($('bidNow'), a.amount ? `${a.amount}*` : '', { colour: 'gold', size: 1.5 })
  write($('bidNext'), `${least(a)}*`, { colour: 'dark', size: 1.5, edge: false }); write($('bidVerb'), a.leader ? 'Перебить' : 'Начать', { colour: 'dark', size: 1.5, edge: false })
  // `/now` is the same for everyone, so who was outbid is known by the page that made the bid.
  if (mine && mine.id === a.id && a.amount > mine.stars) {
    toast(`${a.leader || 'Кто-то'} перебивает: ${spaced(a.amount)}. Твои звёзды возвращаются`); play('no'); buzz('bad'); shake(bar); mine = null
  }
  if (panel) panel.told()
  tick()
})
function tick() {
  if (!now) return
  const s = left(now.ends_in), hot = s <= 10
  bar.classList.toggle('hot', hot); $('bidFill').style.transform = `scaleX(${Math.min(1, s / longest)})`
  write($('bidClock'), clock(s), { size: 1.5, colour: hot ? 'red' : 'ink' })
  if (panel) panel.time.textContent = s ? `Осталось ${clock(s)}` : 'Ставки приняты'
}
on('second', tick)

async function bid(lot, stars, button) {
  const id = now.id
  button.disabled = true; play('charge'); buzz()
  const paid = await buy('bid', { auction: id, lot, stars }, `b_${id}`)
  button.disabled = false; if (!paid) return
  mine = { id, stars }; burst(button, true); play('good'); buzz('ok'); shutSheet(); toast(`Твоя ставка: ${spaced(stars)}`)
}
// The button on the bar takes the lead at once for what the viewer has chosen in this auction. While there is a choice
// and they have not made it, it asks: nobody is to pay for the very thing they would undo.
$('bidRaise').onclick = () => { if (!now) return; const lot = now.lots.length > 1 ? picked : now.lots[0].id; if (lot === null) show(); else bid(lot, least(now), $('bidRaise')) }
$('bidOpen').onclick = () => { if (now) show() }

function show() {
  play('tap'); buzz()
  let lot = picked === null ? lotOf(now).id : picked, stars = least(now)
  const box = el('div', 'bids'), lead = el('p'), time = el('small', 'fine'), lots = el('div', 'lots'), row = el('div', 'amount'), field = el('input'), chips = el('div', 'chips'), go = el('button', 'go')
  box.append(el('h2', '', 'Последнее слово'), lead, lots, row, chips, go, time, el('small', 'fine', 'Решает самая большая ставка. Перебитому звёзды возвращаются.'))
  field.type = 'number'; field.inputMode = 'numeric'; field.setAttribute('aria-label', 'Своя ставка в звёздах')
  const set = n => { stars = Math.min(10000, Math.max(least(now), Math.round(n) || 0)); field.value = stars; label() }
  const label = () => { go.replaceChildren(el('b', '', 'Поставить'), written(`${stars}*`, { colour: 'gold', size: 2 })) }
  const button = (words, name, act) => { const b = el('button', 'chip', words); b.setAttribute('aria-label', name); b.onclick = () => { play('tick'); buzz('pick'); act() }; return b }
  row.append(button('−', 'Меньше', () => set(stars - 5)), field, button('+', 'Больше', () => set(stars + 5)))
  chips.append(...[10, 50, 100].map(n => button(`+${n}`, `Прибавить ${n}`, () => set(Math.max(stars, least(now)) + n))), button('×2', 'Вдвое больше', () => set(stars * 2)))
  // What is typed is let stand while it is typed, and is put right when the field is left or the bid is made.
  field.oninput = () => { stars = Math.round(+field.value) || 0; label() }
  field.onchange = () => set(+field.value)
  const paint = () => {
    lots.hidden = now.lots.length < 2
    lots.replaceChildren(...now.lots.map(l => { const b = el('button', `lot${l.good ? '' : ' ill'}${l.id === lot ? ' on' : ''}`); b.append(iconOf(look(l.power, l.good)), el('small', '', l.label)); b.onclick = () => { lot = l.id; play('tick'); paint() }; return b }))
  }
  const told = () => { lead.textContent = now.leader ? `Ведёт ${now.leader}: ${lotOf(now).label}, ${spaced(now.amount)} звёзд` : `${lotOf(now).label}. Первая ставка за тобой`; if (stars < least(now) && document.activeElement !== field) set(least(now)) }
  go.onclick = () => { const wanted = stars; set(stars); if (stars !== wanted) return toast(`Чтобы вести, нужно ${spaced(stars)}`); picked = lot; bid(lot, stars, go) }
  panel = { told, time }; paint(); set(stars); told(); openSheet(box); tick()
}
new MutationObserver(() => { if ($('sheet').hidden) panel = null }).observe($('sheet'), { attributes: true, attributeFilter: ['hidden'] })
