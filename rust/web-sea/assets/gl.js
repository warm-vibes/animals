// What the phone draws: the water, the sand and everything that lives, as shaded spheres. A sphere's own patch of the
// screen looks for the skin that joins it with up to four neighbours, so that cells flow into one body; a picture of
// the same spheres can be made anywhere else, for nothing here depends on triangles.
//
// Places are given relative to the camera, so that numbers stay small. `S` holds two texels a sphere: where it is and
// how large, and its colour and kind.
export const WATER = `
uniform vec3 cam; uniform float top_, time, night, blood, murk, fogs;
float hash(vec2 p){ p = fract(p * vec2(123.34, 345.45)); p += dot(p, p + 34.345); return fract(p.x * p.y); }
float noise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y); }
float caustic(vec2 p){ p *= .33; float t = time * .55; vec2 q = p; float c = 0.;
  for (int n = 0; n < 3; n++) { q = p + vec2(sin(t + q.y * 1.7 + float(n)), cos(t * .8 + q.x * 1.9)) * .55; c += .14 / (.06 + abs(sin(q.x * 1.3 + q.y * .9 + float(n) * 2.1))); }
  return clamp(c * .42 - .32, 0., 1.6); }
vec3 water(vec3 d){
  float up = d.y * .5 + .5, h = clamp(cam.y / top_, 0., 1.);
  vec3 deep = mix(vec3(.012, .05, .15), vec3(.02, .13, .27), h), mid = mix(vec3(.02, .23, .36), vec3(.05, .42, .52), h), top = vec3(.36, .86, .84);
  vec3 c = mix(deep, mid, smoothstep(.12, .56, up)); c = mix(c, top, smoothstep(.6, 1.02, up) * (.45 + .55 * h));
  c = mix(c, c * vec3(.13, .14, .34) + vec3(.004, .006, .03), night);
  return mix(c, vec3(.3, .03, .05) * (.35 + up) + c * .22, blood); }
float fog(float far){ float f = far * fogs; return 1. - exp(-f * f * 1.35 - f * .25); }
`
export const HEAD = '#version 300 es\nprecision highp float;precision highp int;precision highp sampler2D;\n'

export const BACK_V = HEAD + 'in vec2 p;out vec2 uv;void main(){uv=p;gl_Position=vec4(p,1.,1.);}'
const BACK_F = HEAD + `in vec2 uv; out vec4 o; uniform vec3 right, up, ahead; uniform vec2 lens; uniform float fine;` + WATER + `
void main(){
  vec3 d = normalize(ahead + right * uv.x * lens.x + up * uv.y * lens.y); vec3 c = water(d);
  float lit = (1. - night * .85) * (1. - blood * .6);
  if (d.y < -.001) { // the sand
    float t = cam.y / -d.y; vec2 p = cam.xz + d.xz * t; float f = fog(t);
    if (f < .985) {
      float dunes = noise(p * .045) * .6 + noise(p * .16) * .3, ripple = sin(p.x * 1.1 + noise(p * .22) * 7. + p.y * .5) * .5 + .5;
      vec3 sand = mix(vec3(.13, .26, .33), vec3(.5, .56, .45), dunes) * (.72 + .22 * ripple);
      if (fine > .5) sand += noise(p * 5.) * .05;
      sand *= mix(1., .16, night); sand = mix(sand, sand * vec3(1.25, .4, .36), blood); sand += vec3(.55, .85, .7) * caustic(p) * .32 * lit;
      c = mix(sand, c, f);
    }
  } else { // the surface from below, and the bright window straight up
    float t = (top_ - cam.y) / max(d.y, .02); vec2 p = cam.xz + d.xz * t;
    float web = caustic(p * .7), near = exp(-t * .016);
    c += vec3(.6, .95, .9) * web * near * .5 * lit * smoothstep(.05, .5, d.y);
  }
  // Shafts of light, each its own width, that sway about the place the sun is.
  vec3 sun = normalize(vec3(.3, 1., .24)); vec3 s1 = normalize(cross(sun, vec3(0, 0, 1))), s2 = cross(s1, sun);
  float a = atan(dot(d, s1), dot(d, s2)), r = acos(clamp(dot(d, sun), -1., 1.));
  float shaft = noise(vec2(cos(a), sin(a)) * 5.5 + time * .06) * noise(vec2(cos(a), sin(a)) * 12. - time * .05 + 7.);
  shaft = smoothstep(.16, .62, shaft) * smoothstep(2.35, .5, r);
  c += vec3(.42, .82, .76) * shaft * .5 * lit * clamp(.4 + cam.y / top_ * .6, 0., 1.);
  c = mix(c, vec3(.01, .01, .03), murk);
  c += (hash(gl_FragCoord.xy + fract(time)) - .5) * .012;
  o = vec4(c, 1.);
}`

