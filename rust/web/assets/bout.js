// The bout: one animal and what it may not live through, in three rounds. In each both sides choose one of three moves,
// which beat each other in a circle; what comes of it is the gap between them, five paws of it. All of it is told by the
// feed itself, so that the clock goes with the picture (`bout` and `next` of a frame, see `Bout` in feed.rs). A viewer
// takes a side by pressing one of its moves. What the other side chooses is not known till the round is over; what one's
// own does, and how well one reads the other, the server tells whoever has chosen (`/api/move`).
import { $, burst, clock, el, game, move, on, plural, pop, tell, toast } from './core.js'
import { dress, look, sprite, write } from './pixel.js'
import { play } from './sound.js'
import { ask, buzz, post, tg } from './tg.js'
import { offer } from './visit.js'

const OMEN = 1, ROUND = 2, REVEAL = 3, LAST = 4, OUTCOME = 5
const box = $('bout'), chip = $('boutChip')
let bout = null, key = '', mine = null, marks = [0, 0, 0], side = 0, asking = false, took = 0, steps = 0, stepped = 0
const CARDS = ['breath', 'fog', 'bone', 'trap', 'aid']
const short = name => name.length > 14 ? `${name.slice(0, 13)}…` : name

// The six moves, three a side, and the three of one's own side on the folded plaque.
const moves = [0, 1].map(of => [0, 1, 2].map(what => {
  const b = el('button', `b3 mv ${of ? 'em cx' : 'jd'}`); b.append(el('i'), el('b'), el('small'))
  b.onclick = () => choose(of, what); $(of ? 'movesIll' : 'movesGood').append(b); return b
}))
const minis = [0, 1, 2].map(what => { const b = el('button', 'b3 mini'); b.append(el('i')); b.onclick = () => choose(side, what); $('chipMoves').append(b); return b })
const paws = [$('boutPaws'), $('chipPaws')].map(host => [0, 1, 2, 3, 4].map(() => { const p = el('i', 'paw'); host.append(p); return p }))

// A viewer may fold it away: the island is theirs again, and the bout goes on in a small plaque that opens it, and that
// one may choose from. Folded once, the next ones begin folded too, until one is opened.
let folded = false
try { folded = localStorage.getItem('boutFolded') === '1' } catch (_) { /* open, then */ }
function fold(yes) {
  folded = yes; try { localStorage.setItem('boutFolded', yes ? '1' : '0') } catch (_) { /* for now, then */ }
  if (bout) { lay(); key = '' }
}
function lay() {
  box.hidden = folded; chip.hidden = !folded
  document.body.classList.toggle('bout', !folded)
  if (folded) document.body.classList.remove('last')
  tell('bout', !folded)
}
$('boutShut').onclick = () => { play('tap'); fold(true) }
$('chipOpen').onclick = () => { play('tap'); buzz(); fold(false) }

function show(b, next) {
  const was = bout; bout = b
  if (!b) {
    if (was) { box.hidden = chip.hidden = true; document.body.classList.remove('bout', 'last'); key = ''; tell('bout', false); if (was.next && took === was.n) care(was) }
    const line = next > 0 ? `Погоня через ${clock(next)}` : ''
    $('boutNext').hidden = !line; if ($('boutNext').textContent !== line) $('boutNext').textContent = line
    return
  }
  if (!was || was.n !== b.n) begin(b)
  const time = b.phase === OUTCOME ? '' : clock(Math.ceil(b.left)), hot = b.phase === LAST || b.phase === ROUND && b.left <= 4
  document.body.classList.toggle('last', b.phase === LAST && !folded)
  write($('boutClock'), time, { size: 2, colour: hot ? 'red' : 'gold' })
  if ($('chipClock').textContent !== time) $('chipClock').textContent = time
  if (b.phase === LAST) { $('stepsGood').style.transform = `scaleX(${b.steps / 100})`; $('stepsKnot').style.transform = `translateX(${b.steps}%)` }
  // What is drawn anew only when it has changed: a frame comes sixty times a second.
  const now = [b.n, b.phase, b.round, b.gap, b.people, b.push, b.card, mine, marks, side, folded].join('|')
  if (now === key) return
  key = now
  if (!was || was.phase !== b.phase || was.round !== b.round) turn(b, was)
  for (const row of paws) row.forEach((p, n) => { p.classList.toggle('on', n < b.gap); p.classList.toggle('near', b.gap <= 1) })
  words(b); lit(b)
}

