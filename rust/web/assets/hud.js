// What stands over the island: the tug of war between good and ill, the animals by number and whom one cheers on,
// the season, the news and what the camera shows, the vote for the weather, and the buttons of the camera.
import { $, burst, clock, el, game, left, move, on, pop, spaced, tell, toast, wideScreen } from './core.js'
import { castOf, strike } from './impact.js'
import { dress, iconOf, look, ring, write } from './pixel.js'
import { layer, mind, openSheet } from './sheet.js'
import { play } from './sound.js'
import { loud } from './stage.js'
import { ask, buzz } from './tg.js'
import { leads, visit } from './visit.js'

const SEASON = ['Весна', 'Лето', 'Осень', 'Зима'], NEAR = ['зверь', 'стая', 'долина', 'вся земля']

for (const node of document.querySelectorAll('[data-ic]')) dress(node, node.dataset.ic)
for (const node of document.querySelectorAll('canvas[data-t]')) write(node, node.dataset.t, { colour: node.dataset.c, size: +(innerWidth < 360 && node.dataset.narrow || node.dataset.s) || 2 })

// The two rails stand between the top and the bottom, whose heights change with what they hold.
const root = document.documentElement.style
const measure = () => { root.setProperty('--toph', `${$('top').offsetHeight}px`); root.setProperty('--dockh', `${$('bottom').offsetHeight}px`) }
if (window.ResizeObserver) { const watch = new ResizeObserver(measure); watch.observe($('top')); watch.observe($('bottom')) } else setInterval(measure, 1000)

// ---------------------------------------------------------------- good against ill
/** How the island fares, in a word or two, and that word's colour. */
export function fares(state) {
  if (state.ended) return ['Мир погиб', 'red']
  if (state.stage === 1) return ['Золотой век', 'gold']
  if (state.stage === 2) return ['Ад', 'red']
  const m = state.mood
  if (state.brink) return ['На краю', 'ember']
  return m >= 62 ? ['Всё цветёт', 'jade'] : m > 40 ? ['Равновесие', 'ink'] : ['На краю', 'ember']
}
let mood = -1
function showMood(state) {
  const m = Math.round(state.mood), [word, colour] = fares(state)
  document.body.classList.toggle('gold', state.stage === 1); document.body.classList.toggle('hell', state.stage === 2)
  write($('stage'), word, { colour, size: 1.5 })
  if (m === mood) return
  // The side that has won some ground is seen to pull.
  if (mood >= 0) pop($('harmony').querySelector(m > mood ? '[data-ic=leaf]' : '[data-ic=flame]'), 1.35)
  mood = m
  $('ropeGood').style.transform = `scaleX(${m / 100})`; $('knot').style.transform = `translateX(${m}%)`; write($('mood'), m, state.stage === 2 ? {} : { colour: 'dark', edge: false })
  $('harmony').setAttribute('aria-label', `Гармония ${m} из 100: ${word}`)
}

// The world has died: all goes dark, and it is said by whose hand, till the next one is born.
let ended = false
function showEnd(state) {
  const title = state.ended && (state.title || 'Остров погиб') || '', [what, ...who] = title.split('. ')
  $('fallen').hidden = !title
  if (!title) { ended = false; return }
  $('fallenWhat').textContent = what; $('fallenWho').textContent = who.join('. ')
  if (!ended) { ended = true; play('bad') }
}

// ---------------------------------------------------------------- the animals
let kinds = 0; const was = []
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
    if (node.textContent !== count) {
      // A life more shines green for a moment, a life less red.
      if (node.textContent) { pop(node, 1.3); move(node, [{ color: state.counts[n] > was[n] ? '#7dffa8' : '#ff6a45' }, {}], { duration: 1400, easing: 'ease-in' }) }
      node.textContent = count
    }
    was[n] = state.counts[n]
    b.classList.toggle('low', state.counts[n] < 6); b.classList.toggle('mine', game.team === n)
  })
}
/** Cheers a kind on; `n` is its place among the kinds. */
export async function cheer(n) {
  const k = game.state && game.state.kinds[n]; if (!k) return
  play('tap')
  if (!await ask('cheer', { kind: n }, `c_${n}`)) return
  game.team = n; showCounts(game.state); burst($('counts').children[n], true, 10); play('coin')
  toast(`${k.of_many ? `Ты болеешь за ${k.of_many}` : `Твои теперь ${k.many}`}. Самым дружным раз в 5 минут достаётся выводок`)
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
  }
  dress($('voteIcon'), v ? 'rainc' : ['leaf', 'sun', 'rainc', 'snow'][state.season] || 'sun')
  const open = !!v && voted < 0
  orb.classList.toggle('open', open); orb.classList.toggle('voted', voted >= 0); loud('vote', open)
  // What the clock on it counts to is always said: the weather's own time, or a vote and what it costs.
  $('voteName').textContent = v ? 'Голос' : 'Погода'; $('voteFree').textContent = voted >= 0 ? 'Принят' : 'Даром'; $('voteFree').hidden = !v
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
  $('sky').textContent = `${SEASON[state.season]}, год ${state.year} · ${state.breeds && state.breeds.length && Date.now() % 16000 < 8000 ? state.breeds[0] : `мир №${state.number}`}`
  showMood(state); showCounts(state); showVote(state); showEnd(state)
})
on('lost', () => $('live').classList.add('off'))
on('second', tickVote)

