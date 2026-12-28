// The picture: the viewer (the Rust in island_web, as WASM), the game's sheets it draws with, and each frame put on
// the canvas, with the names of animals over it. What a frame has to tell goes to the other parts by `tell`.
import init, { Viewer } from './island_web.js'
import { $, game, pause, tell } from './core.js'
import { blank, sheet } from './pixel.js'

export const canvas = $('world')
const g = canvas.getContext('2d', { alpha: false })

// The pictures are asked for while the browser still compiles the viewer, and the feed waits for none of them:
// until the last is in, the viewer draws nothing.
const ANIMALS = ['herbivore', 'predator', 'wolf', 'hare', 'scavenger']
const ART = [...ANIMALS.map(k => `${k}_atlas`), ...ANIMALS.map(k => `${k}_carcass_atlas`), 'shadow', 'props_atlas']
const pictures = ART.map(async name => {
  let picture = ANIMALS.includes(name.slice(0, -6)) ? sheet(name.slice(0, -6)) : null
  for (;;) try {
    if (!picture) { picture = new Image(); picture.src = `/art/${name}.png` }
    await picture.decode(); break
  } catch (_) { await pause(1500); if (picture) { picture.src = ''; picture.src = `/art/${name}.png` } }
  const c = blank(picture.naturalWidth, picture.naturalHeight), x = c.getContext('2d'); x.drawImage(picture, 0, 0)
  return [name, c.width, c.height, x.getImageData(0, 0, c.width, c.height).data]
})
const wasm = await init()
export const viewer = new Viewer()
for (const picture of pictures) picture.then(all => viewer.picture(...all))

// Drawn at up to twice the page's pixels, less on a device that cannot keep up.
export const view = { scale: Math.min(2, window.devicePixelRatio || 1) }
let last = performance.now(), slow = 0, frames = 0, room = 3
const labels = []
function size() { canvas.width = Math.round(innerWidth * view.scale); canvas.height = Math.round(innerHeight * view.scale); viewer.resize(canvas.width, canvas.height) }
addEventListener('resize', size); size()

/** The page was asleep: the time it slept is not drawn. */
export const wakeUp = () => { last = performance.now() }

function draw(t) {
  requestAnimationFrame(draw)
  const dt = Math.min(.1, (t - last) / 1000); last = t
  const begun = performance.now(), painted = viewer.paint(Math.floor(room)), painting = performance.now() - begun
  const told = viewer.draw(dt, game.state && game.state.live === false ? .3 : 1)
  if (!told) return
  const bytes = new Uint8ClampedArray(wasm.memory.buffer, viewer.pixels(), viewer.pixels_len())
  g.putImageData(new ImageData(bytes, canvas.width, canvas.height), 0, 0)
  const cost = performance.now() - begun
  slow = slow * .95 + (cost - painting) * .05
  // The ground new to the view is painted a few tiles a frame, `room` of them, and that is timed apart: more each time
  // it took little or the frame was still quick, fewer when it was the painting that held the frame up, and never under
  // three. So a fast phone fills a wide view at once, and one slow for another reason still fills it.
  if (cost > 12 && painting > 4) room = Math.max(3, room * .7)
  else if (painted >= Math.floor(room) && (painting < 4 || cost < 10)) room = Math.min(12, room + 1)
  if (++frames % 120 === 0 && slow > 13 && view.scale > 1) { view.scale = Math.max(1, view.scale - .5); size() }
  const now = JSON.parse(told)
  name(now.labels)
  for (const [kind, text, extra, place, who, n] of now.said) { const spot = { text, tone: extra, place, who, n }; if (kind === 'cap') tell('caption', text, +extra); else if (kind === 'log') tell('log', text, extra, spot); else tell('news', text, extra, kind === 'line', spot) }
  tell('frame', now)
}
function name(list) {
  while (labels.length < list.length) { const s = document.createElement('span'); $('labels').append(s); labels.push(s) }
  labels.forEach((s, i) => {
    const l = list[i]; if (s.hidden !== !l) s.hidden = !l
    if (!l) return
    s.style.transform = `translate(${l.x / view.scale}px,${l.y / view.scale - 4}px) translate(-50%,-100%)`; s.className = l.ward ? 'ward' : ''
    const over = l.ward || l.sign, key = `${l.name}|${over}`
    if (s.dataset.t !== key) { s.dataset.t = key; s.textContent = l.name; if (over) { const w = document.createElement('small'); w.textContent = over; s.prepend(w) } }
  })
}
export const start = () => requestAnimationFrame(draw)
