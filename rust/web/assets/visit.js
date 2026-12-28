// To where it happened. Every line of news, every word of danger, every entry of the chronicle leads the viewer's own
// camera to the thing itself, live: with the animal it was about while it lives, and else to where it fell or burnt. There
// a ring marks the spot, the line is said again, and one fitting act is offered. «В эфир» brings the common camera back.
import { $, el, game, move, on, tell, toast } from './core.js'
import { hideAnimal, showAnimal } from './animal.js'
import { fill } from './camera.js'
import { play } from './sound.js'
import { shutSheet } from './sheet.js'
import { post, tg } from './tg.js'
import { viewer } from './view.js'

// Nowhere can be gone to before the first picture is there.
const drawn = new Promise(then => { let once = false; on('frame', () => { if (!once) { once = true; then() } }) })
let going = 0

/** Whether a line leads anywhere. */
export const leads = spot => !!spot && !!(spot.place || spot.who)

/** Goes to `spot`: { text, tone, place, who, n, world }, all of them optional but one of `place` and `who`. */
export async function visit(spot) {
  const turn = ++going; play('tap'); shutSheet(); hideAnimal(); clear(); tell('visit')
  await drawn
  if (spot.world && game.state && spot.world !== game.state.number) return toast('Это было на прошлом острове')
  let life = null
  if (spot.who) try { const r = await fetch(`/api/life/${spot.who}`); if (r.ok) life = await r.json() } catch (_) { /* its place, then */ }
  if (turn !== going) return
  const alive = !!life && life.alive, at = life && life.at || spot.place
  if (!at) return toast(spot.text || 'След потерян')
  if (!viewer.go(at[0], at[1], alive ? spot.who : 0)) return toast('Этой земли уже нет')
  fill()
  if (spot.n && tg) post('look', { n: spot.n })
  setTimeout(() => { if (turn === going) arrived(spot, life, alive) }, 1050)
}

function arrived(spot, life, alive) {
  const x = innerWidth / 2, y = innerHeight * .47, about = `translate(${x}px,${y}px)`
  for (let n = 0; n < 2; n++) {
    const ring = el('i', 'ping'); $('fx').append(ring)
    const spread = move(ring, [{ transform: `${about} scale(2.4)`, opacity: 0 }, { transform: `${about} scale(1)`, opacity: 1, offset: .4 }, { transform: `${about} scale(1.6)`, opacity: 0 }], { duration: 900, delay: n * 500, fill: 'backwards' })
    if (spread) spread.onfinish = () => ring.remove(); else ring.remove()
  }
  const { state } = game
  if (alive && state) {
    if (spot.text) toast(spot.text)
    // Its card has all that may be done for it: care for it, or a gift.
    return showAnimal({ id: life.id, name: life.name, kind: state.kinds[life.kind].one, ward: life.keeper, line: life.generation }, x, y)
  }
  const ill = ['bad', 'hell', 'loss'].includes(spot.tone), [word, id, kind] = life ? ['Выводок', 'litter', life.kind] : ill ? ['Ливень', 'rain', -1] : ['Трава', 'bloom', -1]
  offer(spot.text || (life ? life.lines[0] : 'Здесь это и было'), word, () => tell('power', id, kind))
}

const clear = () => { for (const old of document.querySelectorAll('.asks')) old.remove() }
/** One act, offered over the picture for a while; a new one takes the place of the last. */
export function offer(text, word, act) {
  clear()
  const card = el('div', 'asks'), yes = el('button', '', word), no = el('button', 'no', 'Потом')
  no.onclick = () => card.remove(); yes.onclick = () => { card.remove(); act() }
  card.append(el('div', '', text), yes, no); document.body.append(card); setTimeout(() => card.remove(), 20000)
}

on('fly', animal => visit({ who: animal.id, place: animal.at }))
on('home', () => { going++ })
