// A creature as the page keeps it. How its cells sway is the same rule the server swims it by, told by its rhythm
// alone; the springs that make it soft, and the organs its cells carry, are made here, and all is told to the stage
// as spheres.
import { UNDER } from './skins.js'
export const KINDS = ['flesh', 'eye', 'tail', 'jaw', 'spike', 'shell', 'light', 'gland', 'belly', 'bud', 'fin', 'gas', 'grip']
const { sin, cos, min, max, hypot, abs, random, PI } = Math

/** A colour by its hue of 256: `s` how strong, `l` how light. */
export function hue(h, s = .75, l = .6) {
  const a = s * min(l, 1 - l), f = n => { const k = (n + h / 256 * 12) % 12; return l - a * max(-1, min(k - 3, 9 - k, 1)) }
  return [f(0), f(8), f(4)]
}
// Between two hues by the shorter way round, so that what lies between is a colour and no grey.
const blend = (a, b, k) => { let d = (b - a + 384) % 256 - 128; return hue((a + d * k + 256) % 256, .84, .58 + k * .05) }
const unit = v => { const l = hypot(v[0], v[1], v[2]) || 1; return [v[0] / l, v[1] / l, v[2] / l] }
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
export const mix = (a, b, k) => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]

const BONE = [.96, .9, .78], TOOTH = [1, .98, .92]

