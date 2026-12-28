// Above the land. A herd grown together is a mountain that walks, a mountain closed upon itself is a world, and a world
// throws spores to the stars. Each scale is drawn with the same balls as a cell, and going up is one look drawn back:
// what filled the page becomes a small part of the next. What is so is the server's (heights.rs, stars.rs); here is
// how it looks, and a few large buttons.
import { BACK_V, BALL_V, BALL_F, DOT_V, DOT_F, HEAD, WATER } from './gl.js'
import { ART, el, write } from './cards.js'
import { hue, mix } from './body.js'

const { sin, cos, min, max, abs, hypot, exp, floor, round, random, PI, sqrt, atan2 } = Math
const $ = id => document.getElementById(id)
const smooth = x => { x = max(0, min(1, x)); return x * x * (3 - 2 * x) }, unit = v => { const l = hypot(...v) || 1; return v.map(x => x / l) }, cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
/** Chance that is the same each time, by a number. */
const dice = n => { const x = sin(n * 127.1 + 11.7) * 43758.5453; return x - floor(x) }

const NIGHT = ['#0a0a2a', '#171746', '#2b2a6a', '#4a4668', '#2c2a48'], DAWN = ['#1a2450', '#3a4f8a', '#8a7ab0', '#4a7a4a', '#2f5a3a']
Object.assign(ART, {
  comet: [NIGHT, [21, 7, 4.4, '#d8fbff', 1], [21, 7, 2.6, '#ffffff', 1], [15, 11, 2.8, '#7fd0ff', 1], [10, 14, 2, '#5a9ae0', 2], [6, 17, 1.4, '#4a7ac0', 3], [5, 5, 1, '#fffbe0'], [26, 19, 1, '#fffbe0']],
  rescue: [DAWN, [15, 13, 8.5, '#2f7fc0'], [12, 11, 3.6, '#5fcf6a', 1], [18, 15, 3, '#5fcf6a', 1], [15, 5, 2.4, '#ffffff'], [24, 5, 2.2, '#ffd34d', 2], [6, 6, 1.2, '#ffd34d', 3]],
  spores: [NIGHT, [8, 8, 3.2, '#ffd34d', 1], [18, 12, 3.6, '#ffb35c', 2], [24, 5, 2.6, '#ffe98a', 3], [11, 18, 1.4, '#fffbe0', 1], [5, 13, 1, '#fffbe0', 2], [24, 18, 1, '#fffbe0', 3]],
  wind: [DAWN, [21, 9, 3.4, '#ffd34d', 1], [21, 9, 1.8, '#fffbe0', 1], [14, 8, 1.6, '#d8fbff', 2], [9, 7, 1.4, '#d8fbff', 2], [5, 7, 1, '#d8fbff', 2], [13, 14, 1.6, '#d8fbff', 3], [8, 15, 1.2, '#d8fbff', 3]],
  star: [NIGHT, [15, 11, 6, '#7a5a1a', 1], [15, 11, 4, '#ffd34d', 1], [15, 11, 2.2, '#ffffff', 1], [15, 2, 1, '#fffbe0', 1], [15, 20, 1, '#fffbe0', 1], [6, 11, 1, '#fffbe0', 1], [24, 11, 1, '#fffbe0', 1]],
})

