// New land: the picture itself goes up to the whole land and back (see `opening` in the viewer), and here the name of
// whoever opened it is written over it, and all else steps aside. One who looks elsewhere on their own camera is not
// moved: they are given a button.
import { $, el, on } from './core.js'
import { play } from './sound.js'
import { view, viewer } from './view.js'

const name = el('b', 'landName'), go = $('landGo'); $('labels').after(name)
let was = ''
on('frame', now => {
  const land = now.land, key = land ? `${land.title}|${now.free}` : ''
  if (key !== was) {
    was = key; name.textContent = land ? land.title : ''
    document.body.classList.toggle('opening', !!land && !now.free); go.hidden = !(land && now.free)
  }
  if (!land) { name.hidden = true; return }
  name.hidden = !land.seen
  if (land.seen) { name.style.opacity = land.seen; name.style.transform = `translate(${land.x / view.scale}px,${land.y / view.scale}px) translate(-50%,-50%) scale(${1.25 - land.seen * .25})` }
})
go.onclick = () => { play('tap'); viewer.land() }
