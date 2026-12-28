// «Древо»: the species of the wild, who came from whom, whose blood runs in them, and what they were the first to grow.
import { el } from './cards.js'

const ago = m => m < 1 ? 'только что' : m < 90 ? `${m} мин назад` : `${Math.round(m / 60)} ч назад`

/** The sheet's children, made of what the sea says: see `tree` in evolve.rs. */
export function grove(tree, fate, close) {
  const shut = el('button', 's-shut', '×'); shut.setAttribute('aria-label', 'Закрыть'); shut.onclick = close
  if (!tree) return [shut, el('h2', '', 'Древо'), el('p', '', 'Вода ещё вспоминает, кто от кого. Загляни через минуту.')]
  const kinds = tree.kinds, has = id => kinds.some(k => k[0] === id), list = el('ul', 'g-kinds'), put = new Set()
  const row = (k, deep) => {
    const [id, name, now, from, began, ended, hue, hunts, blood] = k; if (put.has(id)) return; put.add(id)
    const li = el('li', ended < 0 ? '' : 'gone'), dot = el('i'); li.style.setProperty('--deep', Math.min(5, deep)); dot.style.background = `hsl(${hue * 360 / 256} 75% 60%)`
    const words = [hunts ? 'охотятся' : 'собирают', blood ? `из рода ${blood}` : '', ended < 0 ? `появились ${ago(began)}` : `исчезли ${ago(ended)}`].filter(Boolean).join(' · ')
    li.append(dot, el('b', '', name), el('em', '', now ? `${now}` : ''), el('small', '', words)); list.append(li); for (const c of kinds) if (c[3] === id) row(c, deep + 1)
  }
  for (const k of kinds) if (!has(k[3])) row(k, 0)
  for (const k of kinds) row(k, 0)
  const blood = tree.blood.filter(b => b[1] || b[2]).map(([who, of, hunt]) => el('p', '', `Потомки рода ${who}: ${of}% диких${hunt ? `, ${hunt}% хищников` : ''}`))
  const organs = tree.organs.filter(o => o[2]).map(([organ, when, who, whose, gone]) => { const li = el('li', gone ? 'gone' : ''); li.append(el('i'), el('b', '', organ[0].toUpperCase() + organ.slice(1)), el('em'), el('small', '', `первыми отрастили ${who}${whose ? `, из рода ${whose}` : ''}, ${ago(when)}`)); return li })
  const grown = el('ul', 'g-kinds'); grown.append(...organs)
  const hours = el('ul', 'g-kinds'); hours.append(...(fate ? fate.hour : []).map(([name, chance, who]) => { const li = el('li'); li.append(el('i'), el('b', '', name), el('em', '', `${chance}%`), el('small', '', who)); return li }))
  return [shut, el('h2', '', 'Древо'), el('p', 's-dim', `Диких в воде ${tree.wild}. Никто их не придумывал: кто ест и успевает родить, тот и остаётся.`), ...blood, list, ...(organs.length ? [el('h2', '', 'Кто что отрастил'), grown] : []), ...(fate ? [el('h2', '', 'Беды: шанс на ближайший час'), hours, el('p', 's-dim', `Шанс зависит от самой воды: кого слишком много, того и ждёт мор.${fate.deaths ? ` Вода уже умирала: ${fate.deaths}.` : ''}`)] : [])]
}
