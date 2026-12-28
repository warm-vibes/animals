// The page about the viewer. The world, its pictures and its music are the Rust in island_web (WASM); the page
// fetches the feed for it, puts its frames on the canvas, plays its sound, and is the game's buttons.
//
//   core.js     what the parts share, and how they hear of what happens      view.js    the viewer and its frames
//   feed.js     the numbers and the world, as they come                      camera.js  fingers, the map, the flight home
//   sound.js    the music and the buttons' sounds                            tg.js      who the viewer is, and paying
//   pixel.js    letters, icons and cards, dot by dot                         sheet.js   what opens over the island
//   hud.js      the top, the news, the vote                                  deck.js    СПАСИ and СОЖГИ, the cards
//   stage.js    which one thing may call for the eye                         impact.js  how a power strikes the screen
//   animal.js   an animal's card, and one's own                              admin.js   the stream's addresses
//   door.js     from the plain page into Telegram                            arrive.js  what a link was carrying
//   ton.js      paying in TON, on the plain page only                        letters.js the evening letters
//   bout.js     the rope everyone pulls for an animal's life
//   visit.js    to where a line of news happened
//   land.js     new land as it is shown
//   desk.js     the admins' prices, chat, channel and transfers
//   offers.js, auction.js, patrons.js   each says at its top what the server is to tell for it to appear
import './hud.js'
import './bout.js'
import './land.js'
import './deck.js'
import './camera.js'
import './offers.js'
import './auction.js'
import './patrons.js'
import './admin.js'
import { arrive } from './arrive.js'
import { wanted } from './door.js'
import { readNow, startFeed } from './feed.js'
import { startLetters } from './letters.js'
import { startSound } from './sound.js'
import { post, readMe, tg } from './tg.js'
import { resumeTon, takesTon } from './ton.js'
import { game, toast } from './core.js'
import { start } from './view.js'

// The link that opened the island may carry a wish; and what the viewer's own animal lives through is asked after now
// and then, with a word whether the bot may write of it, at a strong moment and never as the page opens.
readMe().then(me => { if (!tg) return; arrive(wanted(tg)); if (!me.error) startLetters(tg, post, toast, !!(me.letters && me.letters.ask)) })
if (!tg) resumeTon(toast)
// The video's code for those who pay in TON leads here.
if (location.hash === '#ton') readNow().then(() => { if (!tg && takesTon(game.state)) toast('Выбери силу внизу и нажми «Криптой»') })
// A phone shows a button pressed only on a page that listens for touches.
document.addEventListener('touchstart', () => {}, { passive: true })
startSound(); startFeed(); start()