// ---------------------------------------------------------------- what is said over the picture
let captionTimer = 0
on('caption', (text, seconds) => {
  const c = $('caption'); c.textContent = text; c.hidden = !text
  clearTimeout(captionTimer); captionTimer = setTimeout(() => { c.hidden = true }, 1000 * Math.max(4, seconds))
})
const FAIR = { good: 'good', gold: 'good', evolve: 'good', wonder: 'good', bad: 'ill', hell: 'ill', loss: 'ill' }
// These three have a sound of their own in the music, and look like the rest.
const WEARS = { evolve: 'gold', wonder: 'gold', loss: 'bad' }

// Only a few things are said over the picture: what was born new to the world, a danger to one's own animal; the end of
// the world has a sheet of its own, and a bout its own place. One at a time. All else goes to the chronicle, which the
// viewer opens; a power is still seen to strike.
const banner = $('banner'), waiting = []
let showing = null, bannerTimer = 0, busy = false
function hear(text, tone, spot) {
  const cast = castOf(text); if (cast) strike(cast)
  keep(text, tone, spot); return cast
}
on('log', (text, tone, spot) => hear(text, tone, spot))
on('news', (text, tone, quiet, spot) => {
  if ([showing, ...waiting].some(one => one && one.text === text)) return
  const cast = hear(text, tone, spot)
  if (!(game.state && game.state.ended)) say({ text, tone, cast, quiet, spot, at: 0 })
})
const warned = {}
on('danger', (text, who) => { if (performance.now() - (warned[text] ?? -1e9) < 300000 || busy) return; warned[text] = performance.now(); say({ text, tone: 'bad', cast: null, quiet: true, spot: { text, tone: 'bad', who }, at: 0 }) })
function say(item) {
  if (busy) return
  if (!showing) return raise(item)
  waiting.push(item); if (waiting.length > 2) waiting.shift()
  hold()
}
// The viewer has gone to see something: what is up makes way.
on('visit', () => { waiting.length = 0; if (showing) lower() })
// A bout begins: whatever is up goes down, and nothing goes up till it is over.
on('bout', on => { busy = on; if (on) { waiting.length = 0; if (showing) lower() } })
function hold() {
  const stay = showing.cast && showing.cast.mine ? 4500 : waiting.length ? 2600 : 6000
  clearTimeout(bannerTimer); bannerTimer = setTimeout(lower, Math.max(0, showing.at + stay - performance.now()))
}
function raise(item) {
  const { text, tone, cast, quiet } = item, side = FAIR[tone], wears = WEARS[tone] || tone
  showing = item; item.at = performance.now()
  banner.hidden = true; void banner.offsetWidth
  banner.className = `banner ${wears}${cast && cast.mine ? ' mine' : ''}`
  dress(banner.querySelector('i'), cast ? look(cast.it.icon || cast.it.id, cast.it.good) : wears === 'gold' ? 'crown' : side === 'good' ? 'leaf' : side === 'ill' ? 'flame' : 'eye')
  banner.querySelector('span').textContent = text; $('bannerTag').hidden = !(cast && cast.mine); banner.hidden = false
  makeWay(wideScreen() ? 0 : banner.offsetHeight + 14)
  loud('news', true)
  banner.classList.toggle('leads', leads(item.spot))
  if (!cast && !quiet) play('drop', .6)
  hold()
}
function lower() {
  if (waiting.length) return raise(waiting.shift())
  showing = null; banner.hidden = true; makeWay(0); loud('news', false)
}
// It leads to what it tells of; one that leads nowhere is only put away.
banner.onclick = () => { const item = showing; if (!item) return; lower(); if (leads(item.spot)) visit(item.spot) }
/** The rails and whatever is said go down by the banner's own height. They are laid out there at once and seen to
 *  glide. */
let way = 0
function makeWay(by) {
  if (by === way) return
  const from = way - by; way = by
  root.setProperty('--news', `${by}px`)
  for (const rail of [$('railL'), $('railR')]) move(rail, [{ transform: `translateY(${from}px)` }, { transform: 'none' }], { duration: 350, easing: 'cubic-bezier(.2,1.2,.4,1)' })
}

// ---------------------------------------------------------------- the chronicle
const annals = []; let book = null
// What was told before this page was opened.
fetch('/api/annals').then(r => r.json()).then(late => { const known = new Set(annals.map(one => one.n)); annals.push(...late.filter(one => !known.has(one.n)).map(one => ({ ...one, side: FAIR[one.tone] || 'plain', at: one.at * 1000 }))); annals.length = Math.min(annals.length, 80) }).catch(() => {})
function keep(text, tone, spot) {
  if (annals.length && annals[0].text === text) return
  annals.unshift({ text, tone, side: FAIR[tone] || 'plain', at: Date.now(), ...spot }); annals.length = Math.min(annals.length, 80)
  if (book && book.isConnected && !$('sheet').hidden) fill()
}
function fill() {
  book.replaceChildren(...annals.map(one => {
    const row = el(leads(one) ? 'button' : 'span', one.side), item = el('li'), ago = Math.floor((Date.now() - one.at) / 60000)
    row.append(el('i'), el('span', '', one.text), el('small', '', ago ? `${ago} мин` : 'сейчас')); if (leads(one)) row.onclick = () => visit(one); item.append(row); return item
  }))
  if (!annals.length) book.append(el('li', '', 'Пока тихо. Всё, что случится, останется здесь'))
}
$('annals').onclick = () => { play('tap'); buzz(); const box = el('div', 'annalsBox'); book = el('ol', 'annalsList'); box.append(book); fill(); openSheet(box, 'Летопись') }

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
