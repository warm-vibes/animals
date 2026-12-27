// The music, made in the viewer a little at a time, and the small sounds of the page's own buttons.
import { $, on } from './core.js'
import { dress } from './pixel.js'
import { viewer } from './view.js'

let audio = null, soundAt = 0
const playing = () => !!audio && audio.state === 'running'

// It is made between the frames of the picture, a twentieth of a second at a time, so one piece a frame is enough once
// a little is ready: more at once would hold a slow phone's picture up.
const ready = () => soundAt - audio.currentTime
function sound() {
  if (!playing()) return
  while (ready() < .6) {
    const n = 2205, enough = ready() > .15, mixed = viewer.sound(n), buffer = audio.createBuffer(2, n, 44100), l = buffer.getChannelData(0), r = buffer.getChannelData(1)
    for (let i = 0; i < n; i++) { l[i] = mixed[i * 2]; r[i] = mixed[i * 2 + 1] }
    const source = audio.createBufferSource(); source.buffer = buffer; source.connect(audio.destination)
    soundAt = Math.max(soundAt, audio.currentTime + .05); source.start(soundAt); soundAt += n / 44100
    if (enough && !document.hidden) break
  }
}
on('frame', sound)

// On unless the viewer has turned it off: it starts at once where the place allows (Telegram does), and
// otherwise at the first touch of anything, which is as soon as a browser lets a page make a sound.
let muted = false
try { muted = localStorage.getItem('muted') === '1' } catch (_) {}
const button = $('sound')
function shown() { const loud = !muted && playing(); dress(button.querySelector('i'), loud ? 'snd' : 'mute'); button.setAttribute('aria-pressed', loud) }
async function wake() {
  if (muted) return
  if (!audio) { audio = new (window.AudioContext || window.webkitAudioContext)({ sampleRate: 44100 }); audio.onstatechange = shown; setInterval(() => { if (document.hidden || ready() < .15) sound() }, 150) }
  if (audio.state !== 'running') try { await audio.resume() } catch (_) {}
  shown()
}
// The first touch of the page may be of this very button, and it wakes the music before the button is heard: what
// the button showed when the finger came down says what was wanted of it.
let was = null
for (const touch of ['pointerdown', 'keydown']) button.addEventListener(touch, () => { was = playing() }, { capture: true })
for (const touch of ['pointerdown', 'keydown', 'touchend']) addEventListener(touch, wake, { capture: true, passive: true })
button.onclick = async () => {
  const loud = was === null ? playing() : was; was = null
  if (loud) { muted = true; await audio.suspend() } else { muted = false; await wake(); play('coin') }
  try { localStorage.setItem('muted', muted ? '1' : '0') } catch (_) {}
  shown()
}
export const startSound = () => { shown(); wake() }

