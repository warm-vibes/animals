// The land as the page keeps it: the same ground as in land.rs, its hills as a mesh, a sky by the hour, trees and nests
// of the same balls as everything else, legs that step, and what one does among the tribes.
import { BACK_V, BALL_V, BALL_F, DOT_V, DOT_F, HEAD, WATER } from './gl.js'
import { el, write } from './cards.js'
import { hue, mix } from './body.js'

const { sin, cos, min, max, hypot, abs, random, PI, floor, sqrt, exp } = Math
const $ = id => document.getElementById(id), plus = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
const unit = v => { const l = hypot(...v) || 1; return [v[0] / l, v[1] / l, v[2] / l] }
const smooth = x => { x = max(0, min(1, x)); return x * x * (3 - 2 * x) }
const TINTS = [34, 160, 250, 212, 95]
const POND = [6, -4], LEVEL = 4.5, POOL = [59, 19], POOLED = 3.1, STEP = 7
/** How many times the island has grown: see shore.rs. */
let G = 0
const wide = () => 78 + G * STEP
/** How high the ground is: the same as in land.rs. */
export function height(x, z) {
  const out = hypot(x, z), hills = 1.7 * sin(x * .085 + 1) * cos(z * .075) + 1.2 * sin(x * .05 - z * .06 + 2) + .4 * sin(x * .17 + z * .13)
  const along = x * .809 + z * .588, across = x * .588 - z * .809 - 68, low = 6.5 * max(-.35, 1 - (out / (75 + G * STEP)) ** 2) + hills * smooth((72 + G * STEP - out) / 34) + (G < 3 ? 0 : 9 * exp(-((across / 7) ** 2) - (along / 19) ** 2)), ground = G < 2 ? low : low + (2.2 - low) * smooth((11 - hypot(x - POOL[0], z - POOL[1])) / 7), pond = smooth((15 - hypot(x - POND[0], z - POND[1])) / 9)
  return ground + (3.6 - ground) * pond
}
export const floorAt = (x, z) => max(-.7, height(x, z))
export const nest = t => { const a = (t * 72 + 36) * PI / 180, x = sin(a) * 46, z = cos(a) * 46; return [x, height(x, z), z] }
const bush = n => { const a = n * 2.399963, out = n < 22 ? 20 + 44 * sqrt((n + .5) / 22) : floor((n - 22) / 3) * STEP + 69; return [sin(a) * out, cos(a) * out] }
/** Where a look from the eye meets the ground. */
export function ground(eye, way) {
  for (let t = 1; t < 160; t += 1) { const p = plus(eye, way, t); if (p[1] < height(p[0], p[2]) || p[1] < 0) { const out = hypot(p[0], p[2]), k = out > wide() - 1 ? (wide() - 1) / out : 1; return [p[0] * k, 0, p[2] * k] } }
  const p = plus(eye, way, 40), k = min(1, (wide() - 1) / hypot(p[0], p[2])); return [p[0] * k, 0, p[2] * k]
}