function begin(b) {
  const { state, me } = game, kind = state && state.kinds[b.kind]
  mine = null; marks = [0, 0, 0]; key = ''
  $('boutFace').replaceChildren(...(kind ? [sprite(kind.art, 2)] : []))
  $('boutNext').hidden = true
  $('boutMine').hidden = !(me.ward && me.ward.id === b.hero)
  moves.forEach((row, of) => row.forEach((node, what) => {
    dress(node.children[0], b.pics[of][what]); node.children[1].textContent = b.moves[of][what]
    node.classList.toggle('best', !of && b.best === what); node.setAttribute('aria-label', b.moves[of][what])
  }))
  lay()
}

/** Another phase or round: what may be pressed, and what is heard. */
function turn(b, was) {
  box.dataset.phase = b.phase; box.classList.toggle('fell', b.phase === OUTCOME && !b.lives)
  $('boutMoves').hidden = b.phase > REVEAL; $('boutSteps').hidden = b.phase !== LAST; $('boutCards').hidden = !(b.phase <= REVEAL)
  $('chipMoves').hidden = b.phase !== ROUND
  if (b.phase === ROUND && (!was || was.round !== b.round)) { mine = null; marks = [0, 0, 0]; cards() }
  if (b.phase === REVEAL && was && was.phase === ROUND) {
    if (!folded) { play(b.delta > 0 ? 'good' : b.delta < 0 ? 'bad' : 'tap'); if (b.chosen) for (const of of [0, 1]) pop(moves[of][b.chosen[of]], 1.12) }
    if (mine) record()
  }
  if (b.phase === OUTCOME && !folded) { play(b.lives ? 'good' : 'bad'); buzz(b.lives ? 'ok' : 'bad'); burst($('boutFace'), b.lives, 20) }
}

function words(b) {
  const paw = n => `Отрыв ${n > 0 ? '+' : '−'}${Math.abs(n)}`, [first, ...rest] = b.line.split('. ')
  const [head, line] = b.phase === OMEN ? [rest.length ? first : b.name, rest.join('. ') || b.line]
    : b.phase === ROUND ? b.card ? [`${short(b.card[0])}: ${b.card[1]}`, b.card[2]] : [`Раунд ${b.round} из 3`, `Их любимый ход: ${b.moves[1][b.habits[1]]}`]
      : b.phase === REVEAL ? [b.delta ? paw(b.delta) : 'Вровень', b.told.split(': ')[0]]
        : b.phase === LAST ? ['Последний шанс', 'Каждое касание: шаг'] : [b.title, [b.after, b.decided].filter(Boolean).join('. ')]
  $('boutName').textContent = head; $('boutLine').textContent = line
  $('boutName').classList.toggle('ill', b.phase === REVEAL && b.delta < 0)
  $('chipName').textContent = b.phase === ROUND ? `Раунд ${b.round}` : head
  $('sideGood').textContent = b.name + (b.people[0] ? ` · ${b.people[0]}` : ''); $('sideIll').textContent = b.foe + (b.people[1] ? ` · ${b.people[1]}` : '')
  const seer = b.seer ? `Провидец: ${short(b.seer[0])}, ${b.seer[1]} подряд` : ''
  $('boutHow').textContent = b.phase === ROUND ? said || 'Выбери ход. Это бесплатно' : b.phase === REVEAL || b.phase === OUTCOME ? said || seer : ''
}

/** Which of the moves are one's own, which were chosen, and how many of one's side are for each. */
function lit(b) {
  moves.forEach((row, of) => row.forEach((node, what) => {
    const chosen = b.chosen ? b.chosen[of] === what : null, many = b.phase === REVEAL ? b.marks[of][what] : mine && mine[0] === of ? marks[what] : 0
    node.classList.toggle('chosen', !!mine && mine[0] === of && mine[1] === what)
    node.classList.toggle('won', chosen === true); node.classList.toggle('out', chosen === false)
    node.disabled = b.phase !== ROUND; node.children[2].textContent = many ? '•'.repeat(Math.min(many, 5)) + (many > 5 ? many : '') : ''
  }))
  minis.forEach((node, what) => {
    dress(node.children[0], b.pics[side][what]); node.setAttribute('aria-label', b.moves[side][what])
    node.className = `b3 mini ${side ? 'em cx' : 'jd'}${mine && mine[0] === side && mine[1] === what ? ' chosen' : ''}`
  })
}

