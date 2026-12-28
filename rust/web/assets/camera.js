// The viewer's own camera. A drag moves it, a pinch or the wheel draws it nearer, a tap picks an animal; the map,
// and the way back to the world's own camera.
import { $, on, pause, toast } from './core.js'
import { showAnimal, hideAnimal } from './animal.js'
import { post } from './tg.js'
import { canvas, view, viewer } from './view.js'

const fingers = new Map(); let moved = 0, spread = 0
canvas.addEventListener('pointerdown', e => { fingers.set(e.pointerId, [e.clientX, e.clientY]); if (fingers.size === 1) moved = 0; spread = 0; canvas.setPointerCapture(e.pointerId) })
canvas.addEventListener('pointermove', e => {
  const was = fingers.get(e.pointerId); if (!was) return
  fingers.set(e.pointerId, [e.clientX, e.clientY])
  const scale = view.scale
  if (fingers.size === 2) { const [a, b] = [...fingers.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1])
    if (spread) viewer.roam(0, 0, d / spread, (a[0] + b[0]) / 2 * scale, (a[1] + b[1]) / 2 * scale); spread = d; moved = 99; return }
  const dx = e.clientX - was[0], dy = e.clientY - was[1]; moved += Math.abs(dx) + Math.abs(dy)
  if (moved > 8) viewer.roam(dx * scale, dy * scale, 1, 0, 0)
})
const lift = e => { fingers.delete(e.pointerId); if (moved <= 8 && e.type === 'pointerup') tap(e) }
canvas.addEventListener('pointerup', lift); canvas.addEventListener('pointercancel', lift)
canvas.addEventListener('wheel', e => { e.preventDefault(); viewer.roam(0, 0, e.deltaY < 0 ? 1.12 : .89, e.clientX * view.scale, e.clientY * view.scale) }, { passive: false })

const home = () => { viewer.follow(); fill() }
$('back').onclick = home
// What a viewer has paid for happens where the live camera looks.
on('home', home)
$('map').onclick = () => { viewer.map() }

let tapped = 0
function tap(e) {
  const twice = performance.now() - tapped < 320, x = e.clientX * view.scale, y = e.clientY * view.scale; tapped = performance.now()
  // From far off a tap flies down to a herd; twice in one place draws the world nearer.
  if (viewer.descend(x, y)) return fill()
  if (twice) { hideAnimal(); viewer.nearer(x, y); return fill() }
  // Something hidden may be there: the server says what, and whether this viewer is the first to find it.
  const secret = viewer.secret(x, y)
  if (secret) post('find', JSON.parse(secret)).then(r => { if (r.ok) toast(r.text) })
  const found = viewer.tap(x, y)
  if (found) showAnimal(JSON.parse(found), e.clientX, e.clientY); else hideAnimal()
}

// A camera that has moved lacks the animals of where it now is, and one that has just set out those of where it
// is bound: they are fetched for the stretches already laid, a dozen at a time with a breath between, for the
// server is a small one, till nothing is lacking or what is lacking does not come.
let filling = false
export async function fill() {
  if (filling) return
  filling = true
  for (let lacks = viewer.missing(), before = ''; lacks && lacks !== before; before = lacks, lacks = viewer.missing()) {
    await Promise.all(lacks.split(' ').map(async word => {
      const [n, name] = word.split('/'), [x, y] = name.split('_').map(Number); let body = ''
      try { const r = await fetch(`/live/${n}/${name}.json`); if (r.ok) body = await r.text() } catch (_) {}
      viewer.late(+n, x, y, body)
    }))
    await pause(100)
  }
  filling = false
}
setInterval(fill, 350)
