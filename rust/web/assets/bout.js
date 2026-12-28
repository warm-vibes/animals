// The bout: one animal with something to lose, what comes for it, and a rope that everyone pulls. It is told by the
// feed itself, so that the rope and the clock go with the picture (`bout` and `next` of a frame, see `Bout` in
// feed.rs). While it is on it is the one loud thing of the page: the two sides are its two buttons, first to guess with
// and then to push with, both free; the cards stay one touch away, and pull by what they cost.
import { $, burst, clock, el, game, move, on, pop, tell, toast } from './core.js'
import { sprite, write } from './pixel.js'
import { play } from './sound.js'
import { ask, buzz } from './tg.js'

const OMEN = 1, STRUGGLE = 2, OUTCOME = 3, REST = 2000 // between two pushes, as the server has it
const HOW = 'Тяни канат даром. Сила тянет крепче'
const box = $('bout'), good = $('pushGood'), ill = $('pushIll')
let bout = null, key = '', guessed = null, rested = 0, asking = false, pulled = 0

const short = name => name.length > 14 ? `${name.slice(0, 13)}…` : name

// A viewer may fold it away: the island is theirs again, and the bout goes on in a small plaque that opens it. Folded
// once, the next ones begin folded too, until one is opened.
let folded = false
try { folded = localStorage.getItem('boutFolded') === '1' } catch (_) { /* open, then */ }
function fold(yes) {
  folded = yes; try { localStorage.setItem('boutFolded', yes ? '1' : '0') } catch (_) { /* for now, then */ }
  if (bout) lay(bout)
}
function lay(b) {
  box.hidden = folded; $('boutChip').hidden = !folded
  document.body.classList.toggle('bout', !folded)
  if (folded) document.body.classList.remove('last')
  tell('bout', !folded)
}
$('boutShut').onclick = () => { play('tap'); fold(true) }
$('boutChip').onclick = () => { play('tap'); buzz(); fold(false) }

function show(b, next) {
  const was = bout; bout = b
  if (!b) {
    if (was) { box.hidden = $('boutChip').hidden = true; document.body.classList.remove('bout', 'last'); key = ''; tell('bout', false); if (was && was.next && pulled === was.n) care(was) }
    const line = next > 0 ? `Схватка через ${clock(next)}` : ''
    $('boutNext').hidden = !line; if ($('boutNext').textContent !== line) $('boutNext').textContent = line
    return
  }
  if (!was || was.n !== b.n) begin(b)
  const last = b.phase === STRUGGLE && b.left <= 10
  document.body.classList.toggle('last', last && !folded)
  if (folded) {
    const over = b.phase === OUTCOME, chip = over ? [b.title, '', ''] : [short(b.name), `${b.odds}%`, clock(Math.ceil(b.left))]
    for (const [n, id] of ['chipName', 'chipOdds', 'chipClock'].entries()) if ($(id).textContent !== chip[n]) $(id).textContent = chip[n]
    $('boutChip').classList.toggle('ill', over ? !b.lives : b.odds < 50)
  }
  write($('boutClock'), b.phase === OUTCOME ? '' : clock(Math.ceil(b.left)), { size: 2, colour: last ? 'red' : 'gold' })
  // What is drawn anew only when it has changed: a frame comes sixty times a second.
  const now = [b.n, b.phase, b.odds, b.word, b.people, b.guessed, b.push, guessed].join('|')
  if (now === key) return
  key = now
  const at = b.phase === OUTCOME ? (b.lives ? 100 : 0) : b.odds
  $('tugGood').style.transform = `scaleX(${at / 100})`; $('tugKnot').style.transform = `translateX(${at}%)`
  $('oddsGood').textContent = `${at}%`; $('oddsIll').textContent = `${100 - at}%`
  if (!was || was.phase !== b.phase) turn(b)
  const line = $('boutLine')
  if (b.phase === OMEN) line.textContent = b.line
  else if (b.phase === STRUGGLE) line.textContent = b.push ? `${short(b.push[0])} ${b.push[1] ? 'спасает' : 'жжёт'}` : `${b.threat} против: ${b.name}`
  else line.textContent = b.decided
  if (b.phase === STRUGGLE) $('boutHow').textContent = b.word || HOW
  line.classList.toggle('ill', b.phase === STRUGGLE && !!b.push && !b.push[1])
  const said = b.phase === OMEN ? b.guessed : b.people
  $('manyGood').textContent = said[0] || ''; $('manyIll').textContent = said[1] || ''
}