/** The cards of the chase, each with what it costs: laid in a round, they act in it at once. */
function cards() {
  const { state } = game, all = state ? CARDS.map(id => state.menu.find(it => it.id === id)).filter(Boolean) : []
  $('boutCards').replaceChildren(...all.map(it => {
    const b = el('button', `b3 laid ${it.good ? 'gd' : 'em cx'}`); b.append(dress(el('i'), look(it.id, it.good)), el('b', '', it.label), el('small', '', `${it.stars} ★`))
    b.setAttribute('aria-label', `${it.label}. ${it.note}`); b.onclick = () => { play('tap'); tell('power', it.id, -1) }; return b
  }))
}
on('state', () => { if (bout && bout.phase === ROUND && !$('boutCards').childElementCount) cards() })

let said = ''
function heard(r) {
  marks = r.marks || marks
  said = r.seen ? `Ты угадал ход ${r.read} ${plural(r.read, 'раз', 'раза', 'раз')} из ${r.seen}${r.streak > 1 ? `, ${r.streak} подряд` : ''}` : ''
  key = ''
}
async function choose(of, what) {
  const b = bout; if (!b || b.phase !== ROUND || asking) return
  asking = true; side = of; const n = `${b.n}|${b.round}`
  const was = mine; mine = [of, what]; key = ''; play('tap'); pop(moves[of][what], 1.08)
  const r = await ask('move', { side: of, what }, 'bout', true); asking = false
  if (!r) { mine = was; key = ''; return }
  if (`${bout && bout.n}|${bout && bout.round}` !== n) return
  took = b.n; heard(r); burst(moves[of][what], !of, 8)
}
/** What came of one's own choice, once the round is over. */
async function record() {
  const r = await post('move', {}); if (r.error) return
  heard(r); if (!folded && mine) toast(r.hit ? r.streak > 1 ? `Угадано! ${r.streak} подряд` : 'Угадано!' : 'В этот раз мимо')
}
// While a round is on, how one's own side leans is asked after now and then.
on('second', async () => { if (!tg || !bout || bout.phase !== ROUND || !mine || asking || Math.ceil(bout.left) % 3) return; const r = await post('move', {}); if (!r.error && bout && bout.phase === ROUND) heard(r) })
/** Something of others' choices is seen too: a mark flies onto the side that was chosen for, and not onto which move. */
let pushed = ''
on('frame', now => {
  const b = now.bout, name = b && b.phase === ROUND && b.push ? `${b.n}|${b.round}|${b.people}|${b.push}` : ''
  if (!name || name === pushed) return
  pushed = name; if (folded) return
  const to = $(b.push[1] ? 'sideIll' : 'sideGood').getBoundingClientRect(), p = el('i', `fly${b.push[1] ? ' ill' : ''}`); $('fx').append(p)
  const flight = move(p, [{ transform: `translate(${innerWidth / 2}px,${innerHeight * .4}px) scale(1.6)`, opacity: 0 }, { opacity: 1, offset: .3 }, { transform: `translate(${to.left + 20}px,${to.top + 6}px) scale(.8)`, opacity: 1 }], { duration: 620, easing: 'ease-in' })
  if (flight) flight.onfinish = () => p.remove(); else p.remove()
})

// ---------------------------------------------------------------- the last chance
/** Every tap is a step; they go to the server a few at a time. */
function tread(of) {
  if (!bout || bout.phase !== LAST) return
  side = of; steps++; play('tick'); buzz(); pop($(of ? 'stepIll' : 'stepGood'), 1.06)
  const wait = Math.max(0, stepped + 1000 - performance.now())
  clearTimeout(tread.t); tread.t = setTimeout(async () => {
    const many = Math.min(steps, 4); steps = 0; stepped = performance.now()
    if (many && bout && bout.phase === LAST && await ask('steps', { side: of, steps: many }, 'bout')) took = bout ? bout.n : took
  }, wait)
}
$('stepGood').onclick = () => tread(0); $('stepIll').onclick = () => tread(1)

/** One next step for those who chose, once: whom it left may be taken under their care, and that is free. */
function care({ next: [id, who] }) {
  took = 0
  if (game.me.ward) return
  offer(`${who}. Взять под опеку?`, 'Опекать', async () => { if (await ask('adopt', { id }, `a_${game.state.number}_${id}`)) { play('good'); toast('Теперь это твой зверь') } })
}
for (const id of ['boutFace', 'boutName', 'boutLine']) $(id).onclick = () => tell('home')
// What is to come has no place yet: the common camera will be there.
$('boutNext').onclick = () => { play('tap'); tell('home'); toast('Общая камера сама придёт к погоне') }
on('frame', now => show(now.bout, now.next))
