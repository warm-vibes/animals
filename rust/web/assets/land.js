// New land: the picture itself goes up to the whole land and back (see `opening` in the viewer), and here the name of
// whoever opened it is written over it, and all else steps aside. One who looks elsewhere on their own camera is not
// moved: they are given a button.
import { $, el, on } from './core.js'
import { play } from './sound.js'
import { view, viewer } from './view.js'

const name = el('b', 'landName'), go = $('landGo'), skip = $('landSkip'); $('labels').after(name)
let was = ''
// Whoever has once put a scene off is not taken along to the next ones: they are given the button, till they press it.
let along = true
try { along = localStorage.getItem('landOff') !== '1' } catch (_) { /* taken along, then */ }
const take = yes => { along = yes; viewer.scenes(yes); was = ''; try { localStorage.setItem('landOff', yes ? '0' : '1') } catch (_) { /* for now, then */ } }
viewer.scenes(along)
on('frame', now => {
  const land = now.land, key = land ? `${land.title}|${now.free}|${along}` : ''
  if (key !== was) {
    was = key; name.textContent = land ? land.title : ''
    const shown = !!land && !now.free && along
    document.body.classList.toggle('opening', shown); skip.hidden = !shown; go.hidden = !land || shown
  }
  if (!land) { name.hidden = true; return }
  name.hidden = !land.seen || skip.hidden
  if (!name.hidden) { name.style.opacity = land.seen; name.style.transform = `translate(${land.x / view.scale}px,${land.y / view.scale}px) translate(-50%,-50%) scale(${1.25 - land.seen * .25})` }
})
go.onclick = () => { play('tap'); take(true); viewer.land() }
skip.onclick = () => { play('tap'); take(false) }
