// How a power strikes the screen: a flash, a sound of its own, what falls or rises before the island, and for fire and
// the meteor a blow that shakes the picture. The island itself is changed by the server; this is only the thunder.
import { $, burst, calm, el, game, move, on, pop } from './core.js'
import { iconOf, look, rankOf } from './pixel.js'
import { play } from './sound.js'

// What this page's viewer has paid for and the news has not told of yet. Their name alone would not do: two viewers
// may have the same one.
const awaited = []
export const expect = (id, seconds = 180, it = null) => { awaited.push({ id, it, till: performance.now() + seconds * 1000 }) }
export const forget = id => { const n = awaited.findIndex(one => one.id === id); if (n >= 0) awaited.splice(n, 1) }

/** The power a line of news tells of, «<who>: <power>» or «<who>: <power> — <kind>», and whether it is the viewer's
 *  own: { it, mine }, or null for other news. */
export function castOf(text) {
  const { state, me } = game, at = text.lastIndexOf(': '); if (!state || at < 0) return null
  const said = text.slice(at + 2).split(' — ')[0], it = [...state.menu, ...(state.deck || []), ...awaited.map(one => one.it)].find(one => one && one.label === said); if (!it) return null
  const now = performance.now(), n = awaited.findIndex(one => one.id === it.id && one.till > now), mine = n >= 0 && !!me.name && text.slice(0, at) === me.name
  if (mine) awaited.splice(n, 1)
  return { it, mine }
}

// `light` is the flash, `dots` the colours of what flies and `way` how it does, `blow` how hard the picture shakes.
const STRIKES = {
  rain: { light: '#9fd0ff', dots: ['#bfe0ff', '#6fb2ff', '#e4f6ff'], way: 'fall', wide: 2, long: 18, time: 620 },
  bloom: { light: '#c8ff9a', dots: ['#ff9fbd', '#fff3a0', '#8ff0aa'], way: 'rise', wide: 7, long: 7, time: 1700 },
  heal: { light: '#ffd9e4', dots: ['#ff9fbd', '#ffffff', '#ffd34d'], way: 'rise', wide: 6, long: 6, time: 1500 },
  litter: { light: '#fff0c0', dots: ['#ffd34d', '#ff9fbd', '#fff3d6'], way: 'rise', wide: 7, long: 7, time: 1500 },
  ark: { light: '#bfe6ff', dots: ['#3fa7ff', '#9be8ff', '#ffffff'], way: 'rise', wide: 8, long: 4, time: 1500 },
  land: { light: '#ffffff', dots: ['#ffffff', '#dfeef8'], way: 'part', wide: 90, long: 22, time: 1500 },
  drought: { light: '#ffab3c', dots: ['#ffd97a', '#f07a1c'], way: 'rise', wide: 3, long: 12, time: 2100 },
  frost: { light: '#cfeaff', dots: ['#ffffff', '#c6e2fb'], way: 'fall', wide: 6, long: 6, time: 2100 },
  plague: { light: '#8fae3a', dots: ['#b8f06a', '#5f7a34', '#7b3fa6'], way: 'rise', wide: 8, long: 8, time: 2000 },
  wolves: { light: '#070a1c', deep: .72, way: 'eyes', time: 1500 },
  fire: { light: '#ff5a26', dots: ['#ffd34d', '#ff9a2e', '#e8432e'], way: 'rise', wide: 5, long: 9, time: 1300, blow: 7 },
  meteor: { light: '#ffe2a8', deep: .85, dots: ['#ffd34d', '#ff9a2e', '#4f586c'], way: 'rise', wide: 7, long: 7, time: 1200, blow: 16 },
}

/** The whole page lit for half a second. Once, and never a flicker. */
export function flash(colour, deep = .5, time = 540) {
  const f = $('flash'); f.style.background = colour
  move(f, [{ opacity: 0 }, { opacity: calm ? deep / 3 : deep, offset: .15 }, { opacity: 0 }], { duration: calm ? 540 : time, easing: 'ease-out' })
}
function quake(by) {
  if (calm) return
  const way = [[-1, .6], [.9, -.8], [-.75, -.45], [.7, .55], [-.4, .3], [.25, -.25], [0, 0]]
  const steps = way.map(([x, y], n) => ({ transform: `translate(${(x * by).toFixed(1)}px,${(y * by).toFixed(1)}px) scale(${n < 6 ? 1.04 : 1})` }))
  for (const node of [$('world'), $('labels')]) move(node, [{ transform: 'none' }, ...steps], { duration: 620, easing: 'ease-out' })
}
function fly(p, frames, how) { $('fx').append(p); const flight = move(p, frames, { fill: 'backwards', ...how }); if (flight) flight.onfinish = () => p.remove(); else p.remove() }