// ---------------------------------------------------------------- light
// `murk` is how far out one is: 0 in the air of a valley, 1 among the stars. `blood` is how green the ground is,
// `night` how heavy the clouds, `top_` how far has been walked.
const AIR = WATER.slice(0, WATER.indexOf('float caustic')) + `
float caustic(vec2 p){ return 0.; }
float deep(vec3 v){ return clamp((noise(v.xy + v.z * .7) + noise(v.yz + v.x * .7 + 5.) + noise(v.zx + v.y * .7 + 9.)) * .633 - .45, 0., 1.); }
vec3 space(vec3 d){ float cloud = deep(d * 2.3 + 3.), band = exp(-pow(dot(d, normalize(vec3(.35, .8, -.45))) * 2.6, 2.));
  return vec3(.010, .014, .042) + vec3(.10, .045, .16) * cloud * cloud * band * 1.5 + vec3(.01, .06, .09) * deep(d * 4.1) * band; }
vec3 water(vec3 d){ // the sky without what is in it; below the skyline what the ground throws back
  float up = clamp(d.y, 0., 1.); vec3 c = mix(vec3(1., .86, .68), mix(vec3(.56, .8, .9), vec3(.17, .44, .78), smoothstep(.15, .9, up)), smoothstep(0., .34, up));
  c = mix(c, vec3(.44, .52, .58) * (.75 + .35 * up), night * .85); c = mix(mix(vec3(.42, .36, .24), vec3(.26, .42, .18), blood), c, smoothstep(-.55, .0, d.y));
  return mix(c, space(d), murk); }
float fog(float far){ float f = far * fogs; return (1. - exp(-f * f * 1.1)) * (1. - murk); }
`
const SKY_F = HEAD + `in vec2 uv; out vec4 o; uniform vec3 right, up, ahead; uniform vec2 lens; uniform float fine;` + AIR + `
void main(){
  vec3 d = normalize(ahead + right * uv.x * lens.x + up * uv.y * lens.y), c = vec3(0.);
  if (murk < .99) {
    if (d.y < 0.) { // the valley, dry or green, and a river along it
      float t = max(cam.y, .1) / -d.y; vec2 p = cam.xz + d.xz * t; p.y += top_; float big = noise(p * .05), mid = noise(p * .22), small = t < 90. ? noise(p * 1.7) : .5;
      vec3 dry = mix(vec3(.66, .5, .32), vec3(.8, .68, .45), mid), lush = mix(vec3(.2, .45, .14), vec3(.48, .66, .22), mid);
      vec3 g = mix(dry, lush, smoothstep(.62, .38, big * .6 + mid * .3 + .55 - blood)) * (.78 + .34 * small);
      float bank = abs(p.x - 24. + sin(p.y * .045) * 9.); g = mix(g, vec3(.28, .5, .3), smoothstep(7., 4., bank) * .7); g = mix(g, mix(vec3(.12, .42, .5), vec3(.7, .85, .85), .25 + .3 * noise(p * .8 + time * .6)), smoothstep(3.4, 2.8, bank));
      g *= 1. - smoothstep(13., 4., length(vec2(p.x, (p.y - top_) * .62))) * .42; g *= 1. - night * .4;
      c = mix(g, water(vec3(d.x, 0., d.z)), fog(t * .55));
    } else {
      c = water(d); vec2 q = d.xz / (d.y + .16); float cloud = noise(q * .8 + time * .012) * .55 + noise(q * 1.9 - time * .016) * .3 + noise(q * 4.3) * .15;
      cloud = smoothstep(.5 - night * .3, .8 - night * .15, cloud) * smoothstep(.02, .22, d.y); c = mix(c, mix(vec3(1., .97, .92), vec3(.36, .42, .5), night), cloud * .8);
      vec2 r = normalize(d.xz + 1e-4); for (float k = 0.; k < 3.; k++) { float ridge = .17 - k * .045 + .16 * noise(r * (3. + k * 2.) + k * 7.) + .035 * noise(r * 19. + k); c = mix(c, mix(mix(vec3(.5, .62, .74), vec3(.32, .46, .34), k * .5), water(vec3(d.x, .06, d.z)), .5 - k * .16), smoothstep(ridge, ridge - .012, d.y)); }
      c = mix(c, water(vec3(d.x, 0., d.z)), smoothstep(.085, .0, d.y) * .85);
      vec3 sun = normalize(vec3(.55, .42, .7)); float s = max(dot(d, sun), 0.); c += vec3(1., .82, .5) * (smoothstep(.9965, .998, s) + pow(s, 50.) * .4 + pow(s, 7.) * .14) * (1. - night);
    }
    if (night > .05) c += vec3(.5, .6, .7) * step(.965, hash(floor(vec2(uv.x * 110. + uv.y * 5., 3.)))) * smoothstep(.55, 1., fract(uv.y * 1.7 + time * 2.6 + hash(floor(vec2(uv.x * 110. + uv.y * 5., 9.))) * 7.)) * night * .35;
  }
  if (murk > .01) { // the dark, and the far stars that are nobody's
    vec3 s = space(d), v = d * 62., i = floor(v); float h = hash(i.xy + i.z * 7.31), near = smoothstep(.42, .0, length(fract(v) - .5)); s += mix(vec3(1., .82, .62), vec3(.7, .85, 1.), fract(h * 91.)) * step(.982, h) * near * (.45 + .4 * sin(time * (1. + h * 2.) + h * 400.));
    c = mix(c, s, murk);
  }
  c += (hash(gl_FragCoord.xy + fract(time)) - .5) * .012; o = vec4(c, 1.);
}`
/** A world as a ball: its lands and seas by its number, and the four tides it was given in place of a way to look. */
const PLANET = `} else if (kind == 9) {
    float T = wayo.x, W = wayo.y, A = wayo.z, Q = wayo.w, a = time * .012 + col.r * 40.; vec3 m = vec3(n.x * cos(a) + n.z * sin(a), n.y, n.z * cos(a) - n.x * sin(a)); bool near_ = small > 14.;
    float h = deep(m * 1.6 + col.r * 19.) * .62 + deep(m * 3.7 + 3.) * .28 + (near_ ? deep(m * 11.) * .1 : .05), sea = mix(.16, .66, W), wet = smoothstep(.012, -.012, h - sea);
    float grow = smoothstep(.0, .3, Q * 1.25 - deep(m * 5. + 8.) * .8) * smoothstep(.0, .06, h - sea + .05); vec3 land = mix(vec3(.78, .6, .37), vec3(.47, .34, .3), smoothstep(sea, sea + .35, h)); land = mix(land, mix(vec3(.13, .42, .16), vec3(.42, .66, .2), deep(m * 8.)), grow);
    land = mix(land, mix(vec3(.45, .16, .1), vec3(1., .45, .12), smoothstep(.55, .8, deep(m * 7.))), smoothstep(.66, .95, T) * .75);
    vec3 blue = mix(vec3(.02, .16, .36), vec3(.12, .52, .62), smoothstep(-.16, .0, h - sea)); blue = mix(blue, vec3(.08, .46, .34), Q * .35); out_ = mix(land, blue, wet);
    float edge = 1.04 - smoothstep(.46, .1, T) * 1.12, ice = smoothstep(edge - .05, edge + .03, abs(m.y) + (deep(m * 4.6 + 2.) - .5) * .22) * smoothstep(.02, .2, W); out_ = mix(out_, vec3(.88, .95, 1.) * (.9 + .12 * deep(m * 13.)), ice);
    float cloud = smoothstep(.74 - .26 * A, .95 - .1 * A, deep(m * 2.6 + vec3(time * .02, 0., 1.)) * .7 + deep(m * 6.5 - time * .015) * .36); out_ = mix(out_, vec3(1., .98, .95), cloud * .8);
    vec3 Sun = normalize(vec3(0., .5, 0.) - ahead * .62 - normalize(cross(vec3(0., 1., 0.), ahead)) * .72); float light = smoothstep(-.18, .55, dot(n, Sun)); vec3 dark = out_ * vec3(.05, .07, .13);
    if (near_) dark += vec3(.45, 1., .72) * smoothstep(.66, .92, deep(m * 46.)) * smoothstep(.35, .7, deep(m * 9. + 4.)) * (grow * (1. - ice) + wet * Q * .12) * 1.5 * (1. - cloud);
    out_ = mix(dark, out_ * (.2 + .8 * light), light); out_ += vec3(1., .95, .8) * pow(max(dot(reflect(d, n), Sun), 0.), 40.) * wet * (1. - ice) * .7;
    out_ += mix(mix(vec3(.3, .6, 1.), vec3(.4, 1., .75), Q * .5), vec3(1., .5, .28), smoothstep(.62, .9, T)) * rim * (.35 + A) * (.2 + .8 * light) * min(1., 420. / small); shine = 0.;
  } else { // a belly`
const lit = text => text.replace(WATER, AIR).replace('if (world.y < 0.) discard;', '').replace('} else { // a belly', PLANET).replace('fine > .5 ? 10 : 6', 'fine > .5 ? 15 : 9')
  .replace('base * .55 + vec3(.25, .5, .5)', 'base * .4 + vec3(.22, .2, .12)').replace('hot * core * (.42 + .14', 'hot * core * (.12 + .04').replace('base * (.3 + .72 * day * day) * lit;', 'base * (.38 + .8 * day * day) * vec3(1.06, 1., .9) * lit;')
  .replace('base * (.35 + .65 * g) * (.22 + .78 * day) * lit; shine *= .15; out_ += rim * tint * .35;', 'base * (.68 + .55 * g) * (.36 + .8 * day * day) * vec3(1.06, 1., .9) * lit; shine *= .06; out_ += rim * tint * .22;')
const round_ = text => text.replace(WATER, AIR).replace('min(where.w * .62, .55)', 'min(where.w * .55, 1.8)').replace('where.w * 1.05)', 'where.w * 1.01)').replace('smoothstep(.6, 3.5, z)', 'smoothstep(.08, .3, z)')

// ---------------------------------------------------------------- balls in a place of their own
let stage = null, sky = null, P = null
const FLAT = { o: [0, 0, 0], k: 1, X: [1, 0, 0], Y: [0, 1, 0], Z: [0, 0, 1] }
const at = (x, y, z) => { const { o, k, X, Y, Z } = P; return [0, 1, 2].map(n => o[n] + (X[n] * x + Y[n] * y + Z[n] * z) * k) }
const way = f => { const { X, Y, Z } = P; return [0, 1, 2].map(n => X[n] * f[0] + Y[n] * f[1] + Z[n] * f[2]) }
function ball(x, y, z, r, c, kind = 6, near = [], f = [0, 0, 1], more = 0) { const p = at(x, y, z), d = way(f), l = n => near[n] ?? -1; return stage.add(...p, r * P.k, ...c, kind, l(0), l(1), l(2), l(3), ...d, more) }
const spark = (x, y, z, size, c, a = 1) => stage.spark(...at(x, y, z), size * P.k, ...c, a)
/** A smaller place within this one: where, how large, which way is up in it and which way ahead. */
const within = (o, k, up, ahead) => { const Y = unit(up), X = unit(cross(Y, ahead)); return { o, k, X, Y, Z: cross(X, Y) } }
const planet = (p, r, seed, tides) => stage.add(...p, r, seed, 0, 0, 9, -1, -1, -1, -1, ...tides)