export const BALL_V = HEAD + `
layout(location=0) in vec2 corner; layout(location=1) in vec4 where; layout(location=2) in vec4 paint; layout(location=3) in vec4 beside; layout(location=4) in vec4 way;
uniform vec3 right, up, ahead; uniform vec2 lens; uniform sampler2D S; uniform float px;
out vec3 at; flat out vec4 own, col, wayo; flat out vec4 n0, n1, n2, n3; flat out vec3 c0, c1, c2, c3; flat out float join, small;
vec4 cell(float n, int k){ int i = int(n) * 2 + k; return texelFetch(S, ivec2(i & 1023, i >> 10), 0); }
void main(){
  own = where; col = paint; wayo = way;
  // How far skins reach for each other, by the smaller of what is joined.
  join = beside.x < 0. ? 0. : min(where.w * .62, .55);
  vec4 none = vec4(0., 0., 0., -99.); n0 = n1 = n2 = n3 = none; c0 = c1 = c2 = c3 = vec3(0.);
  if (beside.x >= 0.) { n0 = cell(beside.x, 0); c0 = cell(beside.x, 1).rgb; }
  if (beside.y >= 0.) { n1 = cell(beside.y, 0); c1 = cell(beside.y, 1).rgb; }
  if (beside.z >= 0.) { n2 = cell(beside.z, 0); c2 = cell(beside.z, 1).rgb; }
  if (beside.w >= 0.) { n3 = cell(beside.w, 0); c3 = cell(beside.w, 1).rgb; }
  float R = where.w + join * .42, far = length(where.xyz);
  vec3 d = where.xyz / max(far, .001), a = normalize(cross(d, abs(d.y) > .98 ? vec3(1, 0, 0) : vec3(0, 1, 0))), b = cross(a, d);
  float k = R * far / sqrt(max(far * far - R * R, .02 * far * far));
  at = where.xyz + (a * corner.x + b * corner.y) * min(k, R * 3.);
  small = where.w * px / max(far, .1);
  float z = dot(at, ahead);
  gl_Position = vec4(dot(at, right) / lens.x, dot(at, up) / lens.y, z * 1.0008 - .2, z);
  if (far < where.w * 1.05) gl_Position = vec4(2., 2., 2., 1.);
}`
// The patterns of the skins, over the skin of flesh: `p` is a place in the creature's own measure, so that spots are as
// large on a small cell as on a big one and turn with the body; `t` is the second colour.
export const PELT = `
float hash3(vec3 p){ p = fract(p * vec3(.1031, .1130, .1370)); p += dot(p, p.yzx + 33.33); return fract((p.x + p.y) * p.z); }
vec2 cells3(vec3 p){ vec3 i = floor(p), f = p - i; vec2 d = vec2(9.);
  for (int x = -1; x < 2; x++) for (int y = -1; y < 2; y++) for (int z = -1; z < 2; z++) { vec3 g = vec3(x, y, z), o = g + .15 + .7 * vec3(hash3(i + g), hash3(i + g + 17.), hash3(i + g + 41.)) - f; float l = dot(o, o); if (l < d.x) { d.y = d.x; d.x = l; } else if (l < d.y) d.y = l; }
  return sqrt(d); }
vec3 pelt(int s, vec3 p, vec3 own, vec3 t, float n, float beat){
  if (s == 1) { vec2 d = cells3(p * 2.1); float ring = smoothstep(.44, .39, d.x) * smoothstep(.19, .25, d.x) * smoothstep(.22, .36, noise(p.xy * 5. + p.z * 4.)); return mix(mix(own, vec3(.7, .4, .14), smoothstep(.27, .2, d.x)), vec3(.13, .06, .04), ring); }
  if (s == 2 || s == 4) { float w = sin(p.z * (s == 2 ? 7.5 : 8.5) + noise(p.xy * 2.2 + p.z) * (s == 2 ? 5. : 4.) + abs(p.x) * 2.); vec3 under = s == 2 ? mix(own, vec3(1., .95, .85), smoothstep(-.2, -.7, n)) : own; return mix(under, vec3(.06, .045, .05), s == 2 ? smoothstep(.35, .55, w) : smoothstep(-.05, .12, w)); }
  if (s == 3) { float c = noise(p.xy * 1.7 + p.z * 1.3), st = step(.965, hash3(floor(p * 9.))); return mix(own, mix(vec3(.65, .2, .8), vec3(.15, .55, .95), noise(p.yz * 1.4)), smoothstep(.45, .85, c)) + st * vec3(1.1, 1.1, 1.) * (.6 + .4 * beat); }
  if (s == 5) { vec2 d = cells3(p * 1.7); return mix(own, vec3(.6, .3, .1) * (.85 + .3 * noise(p.xy * 3.)), smoothstep(.06, .13, d.y - d.x)); }
  if (s == 6) { float v = abs(noise(p.xy * 2.6 + p.z * 1.9) - .5); return vec3(.05, .07, .14) + t * 1.5 * smoothstep(.085, .02, v) * (.75 + .35 * beat); }
  if (s == 7) { vec2 d = cells3(p * 2.2); return mix(own, vec3(1., .97, .92), smoothstep(.36, .3, d.x)); }
  return .58 + .42 * sin(p.z * 2.6 + p.y * 1.4 + vec3(0., 2.1, 4.2)); }`
