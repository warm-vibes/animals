// The page about the viewer. The world, its pictures and its music are the Rust in island_web (WASM); the page
// fetches the feed for it, puts its frames on the canvas, plays its sound, and is the game's buttons.
//
//   core.js     what the parts share, and how they hear of what happens      view.js    the viewer and its frames
//   feed.js     the numbers and the world, as they come                      camera.js  fingers, the map, the flight home
//   sound.js    the music and the buttons' sounds                            tg.js      who the viewer is, and paying
//   pixel.js    letters, icons and cards, dot by dot                         sheet.js   what opens over the island
//   hud.js      the top, the news, the vote                                  deck.js    СПАСИ and СОЖГИ, the cards
//   animal.js   an animal's card, and one's own                              admin.js   the stream's addresses
//   offers.js, auction.js, patrons.js   each says at its top what the server is to tell for it to appear
import './hud.js'
import './deck.js'
import './camera.js'
import './offers.js'
import './auction.js'
import './patrons.js'
import './admin.js'
import { startFeed } from './feed.js'
import { startSound } from './sound.js'
import { readMe, tg } from './tg.js'
import { start } from './view.js'

const SEA = '#1f3d63'
if (tg) {
  tg.ready(); tg.expand(); try { tg.disableVerticalSwipes(); tg.setHeaderColor(SEA); tg.setBackgroundColor(SEA) } catch (e) { /* an older Telegram */ }
  readMe()
}
// A phone shows a button pressed only on a page that listens for touches.
document.addEventListener('touchstart', () => {}, { passive: true })
startSound(); startFeed(); start()