function pour({ dots, way, wide, long, time }, count) {
  if (calm) return
  const w = innerWidth, h = innerHeight
  for (let n = 0; n < count; n++) {
    const p = el('i', 'mote'), x = Math.random() * w, some = Math.random()
    if (way === 'eyes') {
      p.className = 'eyes'; const y = h * (.24 + some * .44)
      fly(p, [{ transform: `translate(${x * .9}px,${y}px) scaleY(0)` }, { transform: `translate(${x * .9}px,${y}px) scaleY(1)`, offset: .2 }, { transform: `translate(${x * .9}px,${y}px) scaleY(1)`, offset: .8 }, { transform: `translate(${x * .9}px,${y}px) scaleY(0)` }], { duration: time * (.5 + some * .4), delay: Math.random() * 500 })
      continue
    }
    p.style.cssText = `width:${wide}px;height:${long}px;background:${dots[n % dots.length]}`
    if (way === 'part') { // the fog goes off to both sides
      const y = h * (.12 + .7 * some), side = n % 2 ? 1 : -1
      fly(p, [{ transform: `translate(${w / 2 - 45}px,${y}px) scale(1.6)`, opacity: .8 }, { transform: `translate(${w / 2 - 45 + side * w * .7}px,${y}px) scale(3,1)`, opacity: 0 }], { duration: time * (.6 + some * .4), easing: 'ease-out' })
    } else {
      const up = way === 'rise', from = up ? h + 20 : -30, to = up ? h * (.1 + some * .5) : h + 20, aside = up ? (Math.random() - .5) * 90 : -24
      fly(p, [{ transform: `translate(${x}px,${from}px)`, opacity: 1 }, { opacity: 1, offset: .7 }, { transform: `translate(${x + aside}px,${to}px)`, opacity: up ? 0 : .7 }], { duration: time * (.7 + some * .6), delay: Math.random() * 420, easing: up ? 'cubic-bezier(.2,.6,.4,1)' : 'linear' })
    }
  }
}

let away = false
on('frame', now => { away = now.free || now.far })
/** The power `it` strikes; the viewer's `own` in full, another's as a thing seen and not done. */
export function strike({ it, mine }) {
  const what = it.icon || it.id, how = STRIKES[what] || { light: it.good ? '#ffe27a' : '#ff3b1f', way: 'rise', dots: ['#ffd34d', it.good ? '#8ff0aa' : '#ff6a45'], wide: 6, long: 6, time: 1400 }, rank = rankOf(it)
  // One who looks elsewhere, on their own camera, only hears of what others do.
  if (!mine && away) return play(what, .3)
  const land = () => {
    play(what, mine ? 1 : .45)
    flash(how.light, (how.deep || .34 + rank * .07) * (mine ? 1 : .45), how.way === 'eyes' ? 1500 : 540)
    if (how.dots || how.way === 'eyes') pour(how, how.way === 'eyes' ? 5 : (12 + rank * 6) * (how.way === 'fall' ? 2 : 1) * (mine ? 1 : .5))
    if (how.blow) quake(mine ? how.blow : how.blow * .4)
    const gem = $('knot').firstElementChild.firstElementChild
    pop(gem, mine ? 1.3 + rank * .1 : 1.15); if (mine) burst(gem, it.good, 8 + rank * 5)
  }
  if (what !== 'meteor' || calm) return land()
  // The stone is seen to come, and the blow is when it is down.
  const stone = el('span', 'stone'), w = innerWidth, h = innerHeight; stone.append(iconOf(look('meteor', false)))
  fly(stone, [{ transform: `translate(${w * .95}px,${-h * .12}px) scale(.6)` }, { transform: `translate(${w / 2 - 54}px,${h * .47 - 54}px) scale(1.25)` }], { duration: 430, easing: 'cubic-bezier(.6,.1,1,.8)' })
  setTimeout(land, 420)
}
