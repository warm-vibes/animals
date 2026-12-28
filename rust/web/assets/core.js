// What every part of the page shares: the island as the server last told of it, who the viewer is, how the parts
// hear of what happens, and a few small helpers. It imports nothing, so any part may import it.

// How the world is, is asked for before anything else is loaded, so that the feed can begin at once.
export const asked = { now: fetch('/now') }
asked.now.catch(() => {}) // whoever reads it hears of the failure

/** `state` is `/now` as last heard and `at` when that was; `me` is what `/api/me` said; `team` is the kind cheered on.
 *  `wards` is whether the server tells of the viewer's own animal. */
export const game = { state: null, at: 0, me: {}, team: -1, wards: false }

export const $ = id => document.getElementById(id)
export const el = (tag, name = '', text = '') => { const e = document.createElement(tag); if (name) e.className = name; if (text) e.textContent = text; return e }
export const pause = ms => new Promise(then => setTimeout(then, ms))
export const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`
export const spaced = n => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, ' ')
/** The word that goes with a number: `one` with 1 and 21, `few` with 2 to 4, `many` with the rest. */
export const plural = (n, one, few, many) => { const tens = n % 100, last = n % 10; return tens > 10 && tens < 20 ? many : last === 1 ? one : last > 1 && last < 5 ? few : many }
export const stars = n => `${spaced(n)} ${plural(n, 'звезда', 'звезды', 'звёзд')}`
export const capital = words => words.charAt(0).toUpperCase() + words.slice(1)
export const wideScreen = () => innerWidth >= 900
/** What is left just now of the seconds a thing had when `/now` told of it. */
export const left = seconds => Math.max(0, seconds - (performance.now() - game.at) / 1000)

// The parts speak to each other by a few words: 'state' and 'me' when either is heard anew, 'log' (text, tone) for what
// is only kept in the chronicle, 'danger' (text) to one's own animal, 'bout' (whether one is on), 'news' (text, tone) and
// 'caption' (text, seconds) as they fall due, 'frame' (what was drawn) after each frame, 'second' once a second while
// the page is seen, 'loud' (what) when another thing on the screen becomes the loudest. And they ask of each other:
// 'fly' (an animal) and 'home' take the camera to it and back to the live one, 'power' (id, kind) opens its card,
// 'board' the patrons, 'door' (what was wanted) the way into Telegram. One part's failure does not silence the others.
const hearers = {}
export const on = (what, then) => { (hearers[what] = hearers[what] || []).push(then) }
export function tell(what, ...rest) { for (const then of hearers[what] || []) try { then(...rest) } catch (e) { console.error(what, e) } }
setInterval(() => { if (!document.hidden) tell('second') }, 1000)

/** Says a line to the viewer, for as long as it takes to read. */
export function toast(text) {
  const t = $('toast')
  t.textContent = text; t.hidden = true; void t.offsetWidth; t.hidden = false
  clearTimeout(toast.t); toast.t = setTimeout(() => { t.hidden = true }, Math.max(3400, text.length * 70))
}

/** Plays a movement again from its start, whether or not the last has ended. */
export const calm = matchMedia('(prefers-reduced-motion:reduce)').matches
export const move = (node, frames, how) => node && node.animate ? node.animate(frames, calm ? { ...how, duration: 1, delay: 0 } : how) : null
export const pop = (node, by = 1.18) => move(node, [{ transform: `scale(${by})` }, { transform: 'scale(1)' }], { duration: 340, easing: 'cubic-bezier(.3,1.6,.5,1)' })
export const shake = node => move(node, [0, -8, 7, -5, 3, 0].map(x => ({ transform: `translateX(${x}px)` })), { duration: 360 })
/** Sparks from the middle of a thing on the page. */
export function burst(node, good, count = 14) {
  const r = node.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2
  for (let i = 0; i < count; i++) {
    const p = el('i', `spark${good ? '' : ' ill'}`), turn = Math.PI * 2 * i / count + Math.random() * .4, far = 50 + Math.random() * 80
    $('fx').append(p)
    const flight = move(p, [{ transform: `translate(${x}px,${y}px) scale(1.2)`, opacity: 1 }, { transform: `translate(${x + Math.cos(turn) * far}px,${y + Math.sin(turn) * far + 40}px) scale(0) rotate(180deg)`, opacity: .6 }], { duration: 640 + Math.random() * 300, easing: 'cubic-bezier(.1,.7,.3,1)' })
    if (flight) flight.onfinish = () => p.remove(); else p.remove()
  }
}
