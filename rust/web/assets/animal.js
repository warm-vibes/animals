// An animal picked on the island: its card, its story and the taking of it under one's care; and one's own animal,
// always at hand.
import { $, burst, capital, el, game, move, on, pop, stars, tell, toast } from './core.js'
import { card, enliven, RARE, sprite, write } from './pixel.js'
import { drawer, layer, mind, openSheet, shutSheet } from './sheet.js'
import { play } from './sound.js'
import { ask, buzz, own as keep, post, readMe, tg } from './tg.js'


const box = $('animal'), story = $('animalStory'), act = $('animalAct'), gift = $('animalGift'), watch = $('animalWatch')
let shown = null, timer = 0, soon = 0, watching = 0

// How each kind lives, in the kinds' order: true of every one of them.
const NATURE = ['Ходит стадом и кормится лугом', 'Живёт в одиночку, ловит зайцев и тетеревов', 'Охотится стаей на оленей и зайцев', 'Живёт в одиночку, спасается прыжком', 'Держится стаи, ест понемногу']
// The fewer of a kind are left, the rarer its card.
const rankOf = count => count < 6 ? 3 : count < 15 ? 2 : count < 40 ? 1 : 0

const isOpen = () => box.classList.contains('on')
export function hideAnimal() { clearTimeout(timer); clearTimeout(soon); if (!isOpen()) return; box.classList.remove('on'); document.body.classList.remove('picked'); shown = null; enliven(null); mind() }
layer(5, isOpen, hideAnimal)
// Shut by its cross, the card takes the camera's going along with it; shut by itself, it leaves it be.
$('animalShut').onclick = () => { tell('unwatch'); hideAnimal() }
drawer(box, [$('animalGrab'), $('animalCard')], hideAnimal)

// A second tap in the same place, within 320 ms of the first, draws the island nearer, and the card must neither catch
// it nor be opened by the first: it waits a little, and is deaf to fingers for a little more. That the first tap has
// found an animal is seen at once by a ring about it.
const WAITS = 200, DEAF = 160
/** Shows the card of an animal, tapped at `x`, `y` of the page, as the viewer's `tap` gives it: { id, name, kind,
 *  ward, line }: `line` is which generation of its keeper's line it is. The rest of its life comes a moment later. */
export function showAnimal(a, x, y) {
  if (!game.state) return
  const ring = el('i', 'ping'), about = `translate(${x}px,${y}px)`; $('fx').append(ring)
  const spread = move(ring, [{ transform: `${about} scale(.4)`, opacity: 1 }, { transform: `${about} scale(1.5)`, opacity: 0 }], { duration: 520, easing: 'ease-out' })
  if (spread) spread.onfinish = () => ring.remove(); else ring.remove()
  play('tap'); buzz()
  clearTimeout(soon); soon = setTimeout(() => open(a), WAITS)
}
/** What may be given to a kind from its animal's card: a litter, or when few of it are left, more of them. */
function giftFor(n) {
  const { state } = game, few = state.counts[n] < 6, of = id => state.menu.find(it => it.id === id)
  return n < 0 ? null : few && of('ark') || state.counts[n] && of('litter') || null
}
function open(a) {
  const { state } = game
  const n = state.kinds.findIndex(k => k.one === a.kind), count = state.counts[n] || 0, own = game.me.ward && game.me.ward.id === a.id
  shown = a
  box.classList.add('on', 'deaf'); setTimeout(() => box.classList.remove('deaf'), DEAF); document.body.classList.add('picked')
  const picture = $('animalCard'); card(picture, { good: true, rank: rankOf(count), name: a.name, art: n < 0 ? 'herbivore' : state.kinds[n].art, season: state.season }); enliven(picture)
  $('animalName').textContent = a.name
  $('animalKind').textContent = capital(a.kind) + (a.line > 1 ? ` · ${a.line}-е поколение` : '') + (rankOf(count) ? ` · ${RARE[rankOf(count)].toLowerCase()} карта` : '')
  const lines = [NATURE[n], count < 6 ? `Из последних: на острове осталось ${count}` : `Таких на острове сейчас ${count}`].filter(Boolean)
  lines.unshift(own ? 'Под твоей опекой' : a.ward ? `Под опекой: ${a.ward}` : 'Пока без опекуна. Возьми под опеку, и все увидят твоё имя')
  story.replaceChildren(...lines.map(line => el('li', '', line)))
  act.hidden = !!a.ward && !own; act.querySelector('b').textContent = own ? 'Найти' : 'Опекать'
  // Caring is free and once; giving is for any animal, and stands alone and large where the animal has its carer.
  const it = giftFor(n); gift.hidden = !it
  if (it) {
    gift.querySelector('b').textContent = it.id === 'ark' ? 'Призвать ещё' : act.hidden ? 'Подарить выводок' : 'Выводок'
    write($('giftPrice'), `${it.stars}*`, { colour: 'dark', size: 2, edge: false }); gift.dataset.power = it.id; gift.dataset.kind = n
    gift.setAttribute('aria-label', `${it.label}: ${state.kinds[n].many}, ${stars(it.stars)}`)
  }
  watchWords()
  clearTimeout(timer); timer = setTimeout(hideAnimal, 12000); mind()
  recall(a, own)
}
/** Its life as the server tells it, written over what is true of any of its kind. */
async function recall(a, own) {
  let life = null
  try { const r = await fetch(`/api/life/${a.id}`); if (r.ok) life = await r.json() } catch (_) {}
  if (!life || shown !== a) return
  const kin = [life.mother && `мать ${life.mother.name}`, life.father && `отец ${life.father.name}`].filter(Boolean).join(', ')
  const lines = [
    own ? 'Под твоей опекой' : life.keeper ? `Под опекой: ${life.keeper}` : 'Пока без опекуна. Возьми под опеку, и все увидят твоё имя',
    [life.age, life.state_words].filter(Boolean).join(', '), life.breed && `${capital(life.breed)}${life.breed_why ? `: ${life.breed_why}` : ''}`, ...life.lines.slice(0, 3), kin && capital(kin), life.line[0],
  ].filter(Boolean)
  story.replaceChildren(...lines.map(line => el('li', '', capital(line))))
  $('animalKind').textContent = capital(life.called) + (life.generation > 1 ? ` · ${life.generation}-е поколение` : '')
  // Several may keep one animal: the server says whether there is room for one more.
  if (!own) act.hidden = !life.free
  const words = gift.querySelector('b'); if (gift.dataset.power === 'litter') words.textContent = act.hidden ? 'Подарить выводок' : 'Выводок'
}
box.addEventListener('pointerdown', () => { clearTimeout(timer); timer = setTimeout(hideAnimal, 20000) })