// ---------------------------------------------------------------- how it is drawn
const AIR = WATER.slice(0, WATER.indexOf('float caustic')) + `
float caustic(vec2 p){ return 0.; }
vec3 water(vec3 d){ // the sky without its clouds; below the skyline, what the grass throws back
  float up = clamp(d.y, 0., 1.);
  vec3 c = mix(vec3(.86, .93, .9), mix(vec3(.45, .77, .95), vec3(.13, .43, .82), smoothstep(.12, .85, up)), smoothstep(0., .3, up));
  c = mix(c, mix(vec3(1., .55, .28), vec3(.36, .3, .56), smoothstep(0., .6, up)), blood * .8);
  c = mix(c, mix(vec3(.1, .15, .3), vec3(.012, .025, .09), smoothstep(0., .5, up)), night);
  return mix(c, vec3(.34, .4, .2) * (1. - night * .8), smoothstep(-.02, -.7, d.y)); }
float fog(float far){ float f = far / 165.; return 1. - exp(-f * f * 1.1); }
`
const SKY_F = () => HEAD + `in vec2 uv; out vec4 o; uniform vec3 right, up, ahead; uniform vec2 lens; uniform float fine;` + AIR + `
void main(){
  vec3 d = normalize(ahead + right * uv.x * lens.x + up * uv.y * lens.y), sun = normalize(vec3(.55, .38 - blood * .3, .74)); vec3 c = water(vec3(d.x, max(d.y, 0.), d.z));
  if (d.y < 0.) { // the sea round the island, pale where it is shallow, and the foam that comes and goes
    float t = max(cam.y - murk * 6., .2) / -d.y; vec2 p = cam.xz + d.xz * t; float out_ = length(p) - ${(G * STEP).toFixed(1)}, f = fog(t * .55);
    float swell = noise(p * .12 + time * .12) * .6 + noise(p * .5 - time * .2) * .4;
    vec3 sea = mix(vec3(.28, .82, .78), vec3(.03, .33, .55), smoothstep(74., 118., out_ + swell * 8.)); sea *= .82 + .3 * swell;
    float edge = 76.2 + sin(time * .7 + noise(p * .15) * 6.) * .8; sea += vec3(.9) * smoothstep(1.5, 0., abs(out_ - edge)) * (.35 + .5 * noise(p * 1.7)) ;
    sea += vec3(1., .96, .8) * pow(noise(p * 1.3 + time * .5), 9.) * 1.5 * (1. - night) * exp(-t * .022); sea = mix(sea, sea * vec3(.1, .14, .3), night); sea = mix(sea, sea * vec3(1.1, .62, .55), blood * .7);
    c = mix(sea, c, f);
  } else {
    vec2 q = d.xz / (d.y + .16); float cloud = noise(q * .9 + time * .012) * .55 + noise(q * 2.1 - time * .016) * .3 + noise(q * 4.7) * .15;
    cloud = smoothstep(.5, .78, cloud) * smoothstep(.02, .22, d.y); c = mix(c, mix(vec3(1.), vec3(1., .62, .45), blood) * (1. - night * .86), cloud * .8);
    float s = dot(d, sun); c += vec3(1., .85, .5) * (smoothstep(.9965, .998, s) * 1.2 + pow(max(s, 0.), 60.) * .4 + pow(max(s, 0.), 8.) * .12) * (1. - night);
    vec3 moon = normalize(vec3(-.45, .4, .6)); c += vec3(.9, .95, 1.) * (smoothstep(.9975, .9984, dot(d, moon)) + pow(max(dot(d, moon), 0.), 90.) * .25) * night;
    vec2 st = floor(q * 60.); c += vec3(step(.9965, hash(st))) * night * (1. - cloud) * smoothstep(.05, .3, d.y) * .8;
  }
  c += (hash(gl_FragCoord.xy + fract(time)) - .5) * .012; o = vec4(c, 1.);
}`
const SHADES = 14
const GROUND_V = HEAD + `layout(location=0) in vec3 spot; layout(location=1) in vec3 slope; uniform vec3 cam, right, up, ahead; uniform vec2 lens; out vec3 world, n;
void main(){ world = spot; n = slope; vec3 at = spot - cam; float z = dot(at, ahead); gl_Position = vec4(dot(at, right) / lens.x, dot(at, up) / lens.y, z * 1.0008 - .2, z); }`
const GROUND_F = () => HEAD + `in vec3 world, n; out vec4 o; uniform float fine; uniform vec4 shades[${SHADES}];` + AIR + `
void main(){
  if (world.y < murk * 6.) discard; vec2 p = world.xz; vec3 at = world - cam; float far = length(at), big = noise(p * .06), mid = noise(p * .31), small = far < 45. ? noise(p * 2.3) : .5; vec3 N = normalize(n);
  vec3 grass = mix(vec3(.24, .5, .13), vec3(.5, .68, .2), big * .75 + mid * .35); grass *= .88 + .24 * small;
  if (fine > .5 && far < 26.) { float blade = noise(vec2(p.x * 5. + p.y * 9., p.y * 1.4 - p.x * .8)); grass *= mix(1., .86 + .28 * blade, smoothstep(26., 8., far)); }
  float bloom = far < 40. ? smoothstep(.86, .93, noise(p * 1.9 + 40.)) * smoothstep(.45, .7, noise(p * .13 + 9.)) : 0.; grass = mix(grass, hash(floor(p * 1.9)) > .5 ? vec3(1., .93, .6) : vec3(.95, .6, .75), bloom * .75);
  vec3 sand = mix(vec3(.93, .8, .56), vec3(.84, .68, .45), mid * .8) * (.9 + .16 * small);
  float beach = smoothstep(2.3, .9, world.y + (mid - .5) * 1.4); vec3 c = mix(grass, sand, beach); c = mix(c, vec3(.58, .47, .3), smoothstep(.35, .0, world.y) * .7);
  float worn = 0.; ${[0, 1, 2, 3, 4].map(t => `worn = max(worn, smoothstep(9., 4.5, length(p - vec2(${nest(t)[0].toFixed(2)}, ${nest(t)[2].toFixed(2)})) + mid * 3.));`).join(' ')} c = mix(c, vec3(.55, .42, .25) * (.8 + .4 * small), worn * .8);
  float lit = 1. - night * .56, day = max(dot(N, normalize(vec3(.3, 1., .24))), 0.); vec3 sunny = mix(vec3(1.06, 1., .86), vec3(1.15, .7, .5), blood * .8);
  float pond = length(p - vec2(${POND[0]}., ${POND[1]}.)); float level = ${LEVEL}; bool wet = pond < 15. && world.y < level; ${G > 1 ? `if (length(p - vec2(${POOL[0]}., ${POOL[1]}.)) < 11.) { level = ${POOLED}; wet = world.y < level; }` : ''}
  if (wet) { vec3 d = at / far; float ripple = noise(p * 1.4 + time * .5) - .5; vec3 r = reflect(d, normalize(vec3(ripple * .12, 1., ripple * .1))); c = mix(vec3(.1, .42, .46), water(r), .35 + .4 * pow(1. - abs(d.y), 3.)); c += vec3(.8) * smoothstep(.12, 0., level - world.y) * .4; day = 1.; if (night > .1) c *= .8; }
  float dark = 0.; for (int k = 0; k < ${SHADES}; k++) { vec4 s = shades[k]; if (s.w > 0.) { float q = length(vec2(p.x - s.x, p.y - s.z)) / s.w; dark = max(dark, (1. - smoothstep(.25, 1.15, q)) * .5); } }
  c *= (.38 + .74 * day * day) * lit * sunny * (1. - dark); c = mix(c, c * vec3(.55, .7, 1.25), night * .6);
  o = vec4(mix(c, water(normalize(vec3(at.x, max(at.y, 0.), at.z))), fog(far)), 1.);
}`
const dry = text => text.replace(WATER, AIR).replace('mix(water(d), vec3(.01, .01, .03), murk)', 'water(d)').replace('lit = (1. - night * .72)', 'lit = (1. - night * .5)').replace('mix(base, vec3(1.), .55 * max', 'mix(base, vec3(1.), .3 * max').replace('base * .55 + vec3(.25, .5, .5)', 'base * .4 + vec3(.22, .2, .12)').replace('hot * core * (.42 + .14', 'hot * core * (.1 + .03').replace('base * (.3 + .72 * day * day) * lit;', 'base * (.36 + .8 * day * day) * mix(vec3(1.06, 1., .88), vec3(1.15, .75, .55), blood * .7) * lit;').replace('base * (.35 + .65 * g) * (.22 + .78 * day) * lit; shine *= .15; out_ += rim * tint * .35;', 'base * (.72 + .5 * g) * (.42 + .72 * day * day) * lit; shine *= .1; out_ += rim * tint * .16;')

export class Isle {
  constructor(stage) {
    const gl = this.gl = stage.gl; this.back = stage.program(BACK_V, SKY_F()); this.ball = stage.program(BALL_V, dry(BALL_F)); this.dot = stage.program(DOT_V.replace(WATER, AIR), DOT_F); this.soil = stage.program(GROUND_V, GROUND_F())
    const RINGS = 72, ROUND = 144, at = [], order = []
    for (let r = 0; r <= RINGS; r++) for (let a = 0; a < ROUND; a++) { const out = r / RINGS * (82 + G * STEP), x = sin(a / ROUND * 2 * PI) * out, z = cos(a / ROUND * 2 * PI) * out, e = .4, n = unit([height(x - e, z) - height(x + e, z), 2 * e, height(x, z - e) - height(x, z + e)]); at.push(x, height(x, z), z, ...n) }
    for (let r = 0; r < RINGS; r++) for (let a = 0; a < ROUND; a++) { const b = (a + 1) % ROUND, i = r * ROUND; order.push(i + a, i + b, i + ROUND + a, i + b, i + ROUND + b, i + ROUND + a) }
    this.many = order.length; this.vao = gl.createVertexArray(); gl.bindVertexArray(this.vao); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(at), gl.STATIC_DRAW)
    for (let n = 0; n < 2; n++) { gl.enableVertexAttribArray(n); gl.vertexAttribPointer(n, 3, gl.FLOAT, false, 24, n * 12) }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(order), gl.STATIC_DRAW); gl.bindVertexArray(null)
    this.shades = new Float32Array(SHADES * 4); this.things = things()
  }
  ground(use) { const { gl } = this; use(this.soil); gl.uniform4fv(this.soil.at['shades[0]'], this.shades); gl.bindVertexArray(this.vao); gl.drawElements(gl.TRIANGLES, this.many, gl.UNSIGNED_SHORT, 0) }
  /** The shadows of the nearest: each a place and how wide. */
  shade(all) { this.shades.fill(0); all.slice(0, SHADES).forEach((s, n) => this.shades.set(s, n * 4)) }
  /** Everything that stands on the island and is before the eye. */
  draw(stage, time, back) {
    const e = stage.eye, a = stage.ahead
    for (const t of this.things) {
      const x = t.at[0] - e[0], z = t.at[2] - e[2], far = hypot(x, z), along = x * a[0] + z * a[2]; if (along < -t.wide || far > 125) continue
      // What would stand between the eye and the creature is not there.
      if (far < back * .9 && along > 0 && t.wide > 1.6) continue
      const first = stage.n, all = far > 62 && t.few ? t.few : t.balls
      for (const b of all) { const w = b.sway ? sin(time * 1.1 + t.at[0] + b.y * .4) * b.sway : 0; stage.add(t.at[0] + b.x + w, t.at[1] + b.y, t.at[2] + b.z + w * .6, b.r, b.c[0], b.c[1], b.c[2], b.kind ?? 6, ...[0, 1, 2, 3].map(k => b.near && b.near[k] !== undefined ? first + b.near[k] : -1), 0, 1, 0, 0) }
    }
  }
}