export class Body {
  /** `what` is a body as it came: { line, hue, other, skin, gen, owned, rate, name, cells }, a cell being { kind,
   *  parent, step, at, r, axis, flex, late }. */
  constructor(what) { this.at = [0, 0, 0]; this.head = [0, 0, 1]; this.right = [1, 0, 0]; this.up = [0, 1, 0]; this.phase = random(); this.drive = 0; this.chew = 0; this.hurt = 0; this.blink = 2 + random() * 4; this.gaze = null; this.big = 1; this.nodes = []; this.shape(what); for (const n of this.nodes) n.grown = 1 }
  shape(what) {
    this.is = what; const old = this.nodes, first = hue(what.hue, .82, .58), other = hue(what.other, .88, .62), strand = !what.cells.length
    // A strand: beads on a thread.
    const cells = strand ? Array.from({ length: 8 }, (_, n) => ({ kind: -1, parent: max(0, n - 1), step: n, at: [0, 0, 1.1 - n * .42], r: .3 - abs(n - 1.5) * .018, axis: [0, 0, -1], flex: [n ? .1 : 0, 0, 0], late: n * .7 })) : what.cells
    const last = new Set(cells.map((_, n) => n)); cells.forEach((c, n) => { if (n && c.step) last.delete(c.parent) })
    const nodes = cells.map((c, n) => ({ ...c, kind: strand ? 'bead' : KINDS[c.kind], rest: c.at, out: c.axis, tip: last.has(n), owner: n, tone: strand ? n % 2 ? other : first : blend(what.hue, what.other, n ? min(1, .1 + c.step * .15 + (c.kind ? .35 : 0)) : 0), p: null, v: [0, 0, 0], sway: [0, 0, 0], grown: strand ? 1 : 0 }))
    nodes.forEach((a, n) => {
      const was = old.find(b => b.kind === a.kind && hypot(b.rest[0] - a.rest[0], b.rest[1] - a.rest[1], b.rest[2] - a.rest[2]) < .5); if (was && was.p) { a.p = [...was.p]; a.t = was.t; a.v = [...was.v]; a.grown = was.grown }
      a.near = nodes.map((b, k) => [hypot(a.rest[0] - b.rest[0], a.rest[1] - b.rest[1], a.rest[2] - b.rest[2]) - a.r - b.r, k]).filter(([far, k]) => k !== n && (far < .1 || k === a.parent)).sort((x, y) => x[0] - y[0]).slice(0, 4).map(x => x[1])
    })
    this.nodes = nodes; this.strand = strand; this.reach = max(.9, ...nodes.map(n => hypot(...n.rest) + n.r)); this.eye = hue(what.other + 40, .85, .5); this.tint = first; this.other = other; this.brow = null
  }
  /** On by `dt` seconds: to `at`, held by its front and its right, at `phase` of its rhythm, working at `drive`. */
  move(at, head, right, phase, drive, dt) {
    dt = min(dt, .05); this.at = at; this.drive += (drive - this.drive) * min(1, dt * 6)
    const f = this.head = unit(head), k = right[0] * f[0] + right[1] * f[1] + right[2] * f[2], r = this.right = unit([right[0] - f[0] * k, right[1] - f[1] * k, right[2] - f[2] * k]), u = this.up = cross(f, r), big = this.big
    // The rhythm runs by itself and leans to what the server says of it.
    this.phase += (this.is.rate || 5) * (.35 + .65 * this.drive) * dt / (2 * PI); let off = phase - this.phase; off -= Math.round(off); this.phase += off * min(1, dt * 5)
    this.chew = max(0, this.chew - dt * 2.6); this.hurt = max(0, this.hurt - dt * 1.6); this.blink -= dt; if (this.blink < -.16) this.blink = 1.5 + random() * 5
    const time = this.phase * 2 * PI, hard = .25 + .75 * this.drive
    this.nodes.forEach((n, i) => {
      const s = sin(time - n.late) * hard, h = i ? this.nodes[n.parent].sway : [0, 0, 0]; n.sway = [h[0] + n.flex[0] * s, h[1] + n.flex[1] * s, h[2] + n.flex[2] * s]
      const x = n.rest[0] + n.sway[0], y = n.rest[1] + n.sway[1], z = n.rest[2] + n.sway[2]
      const to = [at[0] + (r[0] * x + u[0] * y + f[0] * z) * big, at[1] + (r[1] * x + u[1] * y + f[1] * z) * big, at[2] + (r[2] * x + u[2] * y + f[2] * z) * big]
      n.grown = min(1, n.grown + dt * 1.6)
      if (!n.p || hypot(n.p[0] - to[0], n.p[1] - to[1], n.p[2] - to[2]) > 6 * big) { n.p = [...to]; n.t = to; n.v = [0, 0, 0]; return }
      // What the whole body does is followed at once; only its turns and stops make the soft parts lag.
      const w = n.t; n.t = to; if (!i || this.stiff) { n.p = [...to]; return }
      for (let a = 0; a < 3; a++) { n.p[a] += (to[a] - w[a]) * .88; n.v[a] += ((to[a] - n.p[a]) * 95 - n.v[a] * 11) * dt; n.p[a] += n.v[a] * dt }
    })
  }
  /** Tells the stage of its spheres. `fine` 2 is all of it, 1 without the small things, 0 a few balls. */
  draw(stage, fine, time) {
    const { nodes, right: R, up: U, head: F, big } = this, first = stage.n, ready = nodes.filter(n => n.p)
    if (!ready.length) return
    const turn = v => [R[0] * v[0] + U[0] * v[1] + F[0] * v[2], R[1] * v[0] + U[1] * v[1] + F[1] * v[2], R[2] * v[0] + U[2] * v[1] + F[2] * v[2]]
    // What it wears; a body so far off that no pattern is seen has only the colour of it.
    const wear = this.is.skin > 10 && this.is.skin < 19 ? this.is.skin - 10 : 0, under = UNDER[wear]
    const breath = 1 + sin(this.phase * 2 * PI) * .015 + sin(time * 2) * .012, sore = this.hurt
    for (const [i, n] of nodes.entries()) {
      const pop = n.grown < 1 ? n.grown * (1 + sin(n.grown * PI) * .5) : 1, r = n.r * big * breath * max(.05, pop), near = n.near, kind = n.kind === 'gland' ? 5 : n.kind === 'belly' ? 7 : n.kind === 'gas' ? 8 : wear ? 10 + wear : 0
      n.o = turn(n.out); n.R = r
      const j = k => near[k] === undefined || first + near[k] >= 4090 ? -1 : first + near[k]
      const c = n.kind === 'light' ? mix(n.tone, [1, .9, .5], .5) : n.kind === 'gland' ? mix(n.tone, [.65, .95, .25], .55) : n.kind === 'bud' ? mix(n.tone, [1, .6, .75], .5) : n.kind === 'gas' ? mix(n.tone, [.85, 1, 1], .6) : n.kind === 'fin' ? mix(n.tone, this.other, .6) : !under || kind < 10 || wear === 6 ? n.tone : mix(under, n.tone, .1)
      stage.add(n.p[0], n.p[1], n.p[2], r, c[0], c[1], c[2], kind, j(0), j(1), j(2), j(3), n.o[0], n.o[1], n.o[2], sore > .15 ? sore : n.side || this.side || 0)
    }
    if (fine < 1) return this.eyes(stage, first, turn, 0)
    for (const [i, n] of nodes.entries()) if (ORGANS[n.kind] && n.grown > .3) ORGANS[n.kind](stage, n, first + i, this, turn, fine, time)
    this.eyes(stage, first, turn, fine)
  }
  /** The two it is born with, on the brow; they look where it goes or at what it minds. */
  eyes(stage, first, turn, fine) {
    const n = this.nodes[0]
    let g = this.head; if (this.gaze) g = unit(mix(g, unit([this.gaze[0] - this.at[0], this.gaze[1] - this.at[1], this.gaze[2] - this.at[2]]), .6))
    const r = n.R * (this.strand ? .58 : .42), lid = this.blink < 0 ? 1 : 0
    // They ride on whatever is foremost, so that growing in front never hides them.
    if (!this.brow) { let y = this.strand ? .5 : .74, z = .52; for (; y < 4; y += .12) if (!this.nodes.some(m => m !== n && hypot(m.rest[0] - .5 * n.r, m.rest[1] - y * n.r, m.rest[2] - z * n.r) < m.r * .95)) break; this.brow = { y, z } }
    for (const s of [-1, 1]) { const o = turn([s * .5 * n.r, this.brow.y * n.r, this.brow.z * n.r]), b = this.big; const w = unit([g[0] + o[0] * .12, g[1] + o[1] * .12, g[2] + o[2] * .12]); stage.add(n.p[0] + o[0] * b, n.p[1] + o[1] * b, n.p[2] + o[2] * b, r, ...this.eye, 1, -1, -1, -1, -1, ...w, lid) }
  }
}