// ---------------------------------------------------------------- the mountain
const SPINE = [[-8.4, 3.6, 2.1], [-6.2, 4.7, 3], [-3.4, 5.8, 3.8], [-.2, 6.6, 4.3], [3, 6, 3.8], [5.8, 5.2, 3.1], [7.9, 5.4, 2.4]]
const TREES = Array.from({ length: 64 }, (_, n) => ({ on: 1 + floor(dice(n) * 5.4), a: (dice(n + 70) - .5) * 2.3, b: (dice(n + 140) - .5) * 1.5, r: .42 + dice(n + 210) * .5, tone: dice(n + 280) }))
const STAND = [0, 11, -.2]
// Where one stands there is a clearing, and nothing before the eye that begins there.
for (const t of TREES) if (t.on === 3 && abs(t.a) < .8) t.a = (t.a < 0 ? -1 : 1) * (.8 + abs(t.a) * .4)
/** One mountain as it stands in `P`: what it is made of, what it does, and how much of it is worth drawing. */
function mountain(is, time, dt, fine) {
  const asleep = is.what === 'sleep', walks = is.what === 'rain' && !is.drinks || is.what === 'go', beat = time * (walks ? 2.1 : .7) + (is.seed || 0), low = (is.low = (is.low || 0) + ((asleep ? 1 : 0) - (is.low || 0)) * min(1, dt * .8)) * 2, organs = is.organs || []
  const green = min(1, .3 + is.moss * .35), tone = mix(mix([.44, .4, .37], hue(is.hue, .45, .5), .3), [.3, .5, .2], green * .5), dark = mix(tone, [.2, .17, .16], .45), breath = 1 + sin(time * (asleep ? .9 : 1.5)) * .014
  const y0 = n => SPINE[n][1] - low + sin(beat + n * .8) * (walks ? .22 : .07), first = stage.n
  SPINE.forEach(([z, , r], n) => ball(sin(beat * .5 - n * .5) * (walks ? .35 : .1), y0(n), z, r * breath, n > 1 && n < 6 ? mix(tone, [.62, .58, .5], n % 2 * .15) : tone, 6, [n ? first + n - 1 : first + 1, n < 6 && n ? first + n + 1 : -1]))
  // The head looks about; asleep it lies on the ground.
  const turn = asleep ? .5 : sin(time * .31 + (is.seed || 0)) * .45, hy = y0(6) + .4 - low * 1.2 + sin(beat * 1.1) * .15, hz = 10.9, f = [sin(turn), 0, cos(turn)], side = [cos(turn), 0, -sin(turn)], hx = sin(turn) * 1.5
  const neck = ball(hx * .5, hy - .1, 9.6, 1.9, tone, 6, [first + 6]), head = ball(hx, hy + .2, hz, 1.95, mix(tone, [.6, .56, .5], .2), 6, [neck]), nose = ball(hx + f[0] * 1.6, hy - .45, hz + f[2] * 1.6, 1.25, dark, 6, [head])
  const on = (r, u, a) => [hx + side[0] * r + f[0] * a, hy + u, hz + side[2] * r + f[2] * a], blink = asleep ? 1 : sin(time * .9 + (is.seed || 0)) > .985 ? 1 : 0
  for (const s of [-1, 1]) {
    ball(...on(s * 1.15, 1.05, 1.15), .46, [.95, .72, .25], 1, [], unit([f[0] + s * side[0] * .45, .05, f[2] + s * side[2] * .45]), blink); if (organs[3]) ball(...on(s * .55, 1.75, .95), .3, [.4, .85, 1], 1, [], unit([f[0] + s * side[0] * .3, .3, f[2]]), blink)
    if (organs[4]) { let l = head; for (let k = 0; k < 3; k++) l = ball(...on(s * (1.6 + k * .55), 1.25 + k * .55 + sin(time * 2.2 + s) * .08 * k, -.5 - k * .15), .75 - k * .13, mix(tone, [.85, .6, .5], .35), 0, [l]) }
    if (organs[2]) for (let k = 0; k < 4; k++) ball(...on(s * (.85 + k * .12), -.9 + k * k * .14, 2 + k * .42), .3 - k * .055, [.96, .9, .78], 2, [], [0, 1, 0])
  }
  if (organs[1]) for (let k = 0; k < 5; k++) ball(...on(0, 1.9 + k * .42, .2 - k * .34), .34 + k * .1, mix([.9, .75, .45], [1, .9, .7], k / 5), 2, [], [0, .8, -.6]) // the horn it calls with
  if (organs[0]) { const k = .5 + .5 * sin(time * 2.4) ** 6; for (const s of [-1, 1]) { ball(s * 3.1, y0(4) - 1.2, 3.6, .85 + k * .1, [1, .42, .3], 3); spark(s * 3.7, y0(4) - 1.2, 3.8, -3 - k, [1, .4, .25], .2 + k * .2) } }
  // Legs like cliffs, that never hurry.
  for (let n = 0; n < 6; n++) { const s = n % 2 ? 1 : -1, row = floor(n / 2), z = [-5.6, 0, 5.4][row], step = walks ? beat + row * 2.1 + (s > 0 ? PI : 0) : 0, up = walks ? max(0, sin(step)) * .9 : 0, go = walks ? cos(step) * 1.1 : 0; let l = first + [1, 3, 5][row]; for (let k = 0; k < 3; k++) l = ball(s * (2.9 + k * .35 + low * .5), max(.7, 3.6 - low - k * 1.35 + up * (k + 1) / 3), z - go * (k + 1) / 3, 1.45 - k * .12, mix(tone, dark, (k + 1) / 3), 6, [l]) }
  let tail = first; for (let k = 0; k < 4; k++) tail = ball(sin(time * .8 - k * .6) * .4 * k, 3 - low * .8 - k * .45, -10 - k * 1.25, 1.4 - k * .28, mix(tone, dark, k / 4), 6, [tail])
  for (let n = 0; n < min(6, is.scars || 0); n++) ball((n % 2 ? 1 : -1) * 3.3, y0(2 + n % 3) + .2, -3 + n * 1.6, .55, [.55, .2, .16], 4)
  if (fine < 1) { for (let n = 0; n < 5; n++) ball(sin(n * 2.4), y0(1 + n) + SPINE[1 + n][2] * .85, SPINE[1 + n][0], 1.15, mix([.16, .4, .14], [.4, .6, .2], green), 6); return }
  // The forest grows on its back, and burns when it burns.
  const many = min(TREES.length, floor(9 + is.size * 7 + (is.leaf || 0) * 14)); is.grown = (is.grown ?? many) + (many - (is.grown ?? many)) * min(1, dt * .4)
  for (let n = 0; n < min(TREES.length, is.grown + 1); n++) { const t = TREES[n], [z, , r] = SPINE[t.on], pop = min(1, max(0, is.grown - n + .5)) * (t.on > 3 && abs(t.a) < .75 ? is.wood ?? 1 : 1), y = y0(t.on), x = sin(t.a) * cos(t.b), u = cos(t.a) * cos(t.b), w = sin(t.b), sway = sin(time * 1.2 + n) * .07, R = t.r * (.6 + .4 * is.size ** .3) * pop
    const fire = is.fire && t.on === 3, leaf = fire ? mix([1, .35, .08], [1, .8, .2], .5 + .5 * sin(time * 9 + n)) : mix(mix([.62, .56, .24], [.14, .42, .15], green), [.55, .7, .2], t.tone * .5)
    ball(x * r * 1.02, y + u * r * 1.02 + R * .5, z + w * r, .17, [.4, .28, .18]); const crown = ball(x * r * 1.05 + sway, y + u * r * 1.04 + R * 1.5, z + w * r, R, leaf, fire ? 3 : 6); if (fine > 1 && t.r > .62) ball(x * r * 1.05 + sway * 2, y + u * r * 1.04 + R * 2.4, z + w * r + .1, R * .65, mix(leaf, [.8, .9, .4], .15), fire ? 3 : 6, [crown])
    if (fire) spark(x * r + sway * 5, y + r + 2 + (time * 1.7 + n * .37) % 3, z + w * r, -1.1, [1, .5, .15], .45) }
  // Whoever lives there walks from the tail to the head and back.
  const live = min(14, (is.small || 0) + (is.riders || []).length * 2)
  for (let n = 0; n < live; n++) { const rider = (is.riders || [])[floor(n / 2)], c = rider ? hue(rider[2], .85, .6) : hue(dice(n) * 256, .6, .6), go = (time * .02 * (1 + dice(n)) + dice(n + 9)) % 2, along = (go > 1 ? 2 - go : go) * 4.6 + 1, k = floor(along), e = along - k, a = SPINE[k], b = SPINE[min(6, k + 1)], r = a[2] + (b[2] - a[2]) * e, lean = (dice(n + 33) - .5) * 1.5, z = a[0] + (b[0] - a[0]) * e, y = y0(k) + (y0(min(6, k + 1)) - y0(k)) * e + cos(lean) * r + .2 + abs(sin(time * 5 + n)) * .12, big = rider ? .3 : .22, dz = go > 1 ? -1 : 1
    const one = ball(sin(lean) * r, y, z, big, c, 0); ball(sin(lean) * r, y + big * .5, z + dz * big * 1.3, big * .72, mix(c, [1, 1, 1], .2), 0, [one]); ball(sin(lean) * r, y + big * .7, z + dz * big * 1.95, big * .24, [.05, .05, .08], 2) }
  if (asleep) for (let n = 0; n < 5; n++) { const k = (time * .22 + n / 5) % 1; spark(hx + 1.5 + sin(k * 7 + n) * .6, hy + 2 + k * 6, hz + 1, .5 * (1 - k) + .1, [.85, .95, 1], 1 - k) }
}

