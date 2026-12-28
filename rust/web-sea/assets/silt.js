// The bottom as the sea tells of it, a sign a square of 32 by 32: mounds where it is rich, holes where it is dug, and
// anemones by how many there are. Only near the eye, and never more than so many balls.
const SIGNS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_', SIDE = 32, WIDE = 10, MOST = 420
const { min, floor, sin, cos, hypot } = Math
const grown = new Float32Array(SIDE * SIDE), dug = new Float32Array(SIDE * SIDE), rich = new Float32Array(SIDE * SIDE)
let to = null

/** What the sea says of it now; the picture goes over to it slowly. */
export function told(signs) { if (signs && signs.length === SIDE * SIDE) to = signs }
const chance = (n, k) => { const x = sin(n * 127.1 + k * 311.7) * 43758.5453; return x - floor(x) }

export function draw(stage, time, sight, wide, back) {
  if (!to) return
  const e = stage.eye, a = stage.ahead; if (e[1] > sight * 1.4) return
  const i0 = floor(e[0] / WIDE + SIDE / 2), k0 = floor(e[2] / WIDE + SIDE / 2), reach = min(5, Math.ceil(sight / WIDE)); let left = MOST
  // From the nearest ring of squares outwards, so that what there is no room for is far.
  for (let ring = 0; ring <= reach; ring++) for (let k = -ring; k <= ring; k++) for (let i = -ring; i <= ring; i += Math.abs(k) === ring ? 1 : 2 * ring || 1) {
    const I = i0 + i, K = k0 + k; if (I < 0 || K < 0 || I >= SIDE || K >= SIDE || left <= 0) continue
    const n = K * SIDE + I, sign = SIGNS.indexOf(to[n]), x = (I - SIDE / 2 + .5) * WIDE, z = (K - SIDE / 2 + .5) * WIDE
    grown[n] += ((sign >> 3) / 7 - grown[n]) * .02; dug[n] += ((sign >> 1 & 3) / 3 - dug[n]) * .02; rich[n] += ((sign & 1) - rich[n]) * .02
    if (hypot(x, z) > wide || (x - e[0]) * a[0] + (z - e[2]) * a[2] - e[1] * a[1] < -8) continue
    const place = (m, off = 3.6) => [x + (chance(n, m) - .5) * 2 * off, z + (chance(n, m + 50) - .5) * 2 * off], clear = (px, pz) => hypot(px - e[0], pz - e[2]) > back * .7 || e[1] > 14
    if (rich[n] > .1) { // a low mound of dark mud, two balls joined
      const [px, pz] = place(1); if (clear(px, pz)) { const r = 1.5 + rich[n], first = stage.n; stage.add(px, -r * .55, pz, r, .36, .25, .19, 6, first + 1); stage.add(px + 1.4, -r * .62, pz + .7, r * .9, .3, .21, .17, 6, first); left -= 2 }
    }
    for (let h = 0; h < Math.round(dug[n] * 3); h++) { // a hole: a pale rim about a dark middle
      const [px, pz] = place(10 + h, 4.2); if (!clear(px, pz) || ring > 3) continue; const first = stage.n
      for (let m = 0; m < 5; m++) { const t = m * 1.2566; stage.add(px + cos(t) * .62, .06, pz + sin(t) * .62, .3, .74, .62, .43, 6, first + (m + 1) % 5, first + (m + 4) % 5) }
      stage.add(px, -.12, pz, .42, .05, .04, .05, 6); left -= 6
    }
    const many = Math.round(grown[n] * 5)
    for (let f = 0; f < many && left > 0; f++) { // an anemone: a foot, and arms that sway together with the water
      const [px, pz] = place(20 + f, 4.4); if (!clear(px, pz)) continue
      const tint = chance(n, 90 + f), c = tint < .33 ? [.95, .42, .55] : tint < .66 ? [.98, .7, .32] : [.6, .48, .95], tall = .7 + grown[n] * .8, arms = ring > 2 ? 3 : 6, foot = stage.add(px, tall * .4, pz, .5, c[0] * .6, c[1] * .55, c[2] * .6, 6); left--
      for (let m = 0; m < arms; m++) {
        const t = m / arms * 6.283 + tint * 6, sway = sin(time * 1.1 + px * .3 + m) * .2, first = stage.n
        stage.add(px + cos(t) * .5 + sway * .5, tall, pz + sin(t) * .5, .25, ...c, 0, foot, first + 1); stage.add(px + cos(t) * .85 + sway * 1.6, tall + .55, pz + sin(t) * .85 + sway, .17, min(1, c[0] + .2), min(1, c[1] + .25), min(1, c[2] + .2), 0, first); left -= 2
      }
      if (ring < 3 && chance(n + floor(time * .5), f) < .12) stage.spark(px, tall + 1 + time * .5 % 1.2, pz, .1, 1, .9, .7, .7)
    }
  }
}