/** Trees, rocks, bushes and nests, the same on every phone. */
function things() {
  let s = 7; const r = () => (s = s * 16807 % 2147483647) / 2147483647, out = [], near = balls => { balls.forEach((a, n) => { a.near = balls.map((b, k) => [hypot(a.x - b.x, a.y - b.y, a.z - b.z) - a.r - b.r, k]).filter(([d, k]) => k !== n && d < .1).sort((x, y) => x[0] - y[0]).slice(0, 4).map(x => x[1]) }); return balls }
  const free = (x, z, gap) => hypot(x, z) < 67 + G * STEP && (G < 2 || hypot(x - POOL[0], z - POOL[1]) > 11 + gap) && hypot(x - POND[0], z - POND[1]) > 15 + gap && [0, 1, 2, 3, 4].every(t => hypot(x - nest(t)[0], z - nest(t)[2]) > 10 + gap) && !(abs(x) < 6 && z > 40)
  for (let n = 0; n < 60 + G * 16; n++) {
    const a = r() * 6.283, d = n < 60 ? sqrt(r()) * 66 : 62 + r() * (G * STEP + 3), x = sin(a) * d, z = cos(a) * d, at = [x, height(x, z) - .15, z]; if (!free(x, z, 1) || at[1] < 1.3 || out.some(o => hypot(o.at[0] - x, o.at[2] - z) < 6)) continue
    const sort = r(), balls = []
    if (at[1] < 2.8 || sort < .22) { // a palm: a bent trunk and drooping leaves
      const lean = r() * 6.28, bark = [.55, .42, .27]; let px = 0, pz = 0; for (let k = 0; k < 11; k++) { px += sin(lean) * .04 * k; pz += cos(lean) * .04 * k; balls.push({ x: px, y: k * .5, z: pz, r: .4 - k * .014, c: mix(bark, [.7, .58, .4], k % 2 * .5) }) }
      const top = balls[10]; for (let q = 0; q < 7; q++) for (let k = 0; k < 5; k++) { const t = q / 7 * 6.283 + lean; balls.push({ x: top.x + sin(t) * (k + .7) * .5, y: top.y + .35 + k * .2 - k * k * .085, z: top.z + cos(t) * (k + .7) * .5, r: .42 - k * .045, c: mix([.26, .62, .22], [.7, .85, .32], k / 6), sway: k * .03 }) }
      for (let k = 0; k < 3; k++) balls.push({ x: top.x + sin(k * 2) * .35, y: top.y - .1, z: top.z + cos(k * 2) * .35, r: .24, c: [.5, .3, .16] })
      out.push({ at, wide: 3, balls: near(balls), tall: 6 })
    } else if (sort < .74) { // a broad tree
      const tall = 2.2 + r() * 1.6, leaf = mix([.2, .47, .16], [.55, .66, .2], r()), wide = 1.25 + r() * .5; for (let k = 0; k < 4; k++) balls.push({ x: sin(k + a) * .1 * k, y: k * tall / 4 + .2, z: cos(k * 2) * .08 * k, r: .52 - k * .07, c: [.45, .33, .22] })
      for (let k = 0; k < 7; k++) { const t = k * 2.4 + a, o = k ? 1.05 * wide : 0; balls.push({ x: sin(t) * o, y: tall + .9 + (k ? sin(k * 1.7) * .7 : 1.1), z: cos(t) * o, r: wide * (.85 + r() * .3), c: mix(leaf, [.8, .86, .4], r() * .3), sway: .05 }) }
      out.push({ at, wide: wide * 2.2, balls: near(balls), few: [{ x: 0, y: tall * .5, z: 0, r: .5, c: [.45, .33, .22] }, { x: 0, y: tall + 1.2, z: 0, r: wide * 1.75, c: leaf }], tall: tall + 2 })
    } else { for (let k = 0; k < 4; k++) balls.push({ x: (r() - .5) * 2, y: r() * .5, z: (r() - .5) * 2, r: .5 + r() * .8, c: mix([.5, .5, .5], [.62, .56, .46], r()) }); out.push({ at, wide: 1.5, balls: near(balls), tall: 1 }) }
  }
  for (let n = 0; n < 22 + G * 3; n++) { const [x, z] = bush(n), balls = []; for (let k = 0; k < 6; k++) { const t = k * 1.05 + n; balls.push({ x: k ? sin(t) * .85 : 0, y: k ? .45 : .95, z: k ? cos(t) * .85 : 0, r: .72 + r() * .2, c: mix([.16, .42, .2], [.4, .62, .22], r()), sway: .03 }) } near(balls); for (let k = 0; k < 6; k++) { const t = k * 1.05 + n + .5; balls.push({ x: sin(t) * 1.3, y: .6 + k % 3 * .35, z: cos(t) * 1.3, r: .15, c: [1, .42, .3], kind: 2 }) } out.push({ at: [x, height(x, z), z], wide: 1.5, balls, tall: 1.4 }) }
  const TINT = TINTS
  for (let t = 0; t < 5; t++) { // a nest: a ring of boughs, eggs in it, and a pole in the tribe's colour
    const at = nest(t), balls = [], c = hue(TINT[t], .75, .58), other = hue(TINT[t] + 74, .75, .6)
    for (let k = 0; k < 18; k++) { const q = k / 18 * 6.283; balls.push({ x: sin(q) * 2.3, y: .22 + (k % 2) * .2, z: cos(q) * 2.3, r: .5, c: mix([.5, .36, .2], [.72, .56, .32], r()) }) } near(balls)
    for (let k = 0; k < 4; k++) balls.push({ x: sin(k * 1.6) * .75, y: .42, z: cos(k * 1.6) * .75, r: .52, c: mix(c, [1, 1, .95], .55), kind: 2 })
    for (const [dx, dz] of [[-3.4, -1.6], [3.4, -1.6]]) { const pole = [], from = 0; for (let k = 0; k < 7; k++) pole.push({ x: 0, y: .3 + k * .62, z: 0, r: .3 + (k % 2) * .1, c: k % 2 ? c : other, near: k ? [from + k - 1] : [] }); pole.push({ x: 0, y: 4.8, z: 0, r: .48, c: mix(c, [1, 1, .8], .3), kind: 3 }); out.push({ at: [at[0] + dx, height(at[0] + dx, at[2] + dz), at[2] + dz], wide: 1.7, balls: pole }) }
    out.push({ at, wide: 1.5, balls, nest: t, tall: 0 })
  }
  return out
}