// ---------------------------------------------------------------- what is told
let how = {}, on = false, is = { moss: .5, size: 1, small: 2, hue: 90, what: 'stand' }, told = null, world = null, heaven = null, rev = 0, level = 0, goal = 1, reached = 0, asked = 0, star = null, burst = [], land = false, walked = 0, seen = null
const box = el('section', 'h-page'), touch = el('div', 'h-touch'), mist = el('div', 'h-mist'), head = el('div', 'h-head'), title = el('canvas'), under = el('span'), rail = el('nav', 'h-rail'), foot = el('div', 'h-foot'), said = el('p', 'h-said'), ask = el('p', 'h-ask'), bar = el('div', 's-pips h-bar'), ways = el('div', 'h-ways'), door = el('button', 's-bay h-door')
box.hidden = door.hidden = true; bar.append(el('i')); head.append(title, under); foot.append(said, ask, bar, ways); box.append(touch, mist, head, rail, foot); document.body.append(box); $('bay').after(door); rail.setAttribute('aria-label', 'Масштаб')
const NAMES = ['Лагуна', 'Гора', 'Мир', 'Небо'], steps = [3, 2, 1, 0].map(n => { const b = el('button', '', NAMES[n]); b.onclick = () => n ? climb(n) : down(); rail.append(b); return [n, b] })
const send = (what, more = {}) => { asked = performance.now(); how.say({ height: what, at: goal, rev, ...more }) }
const act = (what, more) => { how.buzz('light'); how.wake(); send(what, more) }

/** The sign of the way up, under the name: how many organs the herd has, and whether something waits above. */
export function sign(me) {
  const [organs, has, calls, names, done] = me.up || [0, 0, false, [], 0]; reached = has; land = !!me.land; steps[3][1].textContent = land ? 'Берег' : 'Лагуна'
  door.hidden = !(has || land || organs || how.free); door.classList.toggle('calls', !!calls || !has && organs >= 3 && done >= 100); door.names = names; door.organs = organs; door.done = done; door.ripe = organs >= 3 && done >= 100
  door.textContent = has ? `▲ ${has > 1 ? 'К миру' : 'К горе'}` : door.ripe ? '▲ Срастись в гору' : organs >= 3 ? `▲ Гора: дела для суши ${done}%` : `▲ Гора: органов ${organs} из 3`
}
door.onclick = () => { if (!reached && door.organs >= 3 && !door.ripe && !how.free) return how.note('Органы есть. Теперь помоги суше: пожары, гиганты, потопы. Каждое дело приближает гору', 7); if (!reached && !door.ripe && !how.free) return how.note(`Подружись с тремя племенами: каждое даст будущей горе орган.${door.names && door.names.length ? ` Уже есть: ${door.names.join(', ').toLowerCase()}` : ''}`, 7); open() }
export const active = () => on
/** Up, from wherever one is. */
export function open(to) {
  if (on) return; if (!reached && !door.ripe && !how.free) return void door.onclick()
  on = true; box.hidden = false; document.body.classList.add('up'); level = 0; star = null; look.yaw = 2.45; look.near = 1; how.hand(true); how.say({ l: 1 }); told = null; rev = heaven ? rev : 0; loosen(); $('sheet').hidden = true
  goal = min(to || max(1, reached), reached > 1 ? 3 : 1); if (!reached) { how.sound('birth'); send('rise') } else send('see'); draw()
}
/** Back to the body in the lagoon or on the beach: the look comes down through every scale. */
export function down() { goal = 0; star = null; draw(); how.sound('dash') }
function shut() { on = false; box.hidden = true; document.body.classList.remove('up'); how.hand(false); loosen() }
/** A body is drawn in another place: its cells must not spring there across the whole sea. */
function loosen() { const b = how.body(); if (b && b.nodes[0]) b.nodes[0].p = null }
function climb(n) { const most = told ? told.has > 1 ? 3 : 1 : 1; if (n > most && how.free) return send('rise'); if (n > most) return how.note(n === 2 || most < 2 ? 'Озелени четыре долины или срасти корни с другими горами: гора станет миром' : 'Сначала вырасти свой мир'); if (n === goal) return; goal = n; star = null; how.sound('dash'); send('see'); draw() }

export function begin(with_) { how = with_ }
/** For looking at each scale by itself, away from a server. */
export { climb as go, pick }
/** What the server says of the scale looked at. */
export function hear(now) {
  const was = told; told = now; reached = max(reached, now.has)
  if (now.mount) { const m = now.mount; is = Object.assign(is, m, { organs: now.organs, moss: m.moss / 100, leaf: m.share[m.at] / 100, fire: m.ways.some(w => w[0] === 'douse'), drinks: m.what === 'rain' && m.left < 7, till: performance.now() + m.left * 1000 }); if (seen && seen !== m.said) { how.sound(m.what === 'stand' ? 'grow' : 'tick') } seen = m.said }
  if (now.world) { const w = now.world, old = world; world = w; w.shown = old ? old.shown : w.tides.map(x => x / 100); if (old && w.tides[1] - old.tides[1] > 20) { burst.push({ comet: true, t: 0 }); how.sound('death') } }
  if (now.sky) { const s = now.sky; rev = s.rev; heaven = { ...(heaven || { stars: [], held: [], fits: [] }), ...s }; heaven.by = new Map(heaven.held.map(h => [h[0], h])); for (const f of s.flights) f.till = performance.now() + f[1] * 1000 }
  if (was && was.has < now.has) { how.sound('birth'); how.buzz('ok'); goal = min(goal + 1, now.has); send('see') }
  if (on) draw()
}
setInterval(() => { if (on && goal && performance.now() - asked > (goal === 3 ? 1900 : 900)) send('see') }, 250)

