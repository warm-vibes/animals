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
import { $, burst, clock, el, game, left, on, pop, shake, stars, toast } from './core.js'
import { expect, forget } from './impact.js'
import { card, dress, enliven, look, rarity, write, written } from './pixel.js'
import { openSheet, shutSheet } from './sheet.js'
import { play } from './sound.js'
import { loud } from './stage.js'
import { buy, buzz } from './tg.js'

const bar = $('auction')
let now = null, longest = 1, mine = null, panel = null, picked = null

const lotOf = a => a.lots.find(l => l.id === a.lot) || a.lots[0]
const least = a => Math.max(1, a.next || a.amount + 1)

on('state', () => {
  const a = game.state.auction, was = now
  if (!a || !a.lots || !a.lots.length || a.ends_in <= 0) { now = null; bar.hidden = true; document.body.classList.remove('bidding'); loud('hot', false); if (panel) { panel = null; shutSheet() } return }
  now = a
  const lot = lotOf(a)
  if (!was || was.id !== a.id) { longest = a.ends_in; mine = null; picked = null }
  longest = Math.max(longest, a.ends_in)
  if (was && was.id === a.id && was.amount !== a.amount) pop($('bidNow'), 1.25)
  bar.hidden = false; document.body.classList.add('bidding'); bar.classList.toggle('ill', !lot.good)
  dress($('bidIcon'), look(lot.power, lot.good))
  $('bidLot').textContent = lot.label; $('bidWho').textContent = a.leader || 'Ставок ещё нет'
  write($('bidNow'), a.amount ? `${a.amount}*` : '', { colour: 'gold', size: 1.5 })
  write($('bidNext'), `${least(a)}*`, { colour: 'dark', size: 1.5, edge: false }); write($('bidVerb'), a.leader ? 'Перебить' : 'Начать', { colour: 'dark', size: 1.5, edge: false })
  // `/now` is the same for everyone, so who was outbid is known by the page that made the bid.
  if (mine && mine.id === a.id && a.amount > mine.stars) {
    toast(`${a.leader || 'Кто-то'} перебивает: ${stars(a.amount)}. Твои звёзды возвращаются`); play('no'); buzz('bad'); shake(bar); if (mine.power) forget(mine.power); mine = null
  }
  if (panel) panel.told()
  tick()
})
function tick() {
  if (!now) return
  const s = left(now.ends_in), hot = s <= 10
  bar.classList.toggle('hot', hot); loud('hot', hot && s > 0); $('bidFill').style.transform = `scaleX(${Math.min(1, s / longest)})`
  write($('bidClock'), clock(s), { size: 1.5, colour: hot ? 'red' : 'ink' })
  if (panel) panel.time.textContent = s ? `Осталось ${clock(s)}` : 'Ставки приняты'
}
on('second', tick)

async function bid(lot, sum, button) {
  const { id, lots } = now, wanted = lots.find(l => l.id === lot)
  button.disabled = true; play('charge'); buzz()
  const paid = await buy('bid', { auction: id, lot, stars: sum }, `b_${id}`)
  button.disabled = false; if (!paid) return
  mine = { id, stars: sum, power: wanted && wanted.power }; if (mine.power) expect(mine.power, left(now ? now.ends_in : 0) + 180)
  burst(button, true); play('good'); buzz('ok'); shutSheet(); toast(`Твоя ставка: ${stars(sum)}`)
}
// The button on the bar takes the lead at once for what the viewer has chosen in this auction. While there is a choice
// and they have not made it, it asks: nobody is to pay for the very thing they would undo.
$('bidRaise').onclick = () => { if (!now) return; const lot = now.lots.length > 1 ? picked : now.lots[0].id; if (lot === null) show(); else bid(lot, least(now), $('bidRaise')) }
$('bidOpen').onclick = () => { if (now) show() }

