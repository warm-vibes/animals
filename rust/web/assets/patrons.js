// Whose island it is: how the tug of war stands and what its ends mean, and the board of those who gave the most.
//
// `/now` tells of them as `patrons`, the most generous first, and without it there is no board:
//   { name, stars, good }   good: whether more of what they did was for good than for ill
import { $, el, game, on, plural, spaced } from './core.js'
import { fares } from './hud.js'
import { iconOf, written } from './pixel.js'
import { openSheet } from './sheet.js'
import { play } from './sound.js'

const patrons = () => game.state && game.state.patrons || []
on('state', () => { $('patrons').hidden = !patrons().length })
$('patrons').onclick = () => { play('tap'); show() }
on('board', show)

const watching = n => `${plural(n, 'Смотрит', 'Смотрят', 'Смотрят')} ${spaced(n)}`
function show() {
  const { state } = game; if (!state) return
  const box = el('div', 'board'), mood = Math.round(state.mood), war = el('div', 'war'), good = el('span'), ill = el('span', 'ill')
  // Neither side is ever drawn so narrow that its number does not fit.
  good.style.flexGrow = Math.max(18, mood); ill.style.flexGrow = Math.max(18, 100 - mood)
  good.append(iconOf('leaf'), el('b', '', String(mood))); ill.append(el('b', '', String(100 - mood)), iconOf('flame')); war.append(good, ill)
  box.append(war, el('p', '', `${fares(state)[0]}. От 86 начинается золотой век, а с 27 вниз открывается ад. Решают все, кто смотрит.`))
  const list = patrons().slice(0, 10)
  if (list.length) {
    const rows = el('ol', 'patrons')
    rows.append(...list.map((p, n) => {
      const row = el('li', p.good === false ? 'ill' : ''), who = el('span', 'who')
      who.append(el('b', '', p.name), el('small', '', p.good === false ? 'Поджигатель' : 'Спаситель'))
      row.append(el('i', `place p${n + 1}`, n + 1), who, written(`${p.stars}*`, { colour: 'gold', size: 1.5 })); return row
    }))
    box.append(rows)
  }
  box.append(el('small', 'fine', `Мир №${state.number}, год ${state.year}. ${watching(Math.max(1, state.watching || 1))}`))
  openSheet(box, 'Чей остров')
}
