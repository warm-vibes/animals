// What the island asks for just now: a story of one animal and a deed that would help it, for a few minutes.
//
// `/now` tells of them as `offers`, the most pressing first, and nothing is shown while there are none:
//   { id, name, kind, line, price, expires_in, verb?, good? }
//   id          what the server knows the offer by; it is sent back to buy it
//   name, kind  the animal, and its kind by its place among `kinds`
//   line        one sentence of what is happening
//   price       in Stars;  expires_in  seconds left
//   verb        the word on the button («Накормить»); without one it is «Помочь», or «Устроить» when `good` is false
// It is bought by POST /api/invoice { init, offer: id }, answered { link } as for a power, or { error }.
import { $, burst, capital, clock, el, game, left, on, stars, tell, toast } from './core.js'
import { card, rarity, ring, sprite, write, written } from './pixel.js'
import { openSheet, shutSheet } from './sheet.js'
import { play } from './sound.js'
import { loud, loudest } from './stage.js'
import { buy, buzz } from './tg.js'

const strip = $('offer'), gone = new Set() // bought, or swept aside
let now = null, longest = 0, swept = false, open = null

const word = o => o.verb || (o.good === false ? 'Устроить' : 'Помочь')
on('state', () => {
  const { state } = game, next = (state.offers || []).find(o => !gone.has(o.id) && state.kinds[o.kind] && o.expires_in > 0) || null
  if (!next) { now = null; strip.hidden = true; loud('offer', false); return }
  const fresh = !now || now.id !== next.id
  // A new story waits till the news has been read and the auction's last seconds are over.
  if (fresh && ['news', 'hot'].includes(loudest())) { if (now) { now = null; strip.hidden = true } return }
  now = next
  if (fresh) {
    longest = Math.max(1, next.expires_in); strip.classList.toggle('ill', next.good === false)
    $('offerFace').replaceChildren(sprite(state.kinds[next.kind].art, 2))
    $('offerName').textContent = next.good === false ? next.name : `${next.name} просит о помощи`
    $('offerLine').textContent = next.line; strip.setAttribute('aria-label', `${next.name}: ${next.line}, ${stars(next.price)}`)
    strip.hidden = true; void strip.offsetWidth; strip.hidden = false; play('coin')
    loud('offer', true); setTimeout(() => loud('offer', false), 8000)
  }
  write($('offerPrice'), `${next.price}*`, { colour: 'dark', size: 2, edge: false })
  tick()
})
function tick() {
  if (!now) return
  const s = left(now.expires_in)
  if (!s) { now = null; strip.hidden = true; return }
  ring($('offerRing'), 27, s / longest, s < 15 ? '#ff6a3c' : now.good === false ? '#ff9a5c' : '#5fe08f')
}
on('second', () => {
  tick()
  if (!open || !open.box.isConnected || $('sheet').hidden) { open = null; return }
  // The one on the sheet may run out as it is read: its button says so.
  const live = game.state && (game.state.offers || []).find(o => o.id === open.id), s = live ? left(live.expires_in) : 0
  open.time.textContent = s ? `Осталось ${clock(s)}` : 'Время вышло. Впереди новые истории'; if (!s) open.go.disabled = true
})

// A push to the left puts the strip away; the next story brings it back.
let from = null
strip.onpointerdown = e => { from = e.clientX; swept = false }
strip.onpointermove = e => { if (from === null) return; const dx = Math.min(0, e.clientX - from); strip.style.transform = dx < -6 ? `translateX(${dx}px)` : ''; if (dx < -70) { swept = true; from = null; strip.style.transform = ''; strip.hidden = true; if (now) gone.add(now.id); now = null } }
strip.onpointerup = strip.onpointercancel = strip.onpointerleave = () => { from = null; strip.style.transform = '' }
strip.onclick = () => { if (now && !swept) show(now) }

function show(o) {
  play('tap'); buzz()
  const { state } = game, good = o.good !== false, box = el('div', 'story'), face = el('div', 'big'), go = el('button', `b3 wide ${good ? 'jd' : 'em cx'}`), time = el('small', 'fine')
  box.append(face, el('p', '', capital(o.line)), go, time)
  const price = el('span', 'price'); price.append(written(`${o.price}*`, { colour: 'gold', size: 2 })); go.append(el('b', '', word(o)), price)
  openSheet(box, `${o.name}, ${state.kinds[o.kind].one}`, good ? 'good' : 'ill')
  card(face, { good, rank: rarity(o.price), name: o.name, price: o.price, art: state.kinds[o.kind].art, season: state.season })
  time.textContent = `Осталось ${clock(left(o.expires_in))}`; open = { id: o.id, box, go, time }
  go.onclick = async () => {
    go.disabled = true; play('charge')
    const paid = await buy('invoice', { offer: o.id }, `o_${o.id}`)
    go.disabled = false; if (!paid) return
    gone.add(o.id); if (now && now.id === o.id) { now = null; strip.hidden = true }
    burst(face, good, 18); play(good ? 'good' : 'bad'); buzz('ok'); shutSheet(); tell('home'); toast(`Принято. Смотри на остров: ${o.name}`)
  }
}