// ---------------------------------------------------------------- legs
function plan(b) {
  const trunk = b.nodes.map((n, i) => ({ n, i })).filter(({ n }) => n.kind === 'flesh' && abs(n.rest[0]) < n.r * .6), z = trunk.map(t => t.n.rest[2]), top = max(...z), low = max(min(...z), top - b.reach * 1.5), long = max(.1, top - low)
  const at = part => trunk.reduce((a, t) => abs(t.n.rest[2] - (top - long * part)) + abs(t.n.rest[1]) * .5 < abs(a.n.rest[2] - (top - long * part)) + abs(a.n.rest[1]) * .5 ? t : a).i
  // Every two suckers are two feet more, as in shore.rs: each steps by itself.
  const cells = b.is.cells, many = min(14, (cells.length > 7 ? 4 : 2) + Math.ceil(cells.filter(c => c.kind === 12).length / 2) * 2) / 2, rows = many < 2 ? [at(.45)] : Array.from({ length: many }, (_, n) => at(.1 + .74 * n / (many - 1)))
  b.legs = rows.flatMap((node, row) => [-1, 1].map(side => ({ node, side, row, foot: null, t: 1, air: false }))); b.legsOf = b.nodes
}
/** Draws and steps the legs of a body standing at `c.shown`; `first` is the number of its first ball. */
export function legs(stage, b, c, first, dt, fine, still) {
  if (!b.nodes.length || !b.nodes[0].p) return
  if (b.legsOf !== b.nodes) plan(b)
  const { right: R, head: F } = b, vel = c.pace || [0, 0, 0], fast = hypot(vel[0], vel[2]), f = unit([F[0], 0, F[2]]), g = floorAt(c.shown[0], c.shown[2]), tall = max(.5, c.shown[1] - g - (c.lift || 0)), hop = c.lift || max(0, tall - 3.4)
  const skin = mix(b.tint, b.other, .35), dark = mix(skin, [.12, .1, .12], .35)
  for (const [k, l] of b.legs.entries()) {
    const n = b.nodes[l.node]; if (!n || !n.p) continue
    const r = n.R || n.r * b.big, hip = [n.p[0] + R[0] * l.side * r * .62, n.p[1] - r * .3, n.p[2] + R[2] * l.side * r * .62], spread = r * .45 + tall * .12
    const rest = [hip[0] + R[0] * l.side * spread + vel[0] * .13, 0, hip[2] + R[2] * l.side * spread + vel[2] * .13], down = (x, z) => floorAt(x, z) + r * .16 + hop
    const twin = b.legs[k ^ 1], cross = b.legs[(k + 2) % b.legs.length], stride = .32 + tall * .24 + fast * .05
    if (!l.foot || hypot(l.foot[0] - hip[0], l.foot[2] - hip[2]) > tall * 2.2 + 2) { l.foot = [rest[0], 0, rest[2]]; l.t = 1 }
    if (l.t >= 1 && !still && hypot(l.foot[0] - rest[0], l.foot[2] - rest[2]) > stride && (!twin || twin.t >= .6) && (b.legs.length < 4 || cross.t >= 1 || cross.t < .4)) { l.t = 0; l.from = [...l.foot] }
    let up = 0; if (l.t < 1) { l.t = min(1, l.t + dt * (3.4 + fast * .55)); const e = smooth(l.t); l.foot = [l.from[0] + (rest[0] + vel[0] * .09 - l.from[0]) * e, 0, l.from[2] + (rest[2] + vel[2] * .09 - l.from[2]) * e]; up = sin(l.t * PI) * (.22 + tall * .22) }
    const foot = [l.foot[0], down(l.foot[0], l.foot[2]) + up, l.foot[2]], d = hypot(foot[0] - hip[0], foot[1] - hip[1], foot[2] - hip[2]), bone = max(tall * .62, d * .52), bend = sqrt(max(0, bone * bone - d * d / 4)), way = b.legs.length > 2 && l.row ? -1 : 1
    const knee = [0, 1, 2].map(i => (hip[i] + foot[i]) / 2 + (f[i] * way * .75 + R[i] * l.side * .5) * bend), thick = max(.16, r * .42), many = fine > 0 ? max(2, min(5, Math.ceil(bone / (thick * (fine > 1 ? 1.05 : 1.35))))) : 1; let last = first + l.node
    for (let q = 0; q < many; q++) { const e = (q + .55) / many; last = stage.add(...mix(hip, knee, e), thick * (1.12 - e * .3), ...skin, 0, last, -1, -1, -1, 0, 1, 0, 0) }
    for (let q = 1; q <= many; q++) { const e = q / many * .92; last = stage.add(...mix(knee, foot, e), thick * (.8 - e * .24), ...mix(skin, dark, e * .7), 0, last, -1, -1, -1, 0, 1, 0, 0) }
    const toe = plus(foot, f, thick * .45); last = stage.add(...toe, thick * .86, ...dark, 0, last, -1, -1, -1, 0, 1, 0, 0)
    if (fine > 1) for (const s of [-1, 0, 1]) stage.add(toe[0] + f[0] * thick * .62 + R[0] * s * thick * .5, toe[1] - thick * .3, toe[2] + f[2] * thick * .62 + R[2] * s * thick * .5, thick * .3, .95, .9, .8, 2, last, -1, -1, -1, ...f, 0)
  }
}
/** How a body carries itself here: it bobs as it steps, leans into a turn, sways in a dance, and lies down to sleep. */
export function carry(b, c, dt, time) {
  const was = c.stood || c.shown, v = [0, 1, 2].map(i => (c.shown[i] - was[i]) / max(dt, .001)); c.stood = [...c.shown]
  c.pace = c.pace ? mix(c.pace, v, min(1, dt * 9)) : [0, 0, 0]; const fast = hypot(c.pace[0], c.pace[2]), dance = c.marks & 32, song = c.marks & 16, sleep = (c.marks & 192) === 64
  c.swing = (c.swing || 0) + dt * (2.5 + fast * 1.15); const turn = Math.atan2(c.head[0], c.head[2]); let round = turn - (c.faced ?? turn); round = Math.atan2(sin(round), cos(round)) / max(dt, .001); c.faced = turn; c.roll = (c.roll || 0) + (max(-1, min(1, round * .16)) * min(1, fast / 5) - (c.roll || 0)) * min(1, dt * 7)
  let at = [...c.shown], head = [...c.head], right = [...c.right], beat = min(1, fast / 6)
  at[1] += abs(sin(c.swing * 1.5)) * .2 * beat; right[1] += -c.roll * .3 + sin(c.swing * 1.5) * .07 * beat; head[1] -= beat * .07
  if (c.surge) head[1] += .2 * c.surge
  if (dance) { const t = time * 8.5 + c.id, q = sin(t) * .6, x = head[0], z = head[2]; head = [x * cos(q) + z * sin(q), head[1] + .12 * sin(t * 2), z * cos(q) - x * sin(q)]; right = [head[2], sin(t) * .35, -head[0]]; at[1] += abs(sin(t)) * .5 }
  if (song) { head[1] += .34 + .12 * sin(time * 9); at[1] += .08 * sin(time * 9); b.chew = max(b.chew, .5 + .5 * sin(time * 18)) }
  if (sleep) { b.blink = -.05; at[1] += sin(time * 1.6 + c.id) * .05 }
  return [at, head, right]
}