// ---------------------------------------------------------------- the words and the buttons
const plural = (n, one, few, many) => { const t = n % 100, l = n % 10; return t > 10 && t < 20 ? many : l === 1 ? one : l > 1 && l < 5 ? few : many }
const ICON = {
  rain: 'M7 14a4 4 0 010-8 5 5 0 019.6 1A3.6 3.6 0 0117 14M8 17l-1 3M12.5 17l-1 3M17 17l-1 3', sleep: 'M20 14A8 8 0 1110 4a6.5 6.5 0 0010 10z', go: 'M4 18l5-9 4 6 3-4 4 7M13 4h6v6M19 4l-6 6', join: 'M12 3v7M12 10c0 5-7 3-7 10M12 10c0 5 7 3 7 10M12 10v11', butt: 'M3 12h7M21 12h-7M7 8l4 4-4 4M17 8l-4 4 4 4', douse: 'M12 3c4 5 6 8 6 11a6 6 0 01-12 0c0-3 2-6 6-11z', burn: 'M12 21a6 6 0 01-6-6c0-4 4-5 4-11 4 2 8 6 8 11a6 6 0 01-6 6zM12 21c-2-2-1-4 0-5 1 1 2 3 0 5', host: 'M4 19c2-7 14-7 16 0M8 9a1.5 1.5 0 100-.1M15 8a1.5 1.5 0 100-.1M12 5a1.5 1.5 0 100-.1', shake: 'M5 9l3-4 3 8 3-8 3 8 2-4M5 19h14',
  warm: 'M12 7a5 5 0 100 10 5 5 0 000-10M12 1v3M12 20v3M1 12h3M20 12h3M4 4l2 2M18 18l2 2M20 4l-2 2M6 18l-2 2', cool: 'M7 18a4 4 0 010-8 5 5 0 019.6-1A4.5 4.5 0 0117 18z', wet: 'M12 3c4 5 6 8 6 11a6 6 0 01-12 0c0-3 2-6 6-11z', sow: 'M12 21v-9M12 12C5 12 4 7 4 4c6 0 8 3 8 8zM12 14c0-5 3-7 8-7 0 4-2 7-8 7z', throw: 'M4 20L20 4M20 4h-7M20 4v7M7 12l5 5',
}
const icon = id => ICON[id] ? `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${ICON[id]}"/></svg>` : ''
/** The buttons are made anew only when they are others: a finger on its way to one must find it there. */
function buttons(list) {
  const key = list.map(b => [b.id, b.label, b.hint, b.kind]).join('|'); if (ways.dataset.of !== key) { ways.dataset.of = key; ways.replaceChildren(...list.map(b => { const one = el('button', `h-do ${b.kind || ''}`); one.innerHTML = `<i></i>${icon(b.id)}`; one.append(el('b', '', b.label)); if (b.hint) one.append(el('small', '', b.hint)); return one })) }
  list.forEach((b, n) => { const one = ways.children[n]; one.onclick = b.then; one.disabled = !!b.off; if (b.fill !== undefined) one.firstChild.style.transform = `scaleY(${b.fill})` })
}
const sold = (id, label) => { const price = how.price(id); return price ? [{ id, label, hint: `${price}★`, kind: 'h-paid', then: () => how.offer(id) }] : [] }
const text = (node, words) => { if (node.textContent !== (words || '')) node.textContent = words || ''; node.hidden = !words }
function draw() {
  const at = goal || 0; for (const [n, b] of steps) { b.setAttribute('aria-current', n === at); b.classList.toggle('far', n > (reached > 1 ? 3 : 1)) }
  foot.hidden = !at; head.hidden = !at; if (!at) return
  write(title, NAMES[at], { size: 3 }); bar.hidden = at !== 1
  if (!told) { text(under, ''); text(said, reached ? '' : 'Стадо жмётся бок к боку и срастается…'); text(ask, ''); return buttons([]) }
  if (at === 1 && told.mount) return drawMount(told.mount)
  if (at === 2 && told.world) return drawWorld(told.world)
  if (at === 3 && heaven && told.sky) return drawSky()
  buttons([])
}
const DOES = { rain: ['Идёт к дождю', 'Пьёт дождь'], sleep: ['Спит, и лес растёт'], go: ['Идёт в новую долину'], join: ['Горы трутся боками, корни сплетаются'], butt: ['Горы упёрлись лбами'], douse: ['Гасит огонь мокрым мхом'], burn: ['Терпит огонь'], host: ['Звери лезут на спину'], shake: ['Отряхивается'] }
function drawMount(m) {
  const names = m.riders.map(r => r[0]); text(under, `${m.name} долина${names.length ? ` · на спине стадо: ${names.join(', ')}` : ''}`); text(said, m.said)
  const doing = DOES[m.what]; text(ask, m.ways.length ? m.ask : doing ? doing[m.drinks && doing[1] ? 1 : 0] : 'Осматривается'); bar.firstChild.style.transform = `scaleX(${m.near / 100})`; bar.dataset.words = `до мира: зелёных долин ${m.greened} из 4`
  if (m.near >= 100 && told.has < 2) return buttons([{ id: 'sow', label: 'Стать миром', kind: 'h-great', then: () => act('rise') }])
  buttons(m.ways.map(([id, label, hint], n) => ({ id, label, hint, then: () => { told.mount.ways = []; how.sound('dash'); act('choose', { n }); draw() } })))
}
const TIDE = [['warm', 'Греть', 0], ['cool', 'Тучи', 2], ['wet', 'Дождь', 1], ['sow', 'Сеять', 3]], GLOW = { warm: [1, .5, .2], cool: [.85, .9, 1], wet: [.3, .7, 1], sow: [.5, 1, .4] }
function drawWorld(w) {
  text(under, w.touches ? `касаний: ${w.touches}` : `касание вернётся через ${w.next} с`); text(ask, w.words); text(said, w.ill ? '' : told.spores ? `Созрело спор: ${told.spores}. Пора бросать к звёздам` : w.ripens ? `Спора созреет: ${w.ripe}%` : 'Споры зреют, когда жизни много')
  buttons([...TIDE.map(([id, label, n]) => ({ id, label, kind: `h-tide h-${id}`, fill: w.tides[n] / 100, off: !w.touches, then: () => { burst.push({ colour: GLOW[id], t: 0 }); how.sound(id === 'sow' ? 'birth' : 'deal'); act(id) } })), ...(told.spores ? [{ id: 'throw', label: 'К звёздам', hint: `спор: ${told.spores}`, kind: 'h-great', then: () => climb(3) }] : []), ...(w.ill ? sold('rescue', 'Спасти мир') : []), ...(w.comet ? sold('comet', 'Комета') : [])])
}
const LIKE = [['жарко', 'холодно'], ['светло', 'темно'], ['много воды', 'сухо'], ['всё тяжёлое', 'всё лёгкое'], ['ядовито', 'чистый воздух']], chance = f => f > 55 ? 'приживётся охотно' : f > 25 ? 'как повезёт' : 'скорее погибнет'
const like = s => { const all = s.map((x, n) => [abs(x - 128), LIKE[n][x > 128 ? 0 : 1]]).sort((a, b) => b[0] - a[0]).filter(x => x[0] > 30); return all.length ? all.slice(0, 3).map(x => x[1]).join(', ') : 'всего в меру' }
function drawSky() {
  const h = heaven, s = star !== null && h.stars[star], fly = h.flights.length; text(under, `${h.mine ? `твоих звёзд: ${h.mine}` : 'одно небо на всех'}${told.spores ? ` · спор: ${told.spores}` : ''}${fly ? ` · летит: ${fly}` : ''}`)
  if (!s) {
    const best = h.fits.reduce((a, f, n) => { const held = h.by.get(n); return f > (h.fits[a] ?? -1) && !(held && (held[1].length > 3 || held[1].some(l => l[3]))) ? n : a }, 0), m = h.mutants[h.mutants.length - 1]
    text(said, m ? `Мутант со звезды ${m[0]}: ${m[1]}` : ''); text(ask, 'Коснись звезды. Приживётся ли спора, решат твоё тело, твой мир и отбор на месте')
    return buttons([...(h.owed ? [{ id: 'gather', label: 'Собрать', hint: `${h.owed} ДНК`, kind: 'h-great', then: () => { how.sound('grow'); act('gather') } }] : []), ...(m ? [{ id: 'wear', label: 'Надеть', hint: m[1], kind: 'h-great', then: () => { act('wear', { n: h.mutants.length - 1 }); down() } }] : []), { id: 'throw', label: 'Где примут', hint: 'покажи звезду', then: () => pick(best) }, ...(fly ? sold('wind', 'Ветер') : []), ...(told.spores ? [] : sold('spores', 'Дождь спор')), ...(h.mine ? sold('star', 'Имя звезды') : [])])
  }
  const held = h.by.get(star), flight = h.flights.find(f => f[0] === star), lines = held ? held[1] : [], mine = lines.find(l => l[3])
  text(said, `${held && held[2] ? `Звезда «${held[2]}», прежде ${s[0]}` : s[0]}: ${like(s[2])}`)
  text(ask, flight ? `Спора в пути: ещё ${clock((flight.till - performance.now()) / 1000)}` : lines.length ? `${lines.map(l => `${l[3] ? 'твой род' : l[0][0]}: ${l[1]}${l[2] ? '' : ', ещё не прижился'}`).join(' · ')}${mine ? `. Поколение ${mine[4]}` : ''}` : `Здесь никого. Твоя спора ${chance(h.fits[star] || 0)}`)
  const full = lines.length > 3 && !mine
  buttons([{ id: 'back', label: 'Всё небо', then: () => { star = null; draw() } }, ...(told.spores ? [{ id: 'throw', label: full ? 'Мест нет' : 'Бросить', hint: `лететь ${max(1, round(s[3] / 60))} мин`, kind: 'h-great', off: full, then: () => { how.sound('dash'); how.buzz('heavy'); burst.push({ colour: [1, .85, .4], t: 0 }); act('throw', { n: star }) } }] : sold('spores', 'Дождь спор')), ...(flight ? sold('wind', 'Ветер') : [])])
}
const clock = s => `${floor(max(0, s) / 60)}:${String(floor(max(0, s) % 60)).padStart(2, '0')}`
function pick(n) { star = n; how.sound('tick'); how.buzz('light'); draw() }