// The sounds of the buttons, soft under the music, and the louder ones of the powers. Each is made of tones, which may
// slide, and of hisses: noise let through about one pitch, which may slide too.
let level = 1, noise = null
function tone(from, long, loud, { to = 0, after = 0, shape = 'sine' } = {}) {
  const t = audio.currentTime + after, o = audio.createOscillator(), v = audio.createGain()
  o.type = shape; o.frequency.setValueAtTime(from, t); if (to) o.frequency.exponentialRampToValueAtTime(to, t + long)
  v.gain.setValueAtTime(0, t); v.gain.linearRampToValueAtTime(loud * level, t + .008); v.gain.exponentialRampToValueAtTime(.0005, t + long)
  o.connect(v); v.connect(audio.destination); o.start(t); o.stop(t + long + .05)
}
function hiss(long, loud, from, to, { after = 0, narrow = .8 } = {}) {
  if (!noise) { noise = audio.createBuffer(1, audio.sampleRate * 2, audio.sampleRate); const all = noise.getChannelData(0); for (let i = 0; i < all.length; i++) all[i] = Math.random() * 2 - 1 }
  const t = audio.currentTime + after, s = audio.createBufferSource(), f = audio.createBiquadFilter(), v = audio.createGain()
  s.buffer = noise; s.loop = true; f.type = 'bandpass'; f.Q.value = narrow
  f.frequency.setValueAtTime(from, t); f.frequency.exponentialRampToValueAtTime(to, t + long)
  v.gain.setValueAtTime(0, t); v.gain.linearRampToValueAtTime(loud * level, t + .01 + long * .15); v.gain.exponentialRampToValueAtTime(.0005, t + long)
  s.connect(f); f.connect(v); v.connect(audio.destination); s.start(t, Math.random()); s.stop(t + long + .05)
}
const howl = after => { tone(270, .5, .07, { to: 520, after }); tone(520, .9, .07, { to: 330, after: after + .42 }) }
const chime = (notes, step) => notes.forEach((f, i) => tone(f, .6, .05, { after: i * step, shape: 'triangle' }))
const SOUNDS = {
  tick: () => tone(740, .05, .035),
  tap: () => tone(440, .09, .06, { to: 560, shape: 'triangle' }),
  flip: () => { tone(520, .1, .05, { to: 260, shape: 'triangle' }); tone(330, .18, .05, { to: 660, after: .07 }) },
  no: () => { tone(233, .16, .05); tone(196, .22, .05, { after: .1 }) },
  coin: () => { tone(1175, .1, .045, { shape: 'triangle' }); tone(1568, .28, .045, { after: .08, shape: 'triangle' }) },
  charge: () => { tone(220, .46, .05, { to: 880, shape: 'triangle' }); hiss(.46, .03, 300, 3200, { narrow: 2 }) },
  drop: () => { tone(196, .26, .08, { to: 98 }); hiss(.14, .05, 900, 200) },
  good: () => [523, 659, 784, 1047].forEach((f, i) => tone(f, .5, .055, { after: i * .07, shape: 'triangle' })),
  bad: () => { tone(82, .8, .13, { to: 41 }); tone(140, .5, .04, { to: 80, shape: 'triangle' }) },
  // The powers, by their names in the menu, for the moment one strikes.
  rain: () => { hiss(1.8, .09, 5200, 2400, { narrow: .6 }); chime([784, 659, 988], .12) },
  bloom: () => chime([392, 494, 587, 784, 988], .09),
  heal: () => chime([523, 784, 1047], .16),
  litter: () => { for (let i = 0; i < 5; i++) tone(1100 + 160 * (i % 3), .09, .05, { to: 1500 + 120 * i, after: i * .1, shape: 'triangle' }) },
  ark: () => { tone(147, 1.1, .1, { shape: 'triangle' }); tone(220, 1.1, .07, { after: .12, shape: 'triangle' }); hiss(1.6, .06, 500, 1400) },
  land: () => { hiss(1.5, .08, 300, 2600); chime([262, 392, 523, 784], .18) },
  drought: () => { hiss(1.8, .07, 2600, 500, { narrow: 1.4 }); tone(311, 1.4, .05, { to: 233 }) },
  frost: () => { hiss(1.6, .06, 3000, 6500, { narrow: 2 }); chime([1568, 1480, 1175], .13) },
  plague: () => { tone(98, 1.4, .1, { to: 92 }); tone(104, 1.4, .08, { to: 87 }); hiss(1.3, .05, 700, 240) },
  wolves: () => { howl(0); howl(.55) },
  fire: () => { hiss(1.5, .14, 900, 300); for (let i = 0; i < 8; i++) hiss(.05, .1, 2600, 1800, { after: Math.random() * 1.3, narrow: 3 }) },
  meteor: () => { hiss(1.4, .2, 2400, 90); tone(70, 1.3, .2, { to: 30, after: .2 }); tone(46, 1.6, .14, { to: 24, after: .24 }) },
}
/** One of them by its name, `how` loud of 1, when there is any sound at all. */
export function play(name, how = 1) { if (muted || !playing()) return; level = how; try { SOUNDS[name]() } catch (_) {} level = 1 }