const ORGANS = {
  eye(stage, n, me, body, turn, fine) {
    const o = n.o, r = n.R * .8, k = n.R * .62; let g = o; if (body.gaze) g = unit(mix(o, unit([body.gaze[0] - n.p[0], body.gaze[1] - n.p[1], body.gaze[2] - n.p[2]]), .45))
    stage.add(n.p[0] + o[0] * k, n.p[1] + o[1] * k, n.p[2] + o[2] * k, r, ...body.eye, 1, -1, -1, -1, -1, ...unit(mix(g, body.head, .25)), body.blink < 0 ? 1 : 0)
  },
  tail(stage, n, me, body, turn, fine) {
    // Each chain ends in a whip: beads that thin out, each a little later in the wave.
    if (!n.tip) return
    const long = fine > 1 ? 5 : 2, step = (fine > 1 ? .42 : .9) * n.R, f = unit(turn(n.flex)), time = body.phase * 2 * PI; let last = me, p = n.p.map((x, i) => x + n.o[i] * n.R * .6)
    for (let k = 0; k < long; k++) {
      const wave = cos(time - n.late - k * .7) * (.35 + k * .16) * (.35 + body.drive * .8); p = p.map((x, i) => x + (n.o[i] + f[i] * wave) * step)
      const at = stage.add(...p, n.R * (.62 - k * .5 / long), ...mix(n.tone, body.other, (k + 1) / long), 0, last, -1, -1, -1, 0, 0, 1, 0); if (at < 0) return; if (k) stage.balls[(at - 1) * 16 + 9] = at; last = at
    }
  },
  fin(stage, n, me, body, turn, fine) {
    // A blade: a fan of thin rays with skin between them.
    if (fine < 1) return; const e = turn([0, 0, -1]), f = turn(n.flex), beat = sin(body.phase * 2 * PI - n.late - .6), rows = n.tip ? 4 : 2; let last = -1
    for (let k = 0; k < rows; k++) { const a = -.35 + k * 1.3 / rows, d = [0, 1, 2].map(i => n.o[i] * cos(a) + e[i] * sin(a) + f[i] * beat * .5); let was = me; for (let q = 1; q < (fine > 1 ? 4 : 2); q++) { const r = n.R * (.4 - q * .07), at = stage.add(...n.p.map((x, i) => x + d[i] * n.R * (.5 + q * .52)), r, ...mix(n.tone, body.tint, q * .25), 0, was, last, -1, -1, 0, 0, 1, 0); was = at } last = was }
  },
  grip(stage, n, me, body, turn, fine) { if (!n.tip) return; const o = n.o; stage.add(...n.p.map((x, i) => x + o[i] * n.R * .55), n.R * .85, ...mix(n.tone, [1, .55, .5], .5), 0, me, -1, -1, -1, ...o, 0); if (fine > 1) stage.add(...n.p.map((x, i) => x + o[i] * n.R * .95), n.R * .58, 0, 0, 0, 4) },
  jaw(stage, n, me, body, turn, fine) {
    const o = n.o, wide = n.R, open = .16 + .5 * body.chew + .05 * sin(body.phase * 6.3), up = turn([0, 1, 0]), at = k => [n.p[0] + o[0] * k, n.p[1] + o[1] * k, n.p[2] + o[2] * k], m = at(wide * .52), red = mix(n.tone, [1, .25, .3], .45)
    stage.add(...m, wide * .62, 0, 0, 0, 4)
    const side = unit(cross(up, o))
    for (const s of [1, -1]) { const lip = at(wide * .72).map((x, i) => x + up[i] * wide * s * (.42 + open * .5)); stage.add(...lip, wide * .5, ...red, 0, me, -1, -1, -1, ...o, 0)
      if (fine > 1) for (const t of [-.42, 0, .42]) stage.add(...lip.map((x, i) => x + side[i] * wide * t + o[i] * wide * (.44 - abs(t) * .35) - up[i] * wide * s * .3), wide * .13, ...TOOTH, 2, -1, -1, -1, -1, ...up, 0) }
  },
  spike(stage, n, me, body, turn, fine) { const long = fine > 1 ? 5 : 3; for (let k = 0; k < long; k++) { const d = n.R * (.75 + k * 1.5 / long), r = n.R * (.42 - k * .34 / long); stage.add(n.p[0] + n.o[0] * d, n.p[1] + n.o[1] * d + k * k * .008, n.p[2] + n.o[2] * d, r, ...mix(n.tone, BONE, .45 + k * .5 / long), 2, -1, -1, -1, -1, ...n.o, .3) } },
  shell(stage, n, me, body, turn, fine) { const o = n.o; stage.add(n.p[0] + o[0] * n.R * .26, n.p[1] + o[1] * n.R * .26 + n.R * .1, n.p[2] + o[2] * n.R * .26, n.R * 1.02, ...mix(BONE, n.tone, .35), 2, -1, -1, -1, -1, ...unit(mix(o, body.up, .5)), 1); if (fine > 1) for (let k = 0; k < 3; k++) { const a = k * 2.1 + 1, d = turn(unit([n.out[0] + cos(a) * .8, n.out[1] + sin(a) * .8, n.out[2] + sin(a) * .2])); stage.add(n.p[0] + d[0] * n.R * 1.15, n.p[1] + d[1] * n.R * 1.15, n.p[2] + d[2] * n.R * 1.15, n.R * .22, ...BONE, 2, -1, -1, -1, -1, ...d, .4) } },
  light(stage, n, me, body, turn, fine, time) {
    const up = turn([0, 1, 0]), c = mix(body.other, [1, .92, .55], .65), glow = .85 + .15 * sin(time * 3 + n.owner); let last = me, p = n.p
    for (let k = 1; k < 5; k++) { const s = n.R * .42; p = p.map((x, i) => x + (n.o[i] * (1 - k * .12) + up[i] * (.75 - k * .12)) * s); if (k < 4) last = stage.add(...p, n.R * .16, ...n.tone, 0, last, -1, -1, -1, ...n.o, 0) }
    stage.add(...p, n.R * .46, ...c, 3); stage.spark(...p, n.R * 5, ...c, .4 * glow); stage.spark(...p, -n.R * 12, ...c, .1 * glow)
  },
  bud(stage, n, me, body, turn, fine) { const o = n.o; for (const s of [-.8, .4, 1.5]) { const d = turn(unit([n.out[0] + cos(s * 2) * .7, n.out[1] + .7 * sin(s * 2), n.out[2]])); const q = [0, 1, 2].map(i => n.p[i] + d[i] * n.R * .92); stage.add(...q, n.R * .38, ...mix(body.tint, [1, .75, .85], .45), 0, me, -1, -1, -1, ...o, 0); if (fine > 1) stage.add(...q.map((x, i) => x + d[i] * n.R * .26), n.R * .17, ...body.eye, 1, -1, -1, -1, -1, ...d, 0) } },
}