// ---------------------------------------------------------------- the hand: turn, draw near, tap a star
const look = { yaw: 2.45, tilt: -.2, near: 1, idle: 9, on: null, dist: 0 }, fingers = new Map(); let moved = 0, spread = 0
touch.addEventListener('pointerdown', e => { how.wake(); fingers.set(e.pointerId, [e.clientX, e.clientY]); moved = fingers.size > 1 ? 99 : 0; spread = 0; try { touch.setPointerCapture(e.pointerId) } catch { /* it has left */ } })
touch.addEventListener('pointermove', e => {
  const p = fingers.get(e.pointerId); if (!p) return; const dx = e.clientX - p[0], dy = e.clientY - p[1]; fingers.set(e.pointerId, [e.clientX, e.clientY]); moved += hypot(dx, dy); look.idle = 0
  if (fingers.size > 1) { const [a, b] = [...fingers.values()], wide = hypot(a[0] - b[0], a[1] - b[1]); if (spread) look.near = max(.45, min(1.5, look.near * spread / wide)); spread = wide; return }
  if (moved > 6) { look.yaw -= dx * .007; look.tilt = max(-1.2, min(goal === 1 ? -.04 : .9, look.tilt - dy * .005)) }
})
for (const what of ['pointerup', 'pointercancel']) touch.addEventListener(what, e => {
  if (!fingers.delete(e.pointerId) || what === 'pointercancel' || moved > 9 || goal !== 3 || level < 2.9 || !heaven || !stage) return
  let best = 46, n = null; for (const [k, s] of heaven.stars.entries()) { const [x, y, z] = stage.where(...s[1]), off = hypot(x - e.clientX, y - e.clientY) + z * .1; if (z > 0 && off < best) { best = off; n = k } }
  if (n !== null) pick(n); else if (star !== null) { star = null; draw() }
})
touch.addEventListener('wheel', e => { look.near = max(.45, min(1.5, look.near * exp(e.deltaY * .001))) }, { passive: true })

