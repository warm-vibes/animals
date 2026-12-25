// What stands over the island: the tug of war between good and ill, the animals by number and whom one cheers on,
// the season, the news and what the camera shows, the vote for the weather, and the buttons of the camera.
import { $, burst, clock, el, game, left, on, pop, spaced, tell, toast } from './core.js'
import { dress, iconOf, look, ring, write } from './pixel.js'
import { layer, mind } from './sheet.js'
import { play } from './sound.js'
import { ask, buzz } from './tg.js'

const SEASON = ['Весна', 'Лето', 'Осень', 'Зима'], NEAR = ['зверь', 'стая', 'долина', 'вся земля']

for (const node of document.querySelectorAll('[data-ic]')) dress(node, node.dataset.ic)
for (const node of document.querySelectorAll('canvas[data-t]')) write(node, node.dataset.t, { colour: node.dataset.c, size: +(innerWidth < 360 && node.dataset.narrow || node.dataset.s) || 2 })

// ---------------------------------------------------------------- good against ill
/** How the island fares, in a word or two, and that word's colour. */
export function fares(state) {
  if (state.ended) return ['Мир погиб', 'red']
  if (state.stage === 1) return ['Золотой век', 'gold']
  if (state.stage === 2) return ['Ад', 'red']
  const m = state.mood
  return m >= 62 ? ['Всё цветёт', 'jade'] : m > 40 ? ['Равновесие', 'ink'] : ['На краю', 'ember']
}
let mood = -1
function showMood(state) {
  const m = Math.round(state.mood), [word, colour] = fares(state)
  document.body.classList.toggle('gold', state.stage === 1); document.body.classList.toggle('hell', state.stage === 2)
  write($('stage'), word, { colour, size: 1.5 })
  if (m === mood) return
  mood = m
  $('ropeGood').style.transform = `scaleX(${m / 100})`; $('knot').style.transform = `translateX(${m}%)`; write($('mood'), m)
  $('harmony').setAttribute('aria-label', `Гармония ${m} из 100: ${word}`)
}

// ---------------------------------------------------------------- the animals
let kinds = 0
function showCounts(state) {
  if (kinds !== state.kinds.length) {
    kinds = state.kinds.length
    $('counts').replaceChildren(...state.kinds.map((k, n) => {
      const b = el('button', 'kind'), i = el('i'); i.style.backgroundImage = `url(/art/${k.art}_atlas.png)`
      b.append(i, el('b')); b.setAttribute('aria-label', `Болеть: ${k.many}`); b.onclick = () => cheer(n); return b
    }))
  }
  ;[...$('counts').children].forEach((b, n) => {
    const count = spaced(state.counts[n]), node = b.lastChild
    if (node.textContent !== count) { if (node.textContent) pop(node, 1.3); node.textContent = count }
    b.classList.toggle('low', state.counts[n] < 6); b.classList.toggle('mine', game.team === n)
  })
}
/** Cheers a kind on; `n` is its place among the kinds. */
export async function cheer(n) {
  const k = game.state && game.state.kinds[n]; if (!k) return
  play('tap')
  if (!await ask('cheer', { kind: n }, `c_${n}`)) return
  game.team = n; showCounts(game.state); burst($('counts').children[n], true, 10); play('coin')
  toast(`Ты болеешь: ${k.many}. Самым дружным раз в 5 минут достаётся выводок`)
}

// ---------------------------------------------------------------- the vote for the weather
let voted = -1, asking = '', longest = 60
const orb = $('orb'), fan = $('voteFan')
const fanOpen = () => fan.classList.contains('on')
const shutFan = () => { if (fanOpen()) { fan.classList.remove('on'); orb.setAttribute('aria-expanded', 'false'); mind() } }
layer(4, fanOpen, shutFan)
function showVote(state) {
  const v = state.vote, key = v ? v[1].map(c => c[0]).join() : ''
  if (key !== asking) {
    asking = key; voted = -1; if (!v) shutFan(); else longest = Math.max(60, v[0])
    $('voteChoices').replaceChildren(...(v ? v[1] : []).map(([name], n) => {
      const b = el('button', 'choice'), power = state.menu.find(it => it.label === name)
      b.append(el('i', 'level'), iconOf(look(power ? power.id : '', !power || power.good)), el('small', '', name), el('b')); b.setAttribute('aria-label', `Голос: ${name}`)
      b.onclick = () => vote(n, name); return b
    }))
    dress($('voteIcon'), v ? 'rainc' : ['leaf', 'sun', 'rainc', 'snow'][state.season] || 'sun')
  }
  orb.classList.toggle('open', !!v && voted < 0); orb.classList.toggle('voted', voted >= 0)
  if (v) {
    const all = v[1].reduce((sum, c) => sum + c[1], 0)
    ;[...$('voteChoices').children].forEach((b, n) => { b.firstChild.style.transform = `scaleY(${all ? v[1][n][1] / all : 0})`; b.lastChild.textContent = v[1][n][1]; b.classList.toggle('mine', voted === n) })
  }
  tickVote()
}
function tickVote() {
  const { state } = game; if (!state) return
  const s = left(state.vote ? state.vote[0] : state.next_vote)
  write($('voteClock'), clock(s), { size: 1.5, colour: state.vote && s < 10 ? 'red' : 'ink' })
  ring($('voteRing'), 29, state.vote ? s / longest : 0, '#ffd25e')
}
async function vote(n, name) {
  play('tap')
  if (!await ask('vote', { choice: n }, 'vote')) return
  voted = n; showVote(game.state); play('coin'); burst($('voteChoices').children[n] || orb, true, 8)
  toast(`Твой голос: ${name.toLowerCase()}`); setTimeout(shutFan, 700)
}
orb.onclick = () => {
  play('tap'); buzz()
  const { state } = game; if (!state) return
  if (!state.vote) return toast(`Голосование за погоду через ${clock(left(state.next_vote))}`)
  if (fanOpen()) return shutFan()
  fan.classList.add('on'); orb.setAttribute('aria-expanded', 'true'); mind()
}
// A touch anywhere else puts the choices away.
addEventListener('pointerdown', e => { if (fanOpen() && !fan.contains(e.target) && !orb.contains(e.target)) shutFan() }, true)