function begin(b) {
  const { state, me } = game, kind = state && state.kinds[b.kind]
  guessed = null; rested = 0; key = ''
  $('boutFace').replaceChildren(...(kind ? [sprite(kind.art, 2)] : []))
  $('boutNext').hidden = true
  $('boutMine').hidden = !(me.ward && me.ward.id === b.hero)
  lay(b)
}

/** Another phase: other words on the buttons, and the end told in full. */
function turn(b) {
  const omen = b.phase === OMEN, over = b.phase === OUTCOME
  box.dataset.phase = b.phase
  $('boutName').textContent = over ? `${b.title}${b.after ? `. ${b.after}` : ''}` : b.name; box.classList.toggle('fell', over && !b.lives)
  write($('pushGoodWord'), omen ? 'Выживет' : 'Спаси', { size: omen ? 2 : 3 }); write($('pushIllWord'), omen ? 'Погибнет' : 'Сожги', { size: omen ? 2 : 3 })
  $('boutActs').hidden = over; $('boutRight').hidden = true; $('boutHow').hidden = over
  mark()
  $('boutHow').textContent = omen ? 'Угадай исход. Это бесплатно' : b.phase === STRUGGLE ? HOW : ''
  if (!over) return
  const mine = guessed === null ? '' : guessed === b.lives ? 'Ты угадал исход! ' : 'В этот раз не угадал. '
  const right = `${mine}${b.right ? `Угадали: ${b.right}` : ''}`.trim()
  $('boutRight').textContent = right; $('boutRight').hidden = !right
  if (folded) return
  play(b.lives ? 'good' : 'bad'); buzz(b.lives ? 'ok' : 'bad'); burst($('boutFace'), b.lives, 20)
}
function mark() { const omen = bout.phase === OMEN; good.classList.toggle('chosen', omen && guessed === true); ill.classList.toggle('chosen', omen && guessed === false) }

async function press(saves) {
  const b = bout, button = saves ? good : ill; if (!b || asking || b.phase === OUTCOME) return
  if (b.phase === OMEN) {
    asking = true; const done = await ask('guess', { lives: saves }, 'bout'); asking = false
    if (!done) return
    guessed = saves; key = ''; mark(); play('coin'); pop(button, 1.06); return
  }
  if (performance.now() < rested) return
  asking = true; const done = await ask('tug', { saves }, 'bout'); asking = false
  if (!done) return
  rested = performance.now() + REST; pulled = b.n
  play('tap'); pop(button, 1.08); burst(button, saves, 8)
  move(box.querySelector('.tug'), [{ transform: `translateX(${saves ? 7 : -7}px)` }, { transform: 'none' }], { duration: 320, easing: 'cubic-bezier(.3,1.6,.5,1)' })
  for (const one of [good, ill]) { const bar = el('i', 'rest'); one.append(bar); const run = move(bar, [{ transform: 'scaleX(1)' }, { transform: 'scaleX(0)' }], { duration: REST, easing: 'linear' }); if (run) run.onfinish = () => bar.remove(); else bar.remove() }
}
/** One next step for those who pulled, once: whom it left may be taken under their care, and that is free. */
function care({ next: [id, who] }) {
  pulled = 0
  if (game.me.ward) return
  const card = el('div', 'asks'), text = el('div', '', `${who}. Взять под опеку?`), yes = el('button', '', 'Опекать'), no = el('button', 'no', 'Потом')
  no.onclick = () => card.remove()
  yes.onclick = async () => { card.remove(); if (await ask('adopt', { id }, `a_${game.state.number}_${id}`)) { play('good'); toast('Теперь это твой зверь') } }
  card.append(text, yes, no); document.body.append(card); setTimeout(() => card.remove(), 20000)
}

good.onclick = () => press(true); ill.onclick = () => press(false)
$('boutCard').onclick = () => $('faceGood').click()
$('boutFace').onclick = () => tell('home')
on('frame', now => show(now.bout, now.next))