export const BALL_F = HEAD + `
in vec3 at; flat in vec4 own, col, wayo; flat in vec4 n0, n1, n2, n3; flat in vec3 c0, c1, c2, c3; flat in float join, small;
uniform vec3 ahead; uniform float fine, close; out vec4 o;` + WATER + PELT + `
float mixed(float a, float b, float k){ float h = max(k - abs(a - b), 0.) / k; return min(a, b) - h * h * k * .25; }
float skin(vec3 p){
  float d = length(p - own.xyz) - own.w;
  if (n0.w > 0.) d = mixed(d, length(p - n0.xyz) - n0.w, join);
  if (n1.w > 0.) d = mixed(d, length(p - n1.xyz) - n1.w, join);
  if (n2.w > 0.) d = mixed(d, length(p - n2.xyz) - n2.w, join);
  if (n3.w > 0.) d = mixed(d, length(p - n3.xyz) - n3.w, join);
  return d;
}
void main(){
  vec3 d = normalize(at); float b = dot(d, own.xyz), c = dot(own.xyz, own.xyz), t; vec3 n, p; vec3 base = col.rgb;
  bool joined = join > 0. && small > 5.;
  if (joined) {
    float R = own.w + join * .42, q = b * b - c + R * R; if (q < 0.) discard;
    t = max(b - sqrt(q), 0.); float e = 1.; float end = b + sqrt(q); int steps = fine > .5 ? 10 : 6;
    for (int n = 0; n < steps; n++) { e = skin(d * t); t += e; if (e < .004 || t > end) break; }
    if (e > .05 || t > end) discard;
    p = d * t; vec2 h = vec2(.02, -.02);
    n = normalize(h.xyy * skin(p + h.xyy) + h.yyx * skin(p + h.yyx) + h.yxy * skin(p + h.yxy) + h.xxx * skin(p + h.xxx));
    // The colours run into each other where the skins do.
    float w = 1., s; vec3 sum = base;
    if (n0.w > 0.) { s = exp(-7. * max(length(p - n0.xyz) - n0.w, 0.) / own.w) * .9; sum += c0 * s; w += s; }
    if (n1.w > 0.) { s = exp(-7. * max(length(p - n1.xyz) - n1.w, 0.) / own.w) * .9; sum += c1 * s; w += s; }
    if (n2.w > 0.) { s = exp(-7. * max(length(p - n2.xyz) - n2.w, 0.) / own.w) * .9; sum += c2 * s; w += s; }
    base = sum / w;
  } else {
    float q = b * b - c + own.w * own.w; if (q < 0.) discard; t = b - sqrt(q); if (t < 0.) discard; p = d * t; n = (p - own.xyz) / own.w;
  }
  vec3 world = p + cam; if (world.y < 0.) discard;
  // Of what stands between the eye and the creature led only the edge is drawn, as of glass.
  float ghost = fract(col.a) / .9, edge0 = 1. - max(dot(n, -d), 0.); if (t < close * .3 || ghost > .02 && edge0 < ghost * .72) discard;
  int kind = int(col.a + .001), worn = 0; if (kind > 9) { worn = kind - 10; kind = 0; } vec3 L = normalize(vec3(.3, 1., .24)), tint = water(n), v = -d;
  float lit = (1. - night * .72), day = .5 + .5 * dot(n, L), rim = pow(1. - max(dot(n, v), 0.), 2.6), shine = pow(max(dot(reflect(d, n), L), 0.), 70.);
  float web = fine > .5 && small > 7. ? caustic(world.xz + world.y * .4) * max(n.y, 0.) : 0.;
  vec3 out_;
  if (kind == 0) { // flesh: light goes in, and what is inside glows through it
    if (worn > 0 && small > 3.) { // about its own way, so that the pattern turns with the body
      vec3 w = normalize(wayo.xyz), a = abs(w.y) > .97 ? vec3(1., 0., 0.) : normalize(cross(vec3(0., 1., 0.), w)), q = (p - own.xyz); q = vec3(dot(q, a), dot(q, cross(w, a)), dot(q, w)) + own.w * 7. + 20.;
      base = pelt(worn, q, base, col.rgb, n.y, sin(time * 3. + own.w * 9.)); }
    vec3 heart = own.xyz + wayo.xyz * own.w * .18; float off = length(p + d * dot(heart - p, d) - heart) / own.w;
    float core = smoothstep(.52, .12, off), shell = smoothstep(.2, .95, off);
    vec3 hot = mix(base, vec3(1., .96, .8), .55);
    out_ = base * (.3 + .72 * day * day) * lit; out_ = mix(out_, tint * .75 + base * .3 * lit, .34 * (1. - shell * .5));
    out_ += hot * core * (.42 + .14 * sin(time * 2.2 + own.w * 40.)) * (1. - max(wayo.w, 0.) * .4);
    if (fine > .5 && small > 9.) { float spots = noise(n.xy * 5. + n.z * 3. + own.w * 30.); out_ += base * smoothstep(.62, .82, spots) * .22 * lit; }
    out_ += (base * .55 + vec3(.25, .5, .5)) * rim * (.85 + night * .5); out_ += vec3(1., .3, .2) * max(wayo.w, 0.) * .5;
    // Green about the edge is what can be eaten now, red what can eat.
    // Gold is the part held in the editor.
    if (wayo.w < -2.5) out_ = mix(out_, vec3(1., .86, .3), clamp(rim * 5. + .18, 0., 1.));
    else if (wayo.w < -.5) out_ = mix(out_, wayo.w < -1.5 ? vec3(1., .22, .14) : vec3(.35, 1., .4), clamp(rim * 2.2, 0., .85));
  } else if (kind == 1) { // an eye, wet: it looks along its way
    float a = dot(n, normalize(wayo.xyz)), lid = wayo.w;
    out_ = vec3(.97, .98, 1.) * (.5 + .5 * day) * (lit * .7 + .3); float edge = max(.012, .5 / max(small, 1.) * .35);
    vec3 iris = base * (.6 + .6 * day) + base * .35 * smoothstep(.95, .74, a);
    out_ = mix(out_, vec3(.05, .05, .09), smoothstep(.64 - edge, .64 + edge, a)); out_ = mix(out_, iris, smoothstep(.69 - edge, .69 + edge, a)); out_ = mix(out_, vec3(.015, .012, .03), smoothstep(.84 - edge, .84 + edge, a));
    vec3 g = normalize(normalize(wayo.xyz) + vec3(0., .42, 0.) + v * .5); out_ += smoothstep(.955, .975, dot(n, g)) * vec3(1.); out_ += rim * tint * .5;
    if (n.y > 1.3 - lid * 2.6) out_ = base * (.35 + .5 * day) * lit;
  } else if (kind == 2) { // what is hard: thorns, teeth, shells
    float band = .5 + .5 * sin(dot(n, wayo.xyz) * 16.); out_ = base * mix(.78, 1.08, band * wayo.w) * (.25 + .9 * day) * lit + tint * .16; out_ += rim * tint * .7; shine *= 1.6;
  } else if (kind == 3) { // light
    out_ = mix(base, vec3(1.), .55 * max(dot(n, v), 0.)) * 1.25; shine = 0.;
  } else if (kind == 4) { // the inside of a mouth
    out_ = mix(vec3(.35, .03, .08), vec3(.05, .0, .03), max(dot(n, v), 0.)); shine *= .4;
  } else if (kind == 5) { // a gland full of drops
    vec3 q = n * 3.4 + vec3(0., -time * .5, 0.); float drops = smoothstep(.55, .75, noise(q.xy + q.z)); out_ = base * (.35 + .55 * day) * lit + mix(base, vec3(1.), .4) * drops * .55; out_ += base * rim;
  } else if (kind == 6) { // rock and coral
    float g = noise(world.xz * 2.3 + world.y * 1.7) * .6 + noise(world.xy * 6.) * .3; out_ = base * (.35 + .65 * g) * (.22 + .78 * day) * lit; shine *= .15; out_ += rim * tint * .35; web *= 1.6;
  } else if (kind == 8) { // a bubble: thin skin, and the water behind it
    float thin = pow(1. - max(dot(n, v), 0.), 1.5); out_ = mix(water(refract(d, n, .8)) * 1.15, base * (.5 + .6 * day) * lit, .18 + .6 * thin); out_ += vec3(.8, 1., 1.) * rim * .9; shine *= 2.;
  } else { // a belly: crumbs hang in it
    vec3 q = (p + d * own.w * .5 - own.xyz) / own.w * 3.2; float bits = smoothstep(.68, .8, noise(q.xy + vec2(q.z, time * .15))); out_ = mix(base * (.35 + .5 * day) * lit, tint, .3) + vec3(1., .75, .35) * bits * .75; out_ += (base + .3) * rim * .8;
  }
  out_ += shine * vec3(1., 1., .95) * lit + web * vec3(.7, 1., .9) * .28 * lit;
  o = vec4(mix(out_, mix(water(d), vec3(.01, .01, .03), murk), fog(t)), 1.);
  float z = dot(p, ahead); gl_FragDepth = clamp((z * 1.0008 - .2) / z * .5 + .5, 0., 1.);
}`