// ---------------------------------------------------------------- the numbers
on('state', () => {
  const { state } = game
  $('live').classList.toggle('off', !state.live)
  $('live').lastChild.textContent = state.watching > 1 ? spaced(state.watching) : 'эфир'
  $('sky').textContent = `${SEASON[state.season]}, год ${state.year} · мир №${state.number}`
  showMood(state); showCounts(state); showVote(state)
})
on('lost', () => $('live').classList.add('off'))
on('second', tickVote)

// ---------------------------------------------------------------- what is said over the picture
let captionTimer = 0, bannerTimer = 0
on('caption', (text, seconds) => {
  const c = $('caption'); c.textContent = text; c.hidden = !text
  clearTimeout(captionTimer); captionTimer = setTimeout(() => { c.hidden = true }, 1000 * Math.max(4, seconds))
})
const FAIR = { good: 'good', gold: 'good', bad: 'ill', hell: 'ill' }
on('news', (text, tone) => {
  const b = $('banner'); b.hidden = true; void b.offsetWidth
  b.className = `banner ${tone}`; dress(b.querySelector('i'), tone === 'gold' ? 'crown' : FAIR[tone] === 'good' ? 'leaf' : FAIR[tone] === 'ill' ? 'flame' : 'eye')
  b.querySelector('span').textContent = text; b.hidden = false; document.body.classList.add('news')
  clearTimeout(bannerTimer); bannerTimer = setTimeout(() => { b.hidden = true; document.body.classList.remove('news') }, 6000)
  if (tone !== 'plain') buzz(FAIR[tone] === 'good' ? 'ok' : 'bad')
  deeds.unshift([text, FAIR[tone] || 'plain']); deeds.length = Math.min(deeds.length, 8); deed = 0; tellDeed()
})

// The deeds of late, one line at a time: the newest as it comes, and then the last eight round and round. Before
// the first of them there is no line at all.
const deeds = []; let deed = 0, sinceDeed = 0
function tellDeed() {
  sinceDeed = 0
  const line = el('span', `deed ${deeds[deed][1]}`), box = $('ticker'), old = box.lastChild
  line.append(el('i'), el('b', '', deeds[deed][0])); box.append(line); box.hidden = false
  if (line.animate) line.animate([{ transform: 'translateY(100%)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 300, easing: 'cubic-bezier(.2,1.3,.4,1)' })
  while (box.childElementCount > 2) box.firstElementChild.remove()
  if (!old) return
  const gone = old.animate && old.animate([{ transform: 'none', opacity: 1 }, { transform: 'translateY(-100%)', opacity: 0 }], { duration: 180, fill: 'forwards' })
  if (gone) gone.onfinish = () => old.remove(); else old.remove()
}
on('second', () => { if (deeds.length > 1 && ++sinceDeed >= 5) { deed = (deed + 1) % deeds.length; tellDeed() } })

// ---------------------------------------------------------------- the camera's buttons
let seen = ''
on('frame', now => {
  const key = `${now.free}${now.far}${now.scale}`
  if (key === seen) return
  seen = key
  $('back').hidden = !now.free; $('map').hidden = now.far; $('scale').hidden = !now.free
  $('scaleName').textContent = NEAR[now.scale]
  ;[...$('pips').children].forEach((p, n) => p.classList.toggle('on', n === now.scale))
  $('wait').classList.add('gone')
})
for (const name of ['back', 'map']) $(name).addEventListener('click', () => { play('tap'); buzz() })
$('harmony').onclick = () => { play('tap'); buzz(); tell('board') }
