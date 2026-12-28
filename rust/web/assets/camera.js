// The viewer's own camera. A drag moves it, a pinch or the wheel draws it nearer, a tap picks an animal; the map,
// and the way back to the world's own camera.
import { $, on, pause, tell, toast } from './core.js'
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
  // A drag of one finger gives up the animal gone along with; a pinch does not.
  if (moved > 8) { if (fingers.size === 1) unwatch(); viewer.roam(dx * scale, dy * scale, 1, 0, 0) }
})
const lift = e => { fingers.delete(e.pointerId); if (moved <= 8 && e.type === 'pointerup') tap(e) }
canvas.addEventListener('pointerup', lift); canvas.addEventListener('pointercancel', lift)
// A swipe of two fingers on a touchpad sends far more of the wheel than a pinch for the same way of the hand, so it is
// taken by a quarter of a mouse's notch.
const SWIPE = Math.log(1.12) / 200
// The browser does not say what sent the wheel: a mouse's notch comes in lines or in even steps, a touchpad's swipe in
// many small uneven ones, and what the first of them seemed holds while they keep coming.
let pad = false, padAt = -Infinity
function touchpad(e, mode) {
  if (e.timeStamp - padAt >= 400) {
    const y = e.deltaY
    pad = mode !== 0 ? false : y % 4.000244140625 === 0 ? false : e.deltaX !== 0 || y % 1 !== 0 || Math.abs(y) < 50
  }
  padAt = e.timeStamp
  return pad
}
// A pinch on a touchpad comes as the wheel with ctrl held and small steps, so the camera draws nearer by how far the hand went, not by how many signs it sent.
function nearer(e) {
  const mode = e.deltaMode, px = e.deltaY * (mode === 1 ? 16 : mode === 2 ? innerHeight : 1), k = e.ctrlKey ? .005 : touchpad(e, mode) ? SWIPE : Math.log(1.12) / 50
  return Math.min(1.12, Math.max(.89, Math.exp(-px * k)))
}
canvas.addEventListener('wheel', e => { e.preventDefault(); if (!e.ctrlKey) unwatch(); viewer.roam(0, 0, nearer(e), e.clientX * view.scale, e.clientY * view.scale) }, { passive: false })

const home = () => { unwatch(); viewer.follow(); fill() }
$('back').onclick = home
// What a viewer has paid for happens where the live camera looks.
on('home', home)
$('map').onclick = () => { unwatch(); viewer.map() }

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

// ---------------------------------------------------------------- along with any animal
// Asked from its card, the camera keeps that animal in the middle, softly and as near as it is, for as long as the
// viewer likes: a drag, the wheel, the map, the way back, its card shut or the animal lost from sight gives it up.
let watched = null, lastT = performance.now()
function unwatch() { if (!watched) return; watched = null; tell('watched', 0) }
on('watch', a => {
  if (watched && watched.id === a.id) return unwatch()
  watched = { id: a.id, name: a.name, lost: 0 }; tell('watched', a.id)
})
on('unwatch', unwatch)
/** One frame of going along: the map waits, an animal not on the screen for a second and a half is given up. */
function goAlong(dt) {
  const s = viewer.spot(watched.id)
  if (s === 'far') { watched.lost = 0; return }
  if (!s) {
    if (!watched.lost) watched.lost = performance.now()
    else if (performance.now() - watched.lost > 1500) { const { name } = watched; unwatch(); toast(`${name} пропал из виду`) }
    return
  }
  watched.lost = 0
  const [x, y] = JSON.parse(s), a = 1 - Math.exp(-7 * dt)
  viewer.roam((canvas.width / 2 - x) * a, (canvas.height * .42 - y) * a, 1, 0, 0)
}

on('frame', () => { const t = performance.now(), dt = Math.min(.1, (t - lastT) / 1000); lastT = t; if (watched) goAlong(dt) })