// ---------------------------------------------------------------- what flies: notes, hearts, and black looks
const airs = [], HEART = [[-.16, .1, .19], [.16, .1, .19], [0, -.04, .19], [0, -.2, .13], [0, -.32, .07]], CROSS = [[-.2, .2, .1], [.2, -.2, .1], [.2, .2, .1], [-.2, -.2, .1], [0, 0, .13]], NOTE = [[0, 0, .17], [.13, .14, .06], [.13, .28, .06], [.13, .42, .06], [.22, .4, .07], [.3, .32, .06]]
const fly = (at, shape, colour, many, spread = .8) => { for (let n = 0; n < many && airs.length < 90; n++) airs.push({ at: plus(at, [(random() - .5) * spread, random() * .5, (random() - .5) * spread]), v: [(random() - .5) * 1.4, 1.5 + random() * .8, (random() - .5) * 1.4], shape, colour: typeof colour === 'function' ? colour() : colour, life: 1.6 + random() * .7, wait: n * .16, turn: random() * 6 }) }
const songs = []
export function air(stage, dt, time) {
  for (let n = airs.length - 1; n >= 0; n--) { const a = airs[n]; if ((a.wait -= dt) > 0) continue; a.life -= dt; if (a.life <= 0) { airs.splice(n, 1); continue } a.at = plus(a.at, a.v, dt); a.v = a.v.map((x, i) => i === 1 ? x * exp(-dt * .7) : x * exp(-dt * 1.1))
    const R = stage.right, U = stage.up, k = min(1, a.life * 2) * 1.35, sway = sin(time * 4 + a.turn) * .25; if (hypot(a.at[0] - stage.eye[0], a.at[1] - stage.eye[1], a.at[2] - stage.eye[2]) < 6) continue; for (const [x, y, r] of a.shape) stage.add(...plus(plus(a.at, R, (x + sway) * k), U, y * k), r * k, ...a.colour, 2, -1, -1, -1, -1, 0, 1, 0, 0) }
}
let how = {}, land = null, last = null
/** Each tribe has a voice of its own. */
const VOICE = [[523, 'triangle', [0, 4, 7, 12]], [392, 'sine', [0, 7, 5, 12]], [147, 'sawtooth', [0, 1, 0, 3]], [262, 'sine', [0, 3, 7, 10]], [784, 'triangle', [0, 2, 0, 5]], [440, 'triangle', [0, 5, 9, 12]]]
function voice(t, what, loud) {
  const [base, sort, tune] = VOICE[t] || VOICE[5], { tone } = how; if (loud < .02) return
  if (what === 9) tune.forEach((n, i) => { const f = base * 2 ** (n / 12); tone(f, f * 1.01, .3, .13 * loud, sort, i * .17); tone(f * 2, f * 2.01, .2, .04 * loud, 'sine', i * .17) })
  else if (what === 10) for (let i = 0; i < 6; i++) tone(i % 2 ? 210 : 120, i % 2 ? 150 : 60, .1, .16 * loud, 'triangle', i * .18)
  else if (what === 12) { tone(base * .35 + 60, 42, .6, .22 * loud, 'sawtooth'); tone(base * .3 + 45, 36, .7, .16 * loud, 'square', .03) }
}
export function begin(with_) { how = with_ }
/** Something seen on land. */
export function happens(what, at, A, a, b, own) {
  const t = A && A.body && A.body.is.line >= 4e9 && A.body.is.line < 4e9 + 5 ? A.body.is.line - 4e9 : 5, mine = a === own.id, top = [at[0], at[1] + (A && A.body ? A.body.reach * A.body.big * .8 + .4 : 1), at[2]], loud = own.at ? max(0, 1 - hypot(at[0] - own.at[0], at[2] - own.at[2]) / 34) * (mine ? 1 : b === 2 ? .35 : .8) : 0
  const c = t < 5 ? hue(TINTS[t], .9, .68) : [1, .9, .45]
  if (what === 9) { voice(t, 9, loud); fly(top, NOTE, () => mix(c, [1, 1, 1], random() * .5), mine ? 7 : 5) }
  else if (what === 10) { voice(t, 10, loud); how.spray([at[0], floorAt(at[0], at[2]) + .2, at[2]], 14, [.85, .74, .5], { speed: 3, size: .2, life: .8 }) }
  else if (what === 11) { how.sound('birth'); fly(top, HEART, [1, .5, .35], 2) }
  else if (what === 12) { voice(t, 12, loud); how.spray(top, 12, [1, .45, .2], { speed: 7, size: .22, life: .5 }); if (mine) { how.buzz('heavy') } }
  else if (what === 13) { fly(top, HEART, [1, .32, .45], b === 0 ? 2 : 4); if (loud > .3) { how.tone(660, 880, .16, .08 * loud, 'sine', .25); how.tone(880, 1320, .2, .07 * loud, 'sine', .38) } }
  else if (what === 14) { fly(top, CROSS, [1, .25, .12], 2); if (loud > .3) how.tone(180, 90, .3, .12 * loud, 'square', .2) }
  else if (what === 16) { const to = at, from = A && A.shown ? A.shown : at; for (let n = 1; n < 9; n++) how.spray(plus(from, [0, 1, 2].map(i => (to[i] - from[i]) * n / 8)), 3, [.55, 1, .2], { speed: 1.6, size: .3, life: .7 }); how.tone(700, 160, .25, .14 * loud, 'sawtooth') }
  else if (what === 17) { how.spray(top, 40, [1, .92, .55], { speed: 9, size: .3, life: 1.6 }); how.tone(520, 780, .7, .1 * loud, 'sine') }
  else if (what === 15) { how.spray(at, 30, [1, .9, .6], { speed: 7, size: .24, life: 1 }); if (loud > .1) how.tone(500, 90, .7, .16 * loud, 'triangle') }
}

