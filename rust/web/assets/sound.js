// The music, made in the viewer a fifth of a second at a time, and the small sounds of the page's own buttons.
import { $ } from './core.js'
import { dress } from './pixel.js'
import { viewer } from './view.js'

let audio = null, soundAt = 0
const playing = () => !!audio && audio.state === 'running'

function sound() {
  if (!playing()) return
  while (soundAt < audio.currentTime + .6) {
    const n = 8820, mixed = viewer.sound(n), buffer = audio.createBuffer(2, n, 44100), l = buffer.getChannelData(0), r = buffer.getChannelData(1)
    for (let i = 0; i < n; i++) { l[i] = mixed[i * 2]; r[i] = mixed[i * 2 + 1] }
    const source = audio.createBufferSource(); source.buffer = buffer; source.connect(audio.destination)
    soundAt = Math.max(soundAt, audio.currentTime + .05); source.start(soundAt); soundAt += n / 44100
  }
}

// On unless the viewer has turned it off: it starts at once where the place allows (Telegram does), and
// otherwise at the first touch of anything, which is as soon as a browser lets a page make a sound.
let muted = false
try { muted = localStorage.getItem('muted') === '1' } catch (_) {}
const button = $('sound')
function shown() { const loud = !muted && playing(); dress(button.querySelector('i'), loud ? 'snd' : 'mute'); button.setAttribute('aria-pressed', loud) }
async function wake() {
  if (muted) return
  if (!audio) { audio = new (window.AudioContext || window.webkitAudioContext)({ sampleRate: 44100 }); audio.onstatechange = shown; setInterval(sound, 150) }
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

// The sounds of the buttons, soft under the music: each is a tone or a few, and a tone may slide.
function tone(from, long, loud, { to = 0, after = 0, shape = 'sine' } = {}) {
  const t = audio.currentTime + after, o = audio.createOscillator(), v = audio.createGain()
  o.type = shape; o.frequency.setValueAtTime(from, t); if (to) o.frequency.exponentialRampToValueAtTime(to, t + long)
  v.gain.setValueAtTime(0, t); v.gain.linearRampToValueAtTime(loud, t + .008); v.gain.exponentialRampToValueAtTime(.0005, t + long)
  o.connect(v); v.connect(audio.destination); o.start(t); o.stop(t + long + .05)
}
const SOUNDS = {
  tick: () => tone(740, .05, .035),
  tap: () => tone(440, .09, .06, { to: 560, shape: 'triangle' }),
  flip: () => { tone(520, .1, .05, { to: 260, shape: 'triangle' }); tone(330, .18, .05, { to: 660, after: .07 }) },
  no: () => { tone(233, .16, .05); tone(196, .22, .05, { after: .1 }) },
  coin: () => { tone(1175, .1, .045, { shape: 'triangle' }); tone(1568, .28, .045, { after: .08, shape: 'triangle' }) },
  charge: () => tone(220, .46, .05, { to: 880, shape: 'triangle' }),
  good: () => [523, 659, 784, 1047].forEach((f, i) => tone(f, .5, .055, { after: i * .07, shape: 'triangle' })),
  bad: () => { tone(82, .8, .13, { to: 41 }); tone(140, .5, .04, { to: 80, shape: 'triangle' }) },
}
/** One of them by its name, when there is any sound at all. */
export function play(name) { if (!muted && playing()) try { SOUNDS[name]() } catch (_) {} }
