// Come by a link that carried an act: its card is opened, or a sheet with the one button that does it. Never done by the
// link alone: anyone can make a link and spread it, and the one animal a viewer cares for is theirs to choose.
import { $, el, game, tell, toast } from './core.js'
import { readNow } from './feed.js'
import { cheer } from './hud.js'
import { openDeck } from './deck.js'
import { friends, hall } from './people.js'
import { openSheet, shutSheet } from './sheet.js'
import { visit } from './visit.js'

/** `what` is the wish as `wanted` gives it: 'p' a power and a kind, 'c' a kind to cheer on, 'a' a world and its
 *  animal, 'e' a world and one of its news. */
export async function arrive([what, a, b]) {
  if (!what) return
  if (!game.state) await readNow()
  const { state } = game; if (!state) return
  if (what === 'p') { tell('power', a, b === undefined ? -1 : +b); if (![...(state.deck || []), ...state.menu].some(it => it.id === a)) openDeck(true) }
  else if (what === 'shop' || what === 'o' || what === 'b') openDeck(true)
  else if (what === 'friends') friends()
  else if (what === 'hall' || what === 'board') hall()
  else if (what === 'me') $('ward').hidden ? toast('Коснись любого зверя и возьми его под опеку') : $('ward').click()
  // The chase, the vote and new land are what the live camera and the foot of the screen show by themselves.
  else if (what === 'bout' || what === 'vote' || what === 'land') { tell('home'); if (what === 'bout' && !document.body.classList.contains('bout')) toast('Эта погоня кончилась, скоро новая') }
  else if (what === 'c' && state.kinds[a]) propose('Болеть', `${state.kinds[a].many} ждут твоей поддержки. Это бесплатно`, () => cheer(+a))
  // To the thing itself: an animal, whose card offers care for it, or one of the news.
  else if (what === 'a') visit({ world: +a, who: +b })
  else if (what === 'e') { const r = await fetch(`/api/event/${+b}`).catch(() => null); if (r && r.ok) visit(await r.json()); else toast('Это уже стало прошлым') }
}
function propose(word, text, act) {
  const box = el('div', 'story'), go = el('button', 'b3 jd wide')
  go.append(el('b', '', word)); go.onclick = () => { shutSheet(); act() }
  box.append(el('p', '', text), go); openSheet(box, word, 'good')
}
