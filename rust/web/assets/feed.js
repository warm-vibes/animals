// The feed: the world's numbers every two seconds, and the world itself, stretch by stretch, handed to the viewer.
import { asked, game, pause, tell } from './core.js'
import { viewer, wakeUp } from './view.js'

let next = 0, misses = 0, gotAt = 0, atTip = false

export async function readNow() {
  const answer = asked.now || fetch('/now'); asked.now = null
  try { game.state = await (await answer).json(); game.at = performance.now() } catch (_) { return tell('lost') }
  tell('state')
}

// At the newest of the feed a stretch comes every two seconds: once the next one has been asked for too early,
// each is asked for just as it is due, so a viewer costs the server one request a stretch and not six.
export async function feed() {
  for (;;) {
    const state = game.state
    try {
      if (!next) { if (!state || !state.live) { await pause(state ? 1000 : 60); continue }; next = Math.max(state.seq - 2, state.first || 0) }
      if (viewer.ahead() > 9 && !document.hidden) { await pause(300); continue }
      if (atTip && performance.now() - gotAt > 4500) atTip = false // fell behind (a sleeping phone): catch up at once
      if (atTip) { const early = gotAt + 1900 - performance.now(); if (early > 0) await pause(early) }
      const n = next, beat = await fetch(`/live/${n}/beat.json`)
      if (beat.status === 404) { atTip = true; if (++misses > 14) { next = 0; misses = 0; atTip = false; await readNow() }; await pause(350); continue }
      if (!beat.ok) throw new Error(beat.status)
      const wanted = viewer.beat(await beat.text())
      await Promise.all(wanted.split(' ').filter(Boolean).map(async name => {
        const r = await fetch(`/live/${n}/${name}.json`); if (!r.ok) return
        const [x, y] = name.split('_').map(Number); viewer.patch(x, y, await r.text())
      }))
      viewer.lay(); misses = 0; gotAt = performance.now()
      if (next === n) next++ // not when the page has woken meanwhile and begins anew at the newest
    } catch (e) {
      if (++misses > 5) { next = 0; misses = 0; atTip = false; await readNow() }
      await pause(misses < 3 ? 350 : 900)
    }
  }
}

// A page says now and then that it is open: how many are watching is counted by that.
const myId = (Math.random().toString(36).slice(2) + Date.now().toString(36)).slice(0, 24)
const here = () => { if (!document.hidden) fetch('/api/here', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ id: myId }) }).catch(() => {}) }

export function startFeed() {
  document.addEventListener('visibilitychange', () => { if (!document.hidden) { next = 0; wakeUp(); readNow(); here() } })
  readNow(); setInterval(() => document.hidden || readNow(), 2000); here(); setInterval(here, 25000); feed()
}