function show() {
  play('tap'); buzz()
  let lot = picked === null ? lotOf(now).id : picked, sum = least(now), typing = false
  const box = el('div', 'bids'), stand = el('div', 'stand'), lead = el('p'), row = el('div', 'amount'), number = el('button', 'sum'), digits = el('canvas', 'pt'), field = el('input')
  const chips = el('div', 'chips'), go = el('button', 'b3 wide'), price = el('span', 'price'), time = el('b', 'left')
  box.append(stand, time, lead, row, chips, go, el('small', 'fine', 'Победит самая большая ставка. Остальным звёзды вернутся'))
  const button = (words, name, act) => { const b = el('button', 'b3 chip'); b.append(el('b', '', words)); b.setAttribute('aria-label', name); b.onclick = () => { play('tick'); buzz('pick'); act() }; return b }
  // The sum is drawn large; the keyboard comes up only for one who taps the number itself.
  field.type = 'number'; field.inputMode = 'numeric'; field.hidden = true; field.setAttribute('aria-label', 'Своя ставка в звёздах')
  number.append(digits); number.onclick = () => { typing = true; number.hidden = true; field.hidden = false; field.value = sum; field.focus(); field.select() }
  row.append(button('−', 'Меньше', () => set(sum - 5)), number, field, button('+', 'Больше', () => set(sum + 5)))
  chips.append(...[10, 50, 100].map(n => button(`+${n}`, `Прибавить ${n}`, () => set(Math.max(sum, least(now)) + n))), button('×2', 'Вдвое больше', () => set(sum * 2)))
  go.append(el('b', '', 'Поставить'), price)
  const label = () => {
    write(digits, `${sum}*`, { colour: 'gold', size: 4 }); number.setAttribute('aria-label', `${stars(sum)}. Ввести свою ставку`)
    price.replaceChildren(written(`${sum}*`, { colour: 'gold', size: 2 }))
  }
  const set = n => { const was = sum; sum = Math.min(10000, Math.max(least(now), Math.round(n) || 0)); if (typing) field.value = sum; label(); if (sum !== was) pop(digits, 1.12) }
  // What is typed is let stand while it is typed, and is put right when the field is left or the bid is made.
  field.oninput = () => { sum = Math.round(+field.value) || 0; label() }
  // Leaving the field may be the very touch that presses «Поставить»: a sum put up for them then is shown and not sold.
  let raised = 0
  field.onblur = () => { if (+field.value < least(now)) { raised = performance.now(); toast(`Чтобы вести, нужно ${stars(least(now))}`) } set(+field.value); typing = false; field.hidden = true; number.hidden = false }
  // Each thing that may be bid on is its card on a stone; the chosen one is lit and steps forward.
  const paint = () => {
    const alone = now.lots.length < 2
    stand.replaceChildren(...now.lots.map(l => {
      const place = el('div', `lot${l.good ? '' : ' ill'}${l.id === lot ? ' on' : ''}${alone ? ' big' : ''}`), face = el('button')
      place.append(face); face.onclick = () => { if (l.id === lot) return pop(place, 1.05); lot = l.id; play('tick'); buzz('pick'); paint() }; return place
    }))
    now.lots.forEach((l, n) => {
      const face = stand.children[n].firstChild
      card(face, { good: l.good, rank: rarity(Math.max(now.amount, least(now))), name: l.label, icon: look(l.power, l.good) }); face.setAttribute('aria-label', l.label); face.setAttribute('aria-pressed', l.id === lot)
      if (l.id === lot) { enliven(face); go.className = `b3 wide ${l.good ? 'jd' : 'em cx'}` }
    })
  }
  const told = () => {
    lead.textContent = now.leader ? `Ведёт ${now.leader}: ${lotOf(now).label}, ${stars(now.amount)}` : 'Ставок ещё нет. Первая за тобой'
    if (sum < least(now) && !typing) set(least(now))
  }
  go.onclick = () => { if (performance.now() - raised < 500) return; const wanted = sum; set(sum); if (sum !== wanted) return toast(`Чтобы вести, нужно ${stars(sum)}`); picked = lot; bid(lot, sum, go) }
  panel = { told, time }; label(); told(); openSheet(box, 'Торг: чья сила сработает'); paint(); tick()
}
new MutationObserver(() => { if ($('sheet').hidden) panel = null }).observe($('sheet'), { attributes: true, attributeFilter: ['hidden'] })
