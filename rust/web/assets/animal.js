// An animal picked on the island: its card, its story and the taking of it under one's care; and one's own animal,
// always at hand.
import { $, burst, capital, el, game, on, pop, tell, toast } from './core.js'
import { card, enliven, RARE, sprite } from './pixel.js'
import { layer, mind } from './sheet.js'
import { play } from './sound.js'
import { ask, buzz, readMe } from './tg.js'

const box = $('animal'), story = $('animalStory'), act = $('animalAct')
let shown = null, timer = 0

// How each kind lives, in the kinds' order: true of every one of them.
const NATURE = ['Ходит стадом и кормится лугом', 'Живёт в одиночку, ловит зайцев и тетеревов', 'Охотится стаей на оленей и зайцев', 'Живёт в одиночку, спасается прыжком', 'Держится стаи, ест понемногу']
// The fewer of a kind are left, the rarer its card.
const rankOf = count => count < 6 ? 3 : count < 15 ? 2 : count < 40 ? 1 : 0

const isOpen = () => box.classList.contains('on')
export function hideAnimal() { clearTimeout(timer); if (!isOpen()) return; box.classList.remove('on'); document.body.classList.remove('picked'); shown = null; enliven(null); mind() }
layer(5, isOpen, hideAnimal)
$('animalShut').onclick = hideAnimal

/** Shows the card of an animal as the viewer's `tap` gives it: { id, name, kind, ward }, and once the feed tells
 *  them also { gen, story: [line, …] }. */
export function showAnimal(a) {
  const { state } = game; if (!state) return
  const n = state.kinds.findIndex(k => k.one === a.kind), count = state.counts[n] || 0, own = game.me.ward && game.me.ward.id === a.id
  shown = a; play('tap'); buzz()
  box.classList.add('on'); document.body.classList.add('picked')
  const picture = $('animalCard'); card(picture, { good: true, rank: rankOf(count), name: a.name, art: n < 0 ? 'herbivore' : state.kinds[n].art, season: state.season }); enliven(picture)
  $('animalName').textContent = a.name
  $('animalKind').textContent = capital(a.kind) + (a.gen > 1 ? ` · ${a.gen}-е поколение` : '') + (rankOf(count) ? ` · ${RARE[rankOf(count)].toLowerCase()} карта` : '')
  const lines = a.story && a.story.length ? a.story.slice(0, 3) : [NATURE[n], count < 6 ? `Из последних: на острове осталось ${count}` : `Таких на острове сейчас ${count}`].filter(Boolean)
  lines.unshift(own ? 'Под твоей опекой' : a.ward ? `Под опекой: ${a.ward}` : 'Пока без опекуна. Возьми под опеку, и все увидят твоё имя')
  story.replaceChildren(...lines.map(line => el('li', '', line)))
  act.hidden = !!a.ward && !own; act.querySelector('b').textContent = own ? 'Найти' : 'Опекать'
  clearTimeout(timer); timer = setTimeout(hideAnimal, 12000); mind()
}
box.addEventListener('pointerdown', () => { clearTimeout(timer); timer = setTimeout(hideAnimal, 20000) })

act.onclick = async () => {
  const a = shown; if (!a) return
  if (game.me.ward && game.me.ward.id === a.id) { hideAnimal(); return tell('fly', game.me.ward) }
  act.disabled = true
  const taken = await ask('adopt', { id: a.id }, `a_${game.state.number}_${a.id}`)
  act.disabled = false
  if (!taken) return
  burst(act, true); play('good'); hideAnimal(); toast(`${a.name} теперь под твоей опекой`)
  // Known here from this moment; a server that tells of wards says it better when next asked.
  if (!game.me.ward) { game.me.ward = { id: a.id, name: a.name, kind: game.state.kinds.findIndex(k => k.one === a.kind), generation: 1, last: '' }; tell('me'); pop($('ward')) }
}

// ---------------------------------------------------------------- one's own
// `/api/me` tells of it as `ward`: { id, name, kind, generation, last, at }, and says null when there is none. Until
// the server does, the button is there from the moment an animal is taken till the page is closed or it dies.
const own = $('ward')
let dressed = ''
function showOwn() {
  const { state, me } = game, w = me.ward, kind = w && state && state.kinds[w.kind]
  own.hidden = !kind; if (!kind) { dressed = ''; return }
  const key = `${w.id}|${w.name}|${w.generation}`
  if (key === dressed) return
  dressed = key
  $('wardFace').replaceChildren(sprite(kind.art, 1.5)); $('wardName').textContent = w.name
  $('wardLine').hidden = !(w.generation > 1); $('wardLine').textContent = w.generation
  own.setAttribute('aria-label', `Мой зверь: ${w.name}`)
}
on('me', showOwn); on('state', showOwn)
own.onclick = () => { const w = game.me.ward; play('tap'); buzz(); pop(own); if (w.last) toast(`${w.name}. ${w.last}`); tell('fly', w) }

// How it fares is asked anew once a minute, of a server that tells of it.
let since = 0
on('second', () => { if (game.wards && ++since >= 60) { since = 0; readMe() } })
// The news names whoever's animal has died; when it is one's own, the button goes until the server names an heir.
on('news', text => {
  const w = game.me.ward
  if (w && game.me.name && text.startsWith(`Погиб подопечный ${w.name} (${game.me.name})`)) { game.me.ward = null; tell('me'); if (game.wards) setTimeout(readMe, 3000) }
})
