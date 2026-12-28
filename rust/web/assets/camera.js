// The viewer's own camera. A drag moves it, a pinch or the wheel draws it nearer, a tap picks an animal; the map,
// the way back to the world's own camera, and the flight to one's own animal.
import { $, game, on, pause, tell, toast } from './core.js'
import { showAnimal, hideAnimal } from './animal.js'
import { post } from './tg.js'
import { canvas, view, viewer } from './view.js'

const fingers = new Map(); let moved = 0, spread = 0
canvas.addEventListener('pointerdown', e => { sought = null; fingers.set(e.pointerId, [e.clientX, e.clientY]); if (fingers.size === 1) moved = 0; spread = 0; canvas.setPointerCapture(e.pointerId) })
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
canvas.addEventListener('wheel', e => { e.preventDefault(); sought = null; if (!e.ctrlKey) unwatch(); viewer.roam(0, 0, nearer(e), e.clientX * view.scale, e.clientY * view.scale) }, { passive: false })

const home = () => { sought = null; unwatch(); viewer.follow(); fill() }
$('back').onclick = home
// What a viewer has paid for happens where the live camera looks.
on('home', home)
$('map').onclick = () => { sought = null; unwatch(); viewer.map() }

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
async function fill() {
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
  watched = { id: a.id, name: a.name, lost: 0 }; sought = null; tell('watched', a.id)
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

// ---------------------------------------------------------------- to one's own animal
// Its name stands over it wherever it is on the screen, so a camera that sees the name glides to it and goes along
// with it for a while. From elsewhere it first goes up to the map and down to where the server says the animal is
// (`at` of the animal and `land`, the box of the open land, both in the world's units). Any touch gives it up.
let sought = null
on('fly', animal => {
  unwatch()
  sought = { animal, till: performance.now() + 14000, mapped: 0, down: false }
  if (seen(shownLast)) return
  viewer.map(); sought.mapped = performance.now()
  if (!animal.at || !(game.state && game.state.land)) toast(`${animal.name} далеко отсюда. Спустись к стаду: имя горит золотом`)
})
let shownLast = null
const seen = now => sought && now && now.labels.find(l => l.ward && l.name === sought.animal.name && (!game.me.name || l.ward === game.me.name))
on('frame', now => {
  shownLast = now
  const t = performance.now(), dt = Math.min(.1, (t - lastT) / 1000); lastT = t
  if (watched) goAlong(dt)
  if (!sought) return
  if (performance.now() > sought.till) { sought = null; return }
  const label = seen(now)
  if (label) {
    const dx = canvas.width / 2 - label.x, dy = canvas.height * .42 - label.y
    viewer.roam(dx * .1, dy * .1, 1, 0, 0)
    if (now.scale > 1) viewer.roam(0, 0, 1.03, label.x, label.y)
    return
  }
  // The flight up takes nine tenths of a second, and only then is the map where it is reckoned to be.
  if (sought.mapped && !sought.down && performance.now() - sought.mapped > 1100) {
    sought.down = true
    const to = onMap(sought.animal.at, game.state && game.state.land)
    if (to) { viewer.descend(...to); fill() }
  }
})
/** Where on the screen a place of the world is when the whole land is seen: the reckoning of `Viewer::map`. */
function onMap(at, land) {
  if (!at || !land) return null
  const [x0, y0, x1, y1] = land, w = canvas.width, h = canvas.height, across = w > h ? 1600 : 780
  const zoom = Math.min(.2, Math.max(.012, Math.min(across / ((x1 - x0) * 1.12), across * h / (w * (y1 - y0) * 1.12)))), k = w / across * zoom
  return [w / 2 + (at[0] - (x0 + x1) / 2) * k, h * .47 + (at[1] - (y0 + y1) / 2) * k]
}