// ---------------------------------------------------------------- each frame
const SPOT = unit([.12, .9, .42]), HOME = .07, SMALL = .055
const lerp = (a, b, e) => a.map((x, n) => x + (b[n] - x) * e)
/** How far off the eye must be for something of this size to fill the page. */
const fits = (r, half) => r * 1.18 / min(half, half * innerWidth / innerHeight)
function eye(target, dist, tilt, half) {
  const yaw = look.yaw, ahead = [sin(yaw) * cos(tilt), sin(tilt), cos(yaw) * cos(tilt)], right = [cos(yaw), 0, -sin(yaw)], up = cross(ahead, right), wide = innerWidth > innerHeight, lift = foot.hidden ? 0 : wide ? -.09 : -.13
  const e = [0, 1, 2].map(n => target[n] - ahead[n] * dist + up[n] * dist * lift); return [e, right, up, ahead]
}
/** The valley and the mountain in it; `body` is the creature on its back, seen while the look is near it. */
function valley(time, dt, fine, body, near) {
  P = FLAT; mountain(is, time, dt, fine)
  if (fine > 0) {
    const green = (is.green || [])[is.at] / 100 || 0
    for (let n = 0; n < 26; n++) { const s = n % 2 ? 1 : -1, x = s * (13 + dice(n) * 32), z = ((dice(n + 50) * 130 - walked) % 130 + 130) % 130 - 62; if (x > 13 && x < 36 && abs(x - 24 + sin((z + walked) * .045) * 9) < 6) continue; if (dice(n + 90) > .25 + green) { ball(x, .2, z, .5 + dice(n + 3) * .9, [.55, .48, .4]); continue } const r = .8 + dice(n + 20) * .9; ball(x, .7, z, .28, [.4, .28, .18]); const a = ball(x, 1.4 + r * .6, z, r, mix([.2, .45, .15], [.5, .66, .22], dice(n + 7))); ball(x + .2, 1.7 + r * 1.5, z, r * .66, mix([.24, .5, .18], [.6, .75, .3], dice(n + 8)), 6, [a]) }
    // The other mountains of this valley and the next, and the one met.
    const face = is.with && (is.what === 'join' || is.what === 'butt' || (is.ways || []).some(w => w[0] === 'join')), close = is.what === 'join' || is.what === 'butt'; is.come = (is.come || 0) + ((close ? 1 : face ? .55 : 0) - (is.come || 0)) * min(1, dt * .9)
    if (is.with && face) is.guest = Object.assign(is.guest || { seed: 2 }, { hue: is.with[2], moss: .8, size: 1.5, small: 0, organs: [0, 1, 1, 0, 1], what: 'go' }); else if (is.come < .03) is.guest = null
    if (is.guest) { const push = is.what === 'butt' ? sin(time * 3) * .5 : 0; P = within([0, 0, 58 - is.come * 32 + push], .92, [0, 1, 0], [0, 0, -1]); mountain(is.guest, time, dt, 1); P = FLAT; if (is.what === 'join') for (let n = 0; n < 12; n++) { const a = n * .52 + time * .3; ball(sin(a) * 1.6, .6 + n * .55, 13.4 + cos(a) * .9, .3, mix([.4, .28, .18], [.4, .6, .2], n / 12)) } }
    for (const [n, o] of (is.others || []).entries()) { if (is.guest && is.with && o[0][0] === is.with[0]) continue; const far = (is.herd || (is.herd = new Map())), one = far.get(n) || { seed: n * 3 + 1 }; far.set(n, Object.assign(one, { hue: o[0][2], moss: .7, size: o[2], what: 'stand' })); P = within([n % 2 ? -40 : 46, 0, 26 + n * 15], .8, [0, 1, 0], [n % 2 ? .6 : -.7, 0, -.6]); mountain(one, time, dt, 0); P = FLAT }
    if (is.drinks) for (let n = 0; n < 24; n++) { const k = (time * 1.4 + dice(n)) % 1; spark((dice(n + 5) - .5) * 9, 16 - k * 9, (dice(n + 9) - .5) * 17, .16, [.7, .9, 1], .9) }
  }
  if (body && near > .02) { const r = max(.6, body.reach); body.big = .62 / r; body.gaze = null; body.side = 0; body.ghost = 0; body.move([STAND[0], STAND[1] + .2 + sin(time * 1.4) * .04, STAND[2]], unit([sin(look.yaw + 2.4), .06, cos(look.yaw + 2.4)]), [1, 0, 0], body.phase, .25, dt); body.draw(stage, 2, time) }
}
/** The world, all of it one ball, with the mountain it was still walking on it, and spores on their stalks. */
function globe(time, dt, k, o, fine) {
  P = { ...FLAT, o, k }; const w = world, t = w ? w.shown : [.5, .5, .5, .25]; if (w) w.shown = lerp(w.shown, w.tides.map(x => x / 100), 1 - exp(-dt * 1.1)); planet(o, 9 * k, .37, t); if (fine < 1) return
  const home = P; P = within(at(...SPOT.map(x => x * 8.93)), SMALL * k, SPOT, [.4, -.4, 1]); mountain(is, time, dt, fine > 1 ? 1 : 0)
  for (let n = 0; n < 5; n++) { const v = unit([dice(n + 2) - .5, dice(n + 12) * .9 - .25, dice(n + 22) - .5]); P = within([0, 1, 2].map(i => o[i] + v[i] * 8.95 * k), .034 * k, v, [dice(n), .3, .8]); mountain({ hue: dice(n + 4) * 256, moss: t[3], size: 1, what: 'stand', seed: n * 2, low: .4 }, time, dt, 0) }
  P = home; const spores = told ? told.spores : 0, ripe = w ? w.ripe / 100 : 0
  for (let n = 0; n <= min(6, spores); n++) { const done = n < spores, size = done ? 1 : ripe, a = n * 1.05 + 2.2, v = unit([cos(a), .32 + (n % 2) * .3, sin(a)]); if (size < .06) continue; let l; for (let q = 0; q < 6; q++) { const h = 8.8 + q * .5 * size, bend = sin(time * .8 + n) * .05 * q; l = ball(v[0] * h + bend, v[1] * h + q * q * .02, v[2] * h, .3 - q * .025, mix([.2, .5, .25], [.7, .85, .4], q / 6), 6, q ? [l] : []) }
    const h = 8.8 + 3.1 * size, p = [v[0] * h, v[1] * h + .5, v[2] * h], beat = 1 + .08 * sin(time * 3 + n); ball(...p, (.25 + .5 * size) * beat, done ? [1, .8, .3] : [.8, .7, .35], done ? 3 : 0, [l]); if (done) { spark(...p, -3.2 * beat, [1, .7, .25], .4); for (let q = 0; q < 4; q++) spark(p[0] + cos(time * 1.3 + q * 1.57) * 1.1, p[1] + sin(time * 1.7 + q) * .5, p[2] + sin(time * 1.3 + q * 1.57) * 1.1, .12, [1, .95, .7]) } }
  for (let n = 0; n < 40 * t[3]; n++) { const a = dice(n) * 6.28 + time * .05 * (1 + dice(n + 5)), u = dice(n + 60) * 1.6 - .8, r = 9.7 + sin(time * .5 + n) * .4, f = sqrt(1 - u * u); spark(cos(a) * f * r, u * r, sin(a) * f * r, .07, [.7, 1, .75], .8) }
  const m = time * .1; ball(cos(m) * 15.5, 3 + sin(m) * 3, sin(m) * 15.5, 1.05, [.7, .68, .64])
  for (const b of burst) { if (b.comet) { const e = smooth(b.t / 1.3), p = lerp([26, 20, 12], [4, 6, 5.6], e); if (b.t < 1.3) for (let q = 0; q < 16; q++) spark(p[0] + q * .8, p[1] + q * .55, p[2] + q * .3, q ? -(2.6 - q * .13) : 1.2, [.6, .9, 1], 1 - q / 17); else for (let q = 0; q < 60; q++) { const v = unit([dice(q) - .3, dice(q + 60) - .2, dice(q + 120) - .3]), r = (b.t - 1.3) * (3 + dice(q) * 5); spark(4 + v[0] * r, 6 + v[1] * r, 5.6 + v[2] * r, .3, [.9, .97, 1], max(0, 1 - (b.t - 1.3) / 1.4)) } } else for (let q = 0; q < 46; q++) { const a = dice(q) * 6.28 + b.t * 2, u = dice(q + 80) * 1.8 - .9, f = sqrt(1 - u * u), r = 9.3 + b.t * 1.6; spark(cos(a) * f * r, u * r, sin(a) * f * r, -1.1, b.colour, max(0, .5 - b.t * .3)) } }
}
/** The sky: every star in its place, whoever lives there in the colour of their line, and the spores on their way. */
function stars(time) {
  P = FLAT; if (!heaven) return
  for (const [n, s] of heaven.stars.entries()) { const [x, y, z] = s[1], heat = s[2][0] / 255, c = heat > .5 ? mix([1, .95, .85], [1, .42, .22], heat * 2 - 1) : mix([.45, .65, 1], [1, .95, .85], heat * 2), held = heaven.by.get(n), glow = .8 + .2 * sin(time * (1 + dice(n)) + n)
    if (!held || !held[1].length) { spark(x, y, z, .2 + s[2][1] / 255 * .2, c, glow); spark(x, y, z, -1.5, c, .2 * glow); continue }
    const count = held[1].reduce((a, l) => a + l[1], 0) / 24, r = .3 + .12 * min(1, count) + (n === star ? .12 : 0); planet(s[1], r, dice(n), [heat, s[2][2] / 255, s[2][4] / 255, min(1, count)]); spark(x, y, z, -r * 4.5, c, .22)
    held[1].forEach((l, k) => { const o = hue(l[0][2], .9, .62); for (let q = 0; q < min(8, 1 + l[1] / 3); q++) { const a = time * (.5 + k * .13) + q * .785 + k; spark(x + cos(a) * r * (1.7 + k * .35), y + sin(a * 2) * .06, z + sin(a) * r * (1.7 + k * .35), l[3] ? .1 : .075, l[3] ? [1, .87, .4] : o) } }); if (held[2]) for (let q = 0; q < 5; q++) spark(x + (q - 2) * .22, y + r + .35 + (q % 2 ? 0 : .16), z, .09, [1, .85, .35]) }
  if (star !== null && heaven.stars[star]) { const [x, y, z] = heaven.stars[star][1]; for (let q = 0; q < 20; q++) { const a = q * .314 + time * .7; spark(x + cos(a) * 1.25, y + sin(a) * .35, z + sin(a) * 1.25, .06, [1, .93, .65]) } }
  for (const f of heaven.flights) { const s = heaven.stars[f[0]]; if (!s) continue; const e = max(0, min(1, 1 - (f.till - performance.now()) / 1000 / f[2])), p = q => s[1].map((x, i) => x * q + (i === 1 ? sin(q * PI) * 2 : 0)); for (let q = 0; q < 26; q++) spark(...p(q / 25), .045, [.9, .8, .5], q / 25 < e ? .25 : .7); spark(...p(e), .24, [1, .9, .5]); spark(...p(e), -1.8, [1, .7, .3], .55); for (let q = 1; q < 7; q++) spark(...p(max(0, e - q * .006)), .16 - q * .018, [1, .8, .4], .8) }
}
/** Draws the scale one is at, or what lies between two: called in place of the sea. */
export function frame(on_, time, dt) {
  stage = on_; if (!sky) sky = { back: stage.program(BACK_V, SKY_F), ball: stage.program(round_(BALL_V), lit(BALL_F)), dot: stage.program(round_(DOT_V), DOT_F), ground: () => { } }
  // Not to the next scale before it is told what is there.
  const ready = level < goal ? level < 1 ? !!is.share : level < 2 ? !!world : !!heaven : true, v = ready ? max(-.55, min(.55, (goal - level) * 1.6)) : 0; level += (abs(goal - level) < .004 ? goal - level : (v + Math.sign(v) * .05) * (goal ? 1 : 1.7) * dt); if (abs(goal - level) < .003) level = goal
  if (!goal && level <= .02) return shut()
  look.idle += dt; if (look.idle > 3) look.yaw += dt * (goal === 3 ? .018 : .035); for (const b of burst) b.t += dt; burst = burst.filter(b => b.t < (b.comet ? 2.8 : 1.7))
  const half = Math.tan(innerHeight > innerWidth ? .58 : .46), fine = stage.fine > .5 ? 2 : 1, was = [stage.isle, stage.air, stage.top, stage.close, stage.ghost], body = how.body(); if (body) is.hue = body.is.hue
  const scene1 = () => goal === 1 && level > .6 && level <= 1 ? 1 : 0, wide = innerWidth > innerHeight ? 1.2 : 1, D1 = max(28, fits(8.6, half)) * look.near * (1 + .75 * smooth(is.come || 0)), D2 = wide * fits(10.4, half) * look.near, D3 = fits(12.5, half) * look.near, M = [0, 6, 13 * smooth(is.come || 0)], walks = is.what === 'go' || is.what === 'rain' && !is.drinks; if (walks) walked += dt * 3.2
  is.wet = (is.wet || 0) + ((is.drinks || is.rain && is.rain.includes(is.at) ? .8 : 0) - (is.wet || 0)) * min(1, dt * .7); is.lush = (is.lush || 0) + (((is.green || [])[is.at] || 0) / 100 - (is.lush || 0)) * min(1, dt * .5)
  // A quarter of the way the former whole only grows smaller; then it is seen as a part of the larger.
  const f = level - 1, far = 1.7, meet = scene1() * smooth(is.come || 0); is.wood = smooth((level - .25) * 2); if (meet > .02 && look.idle > .8) look.yaw += atan2(sin(1.35 - look.yaw), cos(1.35 - look.yaw)) * (1 - exp(-dt * 1.6))
  let scene = 1, target, dist, tilt = look.tilt, out = 0, mild = 0, small = false
  if (level <= 1) { const e = smooth(level); target = lerp([STAND[0], STAND[1] + .5, STAND[2]], M, smooth(level * 1.3 - .3)); dist = 4.6 * (D1 / 4.6) ** e; small = level < .9 }
  else if (level < 1.28) { const e = f / .28; target = M; dist = D1 * far ** e; mild = smooth(e) }
  else if (level <= 2) { const e = (level - 1.28) / .72; scene = 2; const spot = SPOT.map(x => x * 8.93 + x * 6 * SMALL); const d0 = D1 * far * SMALL; dist = d0 * (D2 / d0) ** smooth(e); target = lerp(spot, [0, 0, 0], max(0, min(1, (dist - d0) / (D2 - d0)))); mild = 1 - smooth(e * 3.2); out = smooth(e * 2.2) ; tilt = look.tilt + (-.98 - look.tilt) * (1 - smooth(e)) }
  else { const e = level - 2; scene = 3; const d0 = D2 * HOME, s = star !== null && heaven && heaven.stars[star]; look.on = lerp(look.on || [0, 0, 0], s ? s[1] : [0, 0, 0], 1 - exp(-dt * 2.2)); look.dist = (look.dist || 1) + ((s ? .12 : 1) - (look.dist || 1)) * (1 - exp(-dt * 1.8)); tilt = look.tilt - .34 * smooth(e); target = look.on.map(x => x * smooth(e)); dist = d0 * (D3 * look.dist / d0) ** smooth(e); out = 1 }
  if (level <= 2) look.on = null
  if (scene === 1 && tilt > -.05) tilt = -.05
  stage.isle = sky; stage.air = { night: scene === 1 ? is.wet : 0, blood: scene === 1 ? is.lush : .5, murk: out }; stage.top = walked % 1000; stage.close = .01; stage.ghost = 0
  const view = eye(target, dist, tilt, half); if (scene === 1) view[0][1] = max(1.2, view[0][1]); stage.begin(...view, half)
  if (scene === 1) valley(time, dt, fine, small ? body : null, 1 - level)
  else if (scene === 2) globe(time, dt, 1, [0, 0, 0], level < 1.8 ? fine : 1)
  else { stars(time); if (level < 2.75) globe(time, dt, HOME, [0, 0, 0], level < 2.4 ? 1 : 0); else { P = FLAT; planet([0, 0, 0], 9 * HOME, .37, world ? world.shown : [.5, .5, .5, .5]); spark(0, 0, 0, -2.6, [.5, 1, .8], .3); if (told && told.spores) for (let n = 0; n < told.spores; n++) spark(cos(time + n * 1.05) * .75, .2, sin(time + n * 1.05) * .75, .1, [1, .85, .4]) } }
  mist.style.opacity = mild.toFixed(3); stage.end(time, scene === 1 ? 150 : 400);
  [stage.isle, stage.air, stage.top, stage.close, stage.ghost] = was
}