// ---------------------------------------------------------------- the hand among the tribes
const ICON = {
  sing: '<path d="M9 18V5l10-2v12"/><ellipse cx="6.5" cy="18" rx="2.8" ry="2.2"/><ellipse cx="16.5" cy="15" rx="2.8" ry="2.2"/>',
  dance: '<circle cx="13" cy="4" r="2.1"/><path d="M4 7l5 2 4-1 3 3 4-3M12 9l-1 6-5 5M11 15l5 2 1 5"/>',
  gift: '<path d="M12 8c-5-3-9 1-7 7 1 4 4 6 7 4 3 2 6 0 7-4 2-6-2-10-7-7zM12 8c0-3 1-5 4-6"/>',
  roar: '<path d="M3 5c6 4 12 4 18 0-1 5-1 9 0 14-6-4-12-4-18 0 1-5 1-9 0-14zM7 7l1 4 2-3M17 7l-1 4-2-3M7 17l1-4 2 3M17 17l-1-4-2 3"/>',
  bite: '<path d="M4 4c1 7 3 9 8 9s7-2 8-9M7 5l1 5M12 6v7M17 5l-1 5M5 20c1-3 3-4 7-4s6 1 7 4"/>',
  spit: '<path d="M3 9c4-3 8-3 10 0s-1 7-4 7-6-3-6-7zM15 10h2M16 14l3 1M15 6l3-2M20 10h1.5M7 11h.1"/>',
  lull: '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.5 5.5l1.5 1.5M17 17l1.5 1.5M18.5 5.5L17 7M7 17l-1.5 1.5"/>',
}, NAMES = { sing: 'Петь', dance: 'Танцевать', gift: 'Подарить', roar: 'Рычать', bite: 'Кусать', spit: 'Плевать', lull: 'Светить' }
// What grows on a body gives it these; whoever has it not is told of it once, with the way to grow it.
const ORGAN = { bite: ['пасть', 'Нужна пасть'], spit: ['железа', 'Нужна железа'], lull: ['фонарь', 'Нужен фонарь'] }, knew = id => { try { return localStorage.getItem(`land-lack-${id}`) } catch { return 1 } }, know = id => { try { localStorage.setItem(`land-lack-${id}`, 1) } catch { /* no memory here */ } }
const icon = id => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">${ICON[id]}</svg>`
const row = el('div', 's-social'), ask = el('div', 's-ask'), moods = []; row.hidden = ask.hidden = true
for (const id of Object.keys(ICON)) { const b = el('button', `s-do s-do-${id}`); b.innerHTML = `${icon(id)}<span>${NAMES[id]}</span>${ORGAN[id] ? `<small>${ORGAN[id][0]}</small>` : ''}`; b.dataset.id = id; b.onpointerdown = e => { e.preventDefault(); how.wake(); if (b.classList.contains('lack')) { know(id); how.note(`${ORGAN[id][1]}: отрасти в редакторе`); how.say({ edit: 'open' }); return void (b.hidden = true) } how.say({ act: id }); how.buzz('light'); b.classList.remove('hit'); void b.offsetWidth; b.classList.add('hit') }; b.addEventListener('touchstart', e => e.preventDefault(), { passive: false }); row.append(b) }
document.body.append(row, ask)
/** What the page is told of the land, four times a second. */
export function told(me, was) {
  land = me.land || null; document.body.classList.toggle('land', !!land); if (!land) { row.hidden = ask.hidden = true; for (const m of moods) m.hidden = true; last = null; return }
  row.hidden = false; row.classList.toggle('far', !land.met)
  row.children[2].classList.toggle('off', !land.carry); const has = { bite: land.bite, spit: land.more.spit, lull: land.more.light }; for (const b of row.children) if (b.dataset.id in has) { const lack = !has[b.dataset.id]; b.classList.toggle('lack', lack); b.hidden = lack && !!knew(b.dataset.id) }
  befalls(land.more, was && was.land && was.land.more)
  for (const b of row.children) b.classList.toggle('want', !!land.talk && land.talk[1] === b.dataset.id)
  write($('stage'), land.title, { size: 3 }); $('wantText').textContent = land.goal
  const t = land.near ? land.tribes[land.near[1]] : null; $('fill').style.transform = `scaleX(${t ? max(0, min(1, t.feel / 80)) : land.rank / 7})`
  const friends = land.tribes.filter(t => t.done === 1).length, fear = land.tribes.filter(t => t.done === 2).length
  $('line').textContent = [`ступень ${land.rank} из 7`, `ног: ${land.more.feet}`, land.more.wings ? land.more.lent ? `крылья: ${land.more.lent} с` : 'крылья' : '', land.more.wet ? 'мокрый' : '', friends ? `друзей: ${friends}` : '', fear ? `прогнано: ${fear}` : '', land.follow ? `спутников: ${land.follow}` : '', land.carry ? 'несёшь плод' : '', me.auto ? 'живёт само' : ''].filter(Boolean).join(' · '); $('bay').textContent = '← В воду'; $('deed').hidden = true
  if (last && land.rank > last.rank) sign(land.title, `Суша, ступень ${land.rank}`, land.gives); else if (!last && land.rank === 1 && was) sign('Суша', 'Пять племён живут здесь', 'подойди к гнезду: на песню ответь песней')
  last = land
}
export function sign(name, small, text) { const box = $('rise'), c = el('canvas'); write(c, name, { colour: 'gold', size: name.length > 9 ? 3 : 4 }); box.replaceChildren(el('small', '', small), c, el('b', '', text)); box.hidden = true; void box.offsetWidth; box.hidden = false; clearTimeout(sign.t); sign.t = setTimeout(() => { box.hidden = true }, 3800); how.sound('grow') }
/** Where to go now: the nest of the best friend that is none yet. */
export function aim(own) { if (!land || !own.at) return null; const t = land.more.tale; if (t) { const to = t.to || (t.id === 'fire' && !land.more.wet ? POND : t.at); return to ? { at: [to[0], floorAt(...to) + 3, to[1]], name: t.to ? 'Домой' : t.id === 'fire' && !land.more.wet ? 'Вода' : t.name, far: hypot(to[0] - own.at[0], to[1] - own.at[2]) } : null } if (land.near) return null; let best = null, most = -1e9; land.tribes.forEach((t, n) => { if (t.done || t.fled) return; const at = nest(n), far = hypot(at[0] - own.at[0], at[2] - own.at[2]), worth = t.feel - far; if (worth > most) { most = worth; best = { at: [at[0], at[1] + 3, at[2]], name: t.name, far } } }); return best && best.far > 12 ? best : null }
/** Over the heads: the face and the bar of each tribe near, and what is asked. */
export function heads(stage, live, lead, all) {
  if (!land) return; plates(stage); let n = 0; const seen = new Set(), over = c => stage.where(c.shown[0], c.shown[1] + c.body.reach * c.big * .8 + .7, c.shown[2]), talks = land.talk && land.talk[0]
  for (const c of live) { const t = c.body.is.line - 4e9; if (n >= 5 || t < 0 || t > 4 || c === lead || c.gone || c.away > 34 || c.body.is.owned || seen.has(t) && c.id !== talks) continue; const [x, y, z] = over(c); if (z < 1 || y < 90 || x < 20 || x > innerWidth - 20) continue; seen.add(t)
    while (moods.length <= n) { const m = el('div', 's-mood'); m.innerHTML = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5"/><circle class="e" cx="8.4" cy="9.6" r="1.5"/><circle class="e" cx="15.6" cy="9.6" r="1.5"/><path/></svg><div><b></b><i><u></u></i></div>'; document.body.append(m); moods.push(m) }
    const m = moods[n++], is = land.tribes[t], k = is.feel / 100, face = k > .15 ? '#8dffa6' : k < -.15 ? '#ff8a70' : '#ffe08a'; m.hidden = false; m.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px) translate(-50%,-100%)`; m.style.setProperty('--face', face); m.querySelector('path').setAttribute('d', `M7.4 ${(15 - k * 1.5).toFixed(1)}Q12 ${(15 + k * 6).toFixed(1)} 16.6 ${(15 - k * 1.5).toFixed(1)}`); m.querySelector('b').textContent = is.done === 1 ? `${is.name} ♥` : is.fled ? `${is.name} боятся` : is.name
    const bar = m.querySelector('u'); bar.style.left = `${k < 0 ? 50 + k * 50 : 50}%`; bar.style.width = `${abs(k) * 50}%` }
  for (; n < moods.length; n++) moods[n].hidden = true
  const c = talks && all.get(talks); ask.hidden = !c || !c.shown || !c.body
  if (!ask.hidden) { // Whoever asks and is not on the page is pointed at from its edge.
    let [x, y, z] = over(c); const low = innerHeight - 330, off = z < 1 || x < 20 || x > innerWidth - 20 || y > low + 40; if (z < 1) { x = x < innerWidth / 2 ? innerWidth : 0; y = low } else y -= 44
    const X = max(44, min(innerWidth - 44, x)), Y = max(180, min(low, y)); ask.classList.toggle('side', off); ask.style.setProperty('--to', x < 20 ? '90deg' : x > innerWidth - 20 ? '-90deg' : '0deg'); ask.style.transform = `translate(${X.toFixed(1)}px,${Y.toFixed(1)}px) translate(-50%,-100%)`; ask.style.setProperty('--left', `${land.talk[2] / 27 * 100}%`); if (ask.dataset.id !== land.talk[1]) { ask.dataset.id = land.talk[1]; ask.innerHTML = icon(land.talk[1]) } }
}
/** A crown for a chief, a fruit in the mouth, and a stone under a totem. */
export function dress(stage, b, c, time) {
  const top = b.nodes[0]; if (!top || !top.p) return; const kind = c.marks & 192, r = top.R || .5, up = b.up
  if (c.lift > .4 || c.shown[1] - floorAt(c.shown[0], c.shown[2]) > 5 && kind !== 192) wings(stage, b, time)
  if (kind === 128) for (let k = 0; k < 5; k++) { const a = k / 5 * 6.283 + time * .3; stage.add(top.p[0] + sin(a) * r * .62, top.p[1] + r * 1.12 + (k % 2) * .08, top.p[2] + cos(a) * r * .62, r * .2, 1, .82, .3, 3) }
  if (kind === 192) { const x = c.shown[0], z = c.shown[2], g = floorAt(x, z), tall = c.shown[1] - g; let was = -1; for (let k = 0; k < 6; k++) was = stage.add(x, g + k * tall / 6.5, z, 1.25 - k * .1, ...mix([.55, .52, .48], [.75, .68, .5], k % 2 * .7), 6, was); stage.spark(...c.shown, -b.reach * b.big * 3.2, 1, .85, .4, .16 + .04 * sin(time * 2)) }
  if (c.marks & 8 && kind !== 192) { const p = plus(plus(top.p, b.head, r * 1.25), up, -r * .15); fruit(stage, p, .34) }
}
export function fruit(stage, p, r) { stage.add(...p, r, 1, .36, .26, 2, -1, -1, -1, -1, 0, 1, 0, .4); stage.add(p[0], p[1] + r * .95, p[2], r * .28, .4, .7, .25, 6) }
/** The hour as the light has it: how much of night, and of evening or morning. */
export function hour() { if (!land) return [0, 0]; const h = land.hour, bell = (at, wide) => max(0, 1 - abs(h - at) / wide); return [h > .84 ? smooth((h - .84) / .05) * smooth((1.005 - h) / .03) : 0, max(bell(.82, .1), bell(0, .07), bell(1, .04))] }

// ---------------------------------------------------------------- the land grows, and things befall it
/** Whether the ground is another since it was last drawn: then the island is made anew. */
export function regrown(now) { const to = now && now.more ? now.more.grown : 0; if (to === G) return false; G = to; return true }
/** How high the sea stands over the land, from 0 to 1 of six. */
export const flooded = () => land ? land.more.flood / 6 : 0
/** The wings: they open in the air and beat. */
function wings(stage, b, time) {
  const n = b.nodes[0], p = b.at, R = b.right, U = b.up, F = b.head, big = min(2.2, b.reach * b.big * .7 + .5), beat = sin(time * 11) * .75, c = mix(b.other, [1, 1, 1], .25); if (!n || !n.p) return
  for (const s of [-1, 1]) { let last = -1; for (let k = 1; k < 7; k++) { const out = k * .42 * big, up = sin(beat + .15) * out * .8 + .25, back = -k * k * .035 * big, at = [0, 1, 2].map(i => p[i] + R[i] * s * out + U[i] * up + F[i] * back); last = stage.add(...at, (.42 - k * .045) * big, ...mix(c, b.tint, k / 8), 0, last); if (k > 1) stage.add(...at.map((x, i) => x - F[i] * .5 * big), (.3 - k * .03) * big, ...c, 0, last) } }
}
const box = el('div', 's-show s-tale'), bar = el('div', 's-pips'); box.id = 'tale'; box.hidden = true; box.append(el('b'), el('i'), el('small'), bar); bar.append(el('i')); $('show').after(box)
/** What befalls the land now: its name, its clock, what to do, and how far it is done. */
function befalls(now, was) {
  const t = now.tale; if (!t) box.dataset.off = ''; box.hidden = !t || box.dataset.off === t.id; if (!t) return; box.dataset.of = t.id
  const [name, left, hint] = box.children, id = `${t.id}`; name.textContent = t.name; left.textContent = `${floor(t.left / 60)}:${String(t.left % 60).padStart(2, '0')}`; hint.textContent = t.many > 1 ? `${t.hint} · вместе: ${t.many}` : t.hint; bar.firstChild.style.transform = `scaleX(${t.part})`; bar.hidden = t.id === 'flood'
  if (!was || !was.tale || was.tale.id !== id) { how.sound('death'); how.buzz('heavy'); box.classList.remove('new'); void box.offsetWidth; box.classList.add('new') }
}
/** Draws it: fires, a spring, a giant, a trail and a lost child. */
export function tale(stage, time) {
  const t = land && land.more.tale; if (!t) return
  const y = (x, z) => floorAt(x, z)
  if (t.id === 'fire') for (const [n, [x, z, much]] of t.spots.entries()) { if (much <= 0) { stage.spark(x, y(x, z) + 1 + (time + n) % 2, z, -1.6, .6, .62, .65, .3); continue } const h = y(x, z), k = min(1.5, .7 + much); let last = -1; for (let q = 0; q < 5; q++) last = stage.add(x + sin(time * 7 + q * 1.3 + n) * .16 * q, h + .3 + q * .55 * k, z + cos(time * 6 + q + n) * .14 * q, (.75 - q * .13) * k, 1, .32 + q * .14, .08 + q * .04, 3, last); for (let q = 0; q < 6; q++) { const u = (time * .7 + q / 6 + n * .2) % 1; stage.spark(x + sin(q * 2.4 + time) * u, h + 2 + u * 5, z + cos(q * 2.4) * u, u < .5 ? .16 : -1.5 * u, 1, .6 - u * .4, .2, 1 - u) } stage.spark(x, h + 1.5, z, -5, 1, .45, .12, .4) }
  if (t.id === 'lost') for (const [n, [x, z]] of t.spots.entries()) for (const s of [-1, 1]) stage.spark(x + s * .3, y(x, z) + .12, z + s * .25, .24, 1, .85, .45, .6 + .4 * sin(time * 3 - n * .7))
  if (!t.at) return; const [x, z] = t.at, h = y(x, z)
  if (t.id === 'drought') { stage.add(x, h - .3, z, 1.1, .3, .75, .9, 8); for (let q = 0; q < 14; q++) { const u = (time * .8 + q / 14) % 1, a = q * 2.4; stage.spark(x + sin(a) * u * 1.8, h + .4 + sin(u * PI) * 2.2, z + cos(a) * u * 1.8, .17, .6, .95, 1) } stage.spark(x, h + 1, z, -5, .4, .8, 1, .35) }
  if (t.id === 'lost') { const hop = abs(sin(time * 6)) * .25, a = stage.add(x, h + .7 + hop, z, .5, 1, .8, .45, 0), f = land.more.tale.to ? unit([t.to[0] - x, 0, t.to[1] - z]) : [0, 0, 1], b = stage.add(x + f[0] * .5, h + 1.1 + hop, z + f[2] * .5, .42, 1, .86, .55, 0, a); for (const s of [-1, 1]) stage.add(x + f[0] * .85 - f[2] * s * .2, h + 1.25 + hop, z + f[2] * .85 + f[0] * s * .2, .16, .2, .5, .9, 1, b, -1, -1, -1, ...f, 0); stage.spark(x, h + 3, z, -3, 1, .85, .5, .35) }
  if (t.id === 'raid') { // the giant: a hill with a mouth
    const near = [0, 1, 2, 3, 4].map(nest).sort((a, b) => hypot(a[0] - x, a[2] - z) - hypot(b[0] - x, b[2] - z))[0], f = unit([near[0] - x, 0, near[2] - z]), s = [f[2], 0, -f[0]], c = [.42, .26, .4], sway = sin(time * 2) * .25, put = (r, u, a, size, col, kind = 0, by = -1, way = f, more = 0) => stage.add(x + s[0] * (r + sway) + f[0] * a, h + u, z + s[2] * (r + sway) + f[2] * a, size, ...col, kind, by, -1, -1, -1, ...way, more)
    let l = put(0, 3.4, 0, 2.7, c), tail = l; for (let k = 1; k < 5; k++) tail = put(sin(time * 2 - k) * .4 * k, 3 - k * .45, -k * 1.9, 2.3 - k * .42, mix(c, [.2, .12, .22], k / 5), 0, tail); const head = put(0, 5, 2.2, 1.9, mix(c, [.6, .35, .4], .4), 0, l); put(0, 4.4, 3.2, 1.25, [.4, .05, .08], 4, head)
    for (let k = 0; k < 7; k++) put((k - 3) * .38, 5.1 - abs(k - 3) * .1, 4.1, .2, [1, .96, .85], 2); for (const q of [-1, 1]) { put(q * .95, 6.3, 3, .55, [1, .75, .15], 1, head); for (const row of [1.2, -1.6]) { const step = max(0, sin(time * 4 + q * row)) * .7; put(q * 1.9, 1.7 + step, row, 1, c, 0, l); put(q * 2.1, .6 + step, row + .3, .85, [.25, .15, .25]) } }
    for (let k = 0; k < 6; k++) put(0, 6.1 - k * .45, .9 - k * 1.2, .45, [.95, .85, .7], 2) }
}
const signs = []
/** Whose ground it is: a heap of stones with a name on it, at the edge that rose by them. */
function plates(stage) {
  const all = land.more.grounds
  for (let n = 0; n < max(signs.length, all.length); n++) {
    let s = signs[n]; if (!s) { s = el('div', 's-plate'); document.body.append(s); signs.push(s) } const g = all[n]; if (!g) { s.hidden = true; continue }
    const a = n * 1.25 + .5, out = 78 + n * STEP, x = sin(a) * out, z = cos(a) * out, h = floorAt(x, z), [px, py, far] = stage.where(x, h + 3.6, z); s.hidden = far < 2 || far > 48; if (!s.hidden) { s.textContent = `Эту землю ${g[1] ? 'поднял' : 'подняли'}: ${g[0]}`; s.style.transform = `translate(${px.toFixed(1)}px,${py.toFixed(1)}px) translate(-50%,-100%)` }
  }
}
export function stones(stage) { if (land) for (const [n, g] of land.more.grounds.entries()) { const a = n * 1.25 + .5, out = 78 + n * STEP, x = sin(a) * out, z = cos(a) * out, h = floorAt(x, z); if (hypot(x - stage.eye[0], z - stage.eye[2]) > 90) continue; let l = -1; for (let k = 0; k < 4; k++) l = stage.add(x, h + .4 + k * .75, z, .95 - k * .16, .6, .56, .5, 6, l); stage.add(x, h + 3.3, z, .32, ...(g[1] ? [1, .82, .3] : [.6, .95, .8]), 3) } }
