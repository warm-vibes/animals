// The way from the plain page into Telegram, where a viewer has a name and can act. Nothing throws a visitor out by
// itself: what they tapped opens this sheet, which speaks of that very thing, and only its button leaves the page.
import { capital, el, game, on, stars } from './core.js'
import { card, look, rarity } from './pixel.js'
import { openSheet } from './sheet.js'

/** What to say to one who wanted `want`: 'p_<power>' or 'p_<power>_<kind>', 'c_<kind>', 'a_<world>_<animal>',
 *  'vote', 'o_<offer>', 'b_<auction>'. Gives { title, line, good, power }. */
function words(want) {
  const { state } = game, [what, first, second] = want.split('_'), kinds = state ? state.kinds : []
  const power = what === 'p' && state && state.menu.find(it => it.id === first)
  if (power) {
    const whom = power.of_a_kind && kinds[second] ? `. ${capital(kinds[second].many)}` : ''
    return { title: `${power.label} ${power.id === 'land' ? 'ждут' : 'ждёт'}`, line: `${stars(power.stars)}, и остров ответит сразу${whom}`, good: power.good, power }
  }
  const offer = what === 'o' && state && (state.offers || []).find(o => String(o.id) === want.slice(2))
  if (offer) return { title: offer.name, line: `${capital(offer.line)}. В Telegram это ${stars(offer.price)}`, good: offer.good !== false }
  if (what === 'b') return { title: 'Торг идёт', line: 'Ставки делают в Telegram. Перебьют твою, и звёзды вернутся', good: true }
  if (what === 'c' && kinds[first]) return { title: 'Болей за своих', line: `Это бесплатно. Самым дружным раз в 5 минут достаётся выводок${kinds[first].of_many ? ` ${kinds[first].of_many}` : ''}`, good: true }
  if (what === 'a') return { title: 'Опекай', line: 'Это бесплатно. Над твоим зверем все увидят твоё имя', good: true }
  if (what === 'vote') return { title: 'Твой голос', line: 'Голос бесплатный. Погоду выбирает большинство', good: true }
  return { title: 'Остров ждёт', line: 'В Telegram всё в одно касание: голос и опека бесплатны, а остров запомнит твоё имя', good: true }
}

on('door', want => {
  const { title, line, good, power } = words(want || ''), box = el('div', 'story'), way = el('a', `b3 wide ${good ? 'jd' : 'em cx'}`)
  // The bot's link does not carry what was wanted yet: it opens the island.
  way.href = `https://t.me/${(game.state && game.state.bot) || 'animals_reserve_bot'}?start=site`
  way.append(el('b', '', 'В Telegram'))
  const face = power && el('div', 'big')
  if (face) box.append(face)
  box.append(el('p', '', line), way)
  openSheet(box, title, good ? 'good' : 'ill')
  if (face) card(face, { good, rank: rarity(power.stars), name: power.label, price: power.stars, icon: look(power.id, good) })
})