export const DOT_V = HEAD + `layout(location=0) in vec4 where; layout(location=1) in vec4 paint;
uniform vec3 right, up, ahead; uniform vec2 lens; uniform float px, most; out vec4 col; flat out float soft;` + WATER + `
void main(){ float z = dot(where.xyz, ahead), far = length(where.xyz); gl_Position = vec4(dot(where.xyz, right) / lens.x, dot(where.xyz, up) / lens.y, z * 1.0008 - .2, z);
  float s = abs(where.w) * px * 2. / max(z, .1); gl_PointSize = clamp(s, 1.5, most); float thin = min(1., s / 1.5); col = paint * thin * (1. - fog(far)) * smoothstep(.6, 3.5, z); soft = where.w < 0. ? 1. : 0.; }`
export const DOT_F = HEAD + `in vec4 col; flat in float soft; out vec4 o; void main(){ float r = length(gl_PointCoord - .5) * 2.; if (r > 1.) discard;
  float a = soft > .5 ? pow(1. - r, 1.4) : smoothstep(1., .0, r) * .45 + smoothstep(.42, .3, r) * .75; o = col * a; }`

const MOST = 4096, WIDE = 16, DOTS = 6000

export class Stage {
  constructor(canvas) {
    const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, depth: true, powerPreference: 'high-performance' })
    if (!gl) throw new Error('webgl2')
    this.gl = gl; this.canvas = canvas; this.scale = Math.min(2, devicePixelRatio || 1); this.fine = 1; this.n = 0; this.d = 0
    this.balls = new Float32Array(MOST * WIDE); this.cells = new Float32Array(1024 * 4 * Math.ceil(MOST * 2 / 1024)); this.dots = new Float32Array(DOTS * 8)
    this.isle = null; this.top = 40; this.ghost = 0; this.air = { night: 0, blood: 0, murk: 0 }
    this.back = this.program(BACK_V, BACK_F); this.ball = this.program(BALL_V, BALL_F); this.dot = this.program(DOT_V, DOT_F)
    const buffer = (data, use) => { const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, data, use); return b }
    const quad = buffer(new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW)
    this.vBack = gl.createVertexArray(); gl.bindVertexArray(this.vBack); gl.bindBuffer(gl.ARRAY_BUFFER, buffer(new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
    this.vBall = gl.createVertexArray(); gl.bindVertexArray(this.vBall); gl.bindBuffer(gl.ARRAY_BUFFER, quad); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
    this.bBall = buffer(this.balls.byteLength, gl.DYNAMIC_DRAW); for (let n = 0; n < 4; n++) { gl.enableVertexAttribArray(n + 1); gl.vertexAttribPointer(n + 1, 4, gl.FLOAT, false, 64, n * 16); gl.vertexAttribDivisor(n + 1, 1) }
    this.vDot = gl.createVertexArray(); gl.bindVertexArray(this.vDot); this.bDot = buffer(this.dots.byteLength, gl.DYNAMIC_DRAW); for (let n = 0; n < 2; n++) { gl.enableVertexAttribArray(n); gl.vertexAttribPointer(n, 4, gl.FLOAT, false, 32, n * 16) }
    gl.bindVertexArray(null)
    this.tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, this.tex); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, 1024, this.cells.length / 4096); for (const p of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, p, gl.NEAREST)
    this.most = gl.getParameter(gl.ALIASED_POINT_SIZE_RANGE)[1]
  }
  program(v, f) {
    const { gl } = this, p = gl.createProgram()
    for (const [type, text] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]]) { const s = gl.createShader(type); gl.shaderSource(s, text); gl.compileShader(s); if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s)); gl.attachShader(p, s) }
    gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p))
    const at = {}; for (let n = 0; n < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); n++) { const { name } = gl.getActiveUniform(p, n); at[name] = gl.getUniformLocation(p, name) }
    return { p, at }
  }
  size() {
    const w = Math.max(1, Math.round(innerWidth * this.scale)), h = Math.max(1, Math.round(innerHeight * this.scale))
    if (this.canvas.width !== w || this.canvas.height !== h) { this.canvas.width = w; this.canvas.height = h }
  }
  /** Begins a frame seen from `eye` along `ahead`; `half` is the tangent of half the height of the view. */
  begin(eye, right, up, ahead, half) { this.size(); Object.assign(this, { eye, right, up, ahead, half, wide: half * this.canvas.width / this.canvas.height, n: 0, d: 0 }) }
  /** One more sphere; its number, for others to join it. */
  add(x, y, z, r, cr, cg, cb, kind, a = -1, b = -1, c = -1, d = -1, fx = 0, fy = 0, fz = 1, more = 0) {
    if (this.n >= MOST) return -1
    const n = this.n++, o = n * WIDE, { balls: q, cells: s, eye } = this, X = x - eye[0], Y = y - eye[1], Z = z - eye[2]
    q[o] = X; q[o + 1] = Y; q[o + 2] = Z; q[o + 3] = r; q[o + 4] = cr; q[o + 5] = cg; q[o + 6] = cb; q[o + 7] = kind + this.ghost * .9; q[o + 8] = a; q[o + 9] = b; q[o + 10] = c; q[o + 11] = d; q[o + 12] = fx; q[o + 13] = fy; q[o + 14] = fz; q[o + 15] = more
    const t = n * 8; s[t] = X; s[t + 1] = Y; s[t + 2] = Z; s[t + 3] = r; s[t + 4] = cr; s[t + 5] = cg; s[t + 6] = cb; s[t + 7] = kind
    return n
  }
  /** A point of light; `dark` 1 hides what is behind it, and a size below nought is a soft cloud. */
  spark(x, y, z, size, r, g, b, a = 1, dark = 0) {
    if (this.d >= DOTS) return
    const o = this.d++ * 8, q = this.dots, { eye } = this
    q[o] = x - eye[0]; q[o + 1] = y - eye[1]; q[o + 2] = z - eye[2]; q[o + 3] = size; q[o + 4] = r * a; q[o + 5] = g * a; q[o + 6] = b * a; q[o + 7] = a * dark
  }
  /** Where a place is on the page: x, y, how far ahead; ahead below nought is behind. */
  where(x, y, z) {
    const { eye, right: R, up: U, ahead: A } = this, X = x - eye[0], Y = y - eye[1], Z = z - eye[2], far = X * A[0] + Y * A[1] + Z * A[2], k = 1 / Math.max(.01, Math.abs(far))
    return [(1 + (X * R[0] + Y * R[1] + Z * R[2]) * k / this.wide) * innerWidth / 2, (1 - (X * U[0] + Y * U[1] + Z * U[2]) * k / this.half) * innerHeight / 2, far]
  }
  /** The way from the eye through a point of the page. */
  through(px, py) {
    const a = (px / innerWidth * 2 - 1) * this.wide, b = (1 - py / innerHeight * 2) * this.half, { right: R, up: U, ahead: A } = this, v = [0, 1, 2].map(n => A[n] + R[n] * a + U[n] * b), l = Math.hypot(...v)
    return v.map(x => x / l)
  }
  end(time, sight) {
    const { gl } = this, w = this.canvas.width, h = this.canvas.height, px = h / 2 / this.half
    gl.viewport(0, 0, w, h); gl.clearDepth(1); gl.depthMask(true); gl.clear(gl.DEPTH_BUFFER_BIT); gl.disable(gl.BLEND); gl.disable(gl.DEPTH_TEST)
    const use = ({ p, at }) => {
      gl.useProgram(p); const f = (name, ...v) => { if (at[name]) gl[`uniform${v.length}f`](at[name], ...v) }
      f('cam', ...this.eye); f('right', ...this.right); f('up', ...this.up); f('ahead', ...this.ahead); f('lens', this.wide, this.half); f('top_', this.top); f('time', time % 1000); f('night', this.air.night); f('blood', this.air.blood); f('murk', this.air.murk); f('fogs', 1 / sight); f('px', px); f('fine', this.fine); f('most', this.most); f('close', this.close || 1)
    }
    // Above the water the same is drawn by another light, and on a ground with hills.
    const { isle } = this, by = isle || this; use(by.back); gl.bindVertexArray(this.vBack); gl.drawArrays(gl.TRIANGLES, 0, 3)
    gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL); if (isle) isle.ground(use)
    if (this.n) {
      gl.bindTexture(gl.TEXTURE_2D, this.tex); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 1024, Math.ceil(this.n * 2 / 1024), gl.RGBA, gl.FLOAT, this.cells)
      gl.bindBuffer(gl.ARRAY_BUFFER, this.bBall); gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.balls, 0, this.n * WIDE)
      use(by.ball); gl.uniform1i(by.ball.at.S, 0); gl.bindVertexArray(this.vBall); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, this.n)
    }
    if (this.d) {
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false)
      gl.bindBuffer(gl.ARRAY_BUFFER, this.bDot); gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.dots, 0, this.d * 8)
      use(by.dot); gl.bindVertexArray(this.vDot); gl.drawArrays(gl.POINTS, 0, this.d)
    }
    gl.bindVertexArray(null)
  }
}