// The hand opens on that very card, for that very kind: what is left is to pay.
gift.onclick = () => tell('power', gift.dataset.power, +gift.dataset.kind)

// The camera goes along with the animal of the card, or stops, and says which animal it goes along with, 0 for none.
const watchWords = () => { watch.querySelector('b').textContent = shown && watching === shown.id ? 'Не следить' : 'Следить' }
on('watched', id => { watching = id; watchWords() })
watch.onclick = () => { if (shown) tell('watch', shown) }

act.onclick = async () => {
  const a = shown; if (!a) return
  if (game.me.ward && game.me.ward.id === a.id) { hideAnimal(); return tell('fly', game.me.ward) }
  const old = game.me.ward
  if (old) return swap(old, a)
  act.disabled = true
  const taken = await ask('adopt', { id: a.id }, `a_${game.state.number}_${a.id}`)
  act.disabled = false
  if (!taken) return
  burst(act, true); play('good'); hideAnimal(); toast(`${a.name} теперь под твоей опекой`)
  // Known here from this moment; a server that tells of wards says it better when next asked.
  if (!game.me.ward) { game.me.ward = { id: a.id, name: a.name, kind: game.state.kinds.findIndex(k => k.one === a.kind), generation: 1, last: '' }; tell('me'); pop($('ward')) }
}

// One has an animal already: it is shown, and may be changed for this one.
function swap(old, a) {
  const box = el('div', 'story'), find = el('button', 'b3 jd wide'), change = el('button', 'b3 gd wide')
  find.append(el('b', '', 'Найти')); change.append(el('b', '', 'Сменить'))
  find.onclick = () => { shutSheet(); hideAnimal(); tell('fly', old) }
  change.onclick = async () => {
    change.disabled = true
    if (await ask('adopt', { id: a.id, swap: true })) { game.me.ward = null; burst(act, true); play('good'); hideAnimal(); shutSheet(); toast(`${a.name} теперь под твоей опекой`); setTimeout(readMe, 1500) }
    change.disabled = false
  }
  box.append(el('p', '', `Сейчас с тобой ${old.name}. Найти или взять вместо ${a.name}?`), find, change); openSheet(box, 'Твой зверь', 'good')
}

// How one's animal ended, said once: what took it, and who of its family goes on.
on('passed', w => {
  let known = ''; try { known = localStorage.getItem('passed') || '' } catch (_) { /* told again, then */ }
  if (known === w.passed) return
  try { localStorage.setItem('passed', w.passed) } catch (_) { /* as above */ }
  const box = el('div', 'story'), go = el('button', 'b3 jd wide'); go.append(el('b', '', w.id ? 'К зверю' : 'Понятно'))
  go.onclick = () => { shutSheet(); if (w.id) tell('fly', w) }
  box.append(el('p', '', w.passed), el('p', '', w.id ? `Твой род продолжает ${w.name}` : 'Выбери нового зверя: коснись любого на острове'), go); openSheet(box, 'Прощание', 'good')
})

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
  $('wardFace').replaceChildren(sprite(kind.art, 2)); $('wardName').textContent = w.name
  $('wardLine').hidden = !(w.generation > 1); $('wardLine').textContent = w.generation
  own.setAttribute('aria-label', `Мой зверь: ${w.name}`)
}
on('me', showOwn); on('state', showOwn)
own.onclick = async () => {
  play('tap'); buzz(); pop(own)
  // Where it is this moment, not when it was last asked of.
  if (tg) { const r = await post('mine', {}), w = 'ward' in r ? keep(r.ward) : null; if (w) { game.me.ward = w; tell('me') } }
  if (game.me.ward) tell('fly', game.me.ward)
}

// How it fares is asked anew once a minute, of a server that tells of it.
let since = 0
on('second', () => { if (game.wards && ++since >= 60) { since = 0; readMe() } })
// Whether anything threatens it, asked now and then: that alone of all that befalls it is said aloud.
let unasked = 20
on('second', async () => { if (!tg || ++unasked < 40) return; unasked = 0; const r = await post('mine', {}); if (r.danger) tell('danger', r.danger, r.ward && r.ward.id)
  if ('ward' in r) { game.wards = true; const w = keep(r.ward), was = game.me.ward; if ((w && w.id) !== (was && was.id)) { game.me.ward = w; tell('me') } else if (w) Object.assign(was, w) } })
// The chronicle names whoever's animal has died; when it is one's own, the button goes until the server names an heir.
on('log', text => {
  const w = game.me.ward
  if (w && game.me.name && text.startsWith(`Погиб подопечный ${w.name} (${game.me.name})`)) { game.me.ward = null; tell('me'); if (game.wards) setTimeout(readMe, 3000) }
})
