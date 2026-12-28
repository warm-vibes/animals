// The way from the plain page into Telegram, where a viewer has a name and can act. Nothing throws a visitor out by
// itself: what they tapped opens this sheet, which speaks of that very thing, and its link carries it, so that the
// island opens in Telegram on it.
import { capital, el, game, on, stars } from './core.js'
import { card, faceOf, rankOf } from './pixel.js'
import { openSheet } from './sheet.js'

/** What to say to one who wanted `want`: 'p_<power>' or 'p_<power>_<kind>', 'c_<kind>', 'a_<world>_<animal>',
 *  'vote', 'bout', 'o_<offer>', 'b_<auction>'. Gives { title, line, good, power }. */
function words(want) {
  const { state } = game, [what, first, second] = want.split('_'), kinds = state ? state.kinds : []
  const power = what === 'p' && state && [...(state.deck || []), ...state.menu].find(it => it.id === first)
  if (power) {
    const whom = power.of_a_kind && kinds[second] ? `. ${capital(kinds[second].many)}` : ''
    return { title: `${power.label} ${power.id === 'land' ? 'ждут' : 'ждёт'}`, line: `${stars(power.stars)}, и остров ответит сразу${whom}`, good: power.good, power }
  }
  const offer = what === 'o' && state && (state.offers || []).find(o => String(o.id) === want.slice(2))
  if (offer) return { title: offer.name, line: `${capital(offer.line)}. В Telegram это ${stars(offer.price)}`, good: offer.good !== false }
  if (what === 'b') return { title: 'Торг идёт', line: 'Ставки делают в Telegram. Перебьют твою, и звёзды вернутся', good: true }
  if (what === 'c' && kinds[first]) return { title: 'Болей за своих', line: `Это бесплатно. Самым дружным раз в 5 минут достаётся выводок${kinds[first].of_many ? ` ${kinds[first].of_many}` : ''}`, good: true }
  if (what === 'a') return { title: 'Опекай', line: 'Это бесплатно. Над твоим зверем все увидят твоё имя', good: true }
  if (what === 'bout') return { title: 'Выбери ход', line: 'Это бесплатно. Угадай, что сделает другая сторона, и твоё имя увидят все', good: true }
  if (what === 'vote') return { title: 'Твой голос', line: 'Голос бесплатный. Погоду выбирает большинство', good: true }
  return { title: 'Остров ждёт', line: 'В Telegram всё в одно касание: голос и опека бесплатны, а остров запомнит твоё имя', good: true }
}

on('door', want => {
  const { title, line, good, power } = words(want || ''), box = el('div', 'story'), way = el('a', `b3 wide ${good ? 'jd' : 'em cx'}`)
  const { state } = game, link = `web${want ? `-${want}` : ''}`, code = el('figure', 'qr'), picture = el('img')
  way.href = `${(state && state.door) || `https://t.me/${(state && state.bot) || 'animals_reserve_bot'}?start=`}${link}`; way.target = '_blank'; way.rel = 'noopener'
  picture.alt = 'QR-код острова'; picture.src = `/qr/${link}.png`; picture.onerror = () => { code.hidden = true }
  code.append(picture, el('figcaption', '', 'Наведи камеру телефона'))
  way.append(el('b', '', 'В Telegram'))
  const face = power && el('div', 'big')
  if (face) box.append(face)
  box.append(el('p', '', line), code, way)
  openSheet(box, title, good ? 'good' : 'ill')
  if (face) card(face, { good, rank: rankOf(power), name: power.label, price: power.stars, ...faceOf(power, state) })
})

// What the link that opened the island here was carrying, as [what, …], and forgotten once read: in the Mini App's
// own start word, or in the address when it was opened by the bot's button. The start word is still there when the
// page is loaded again; that it was read is remembered by this opening's own signature.
export function wanted(tg) {
  const query = new URLSearchParams(location.search), told = (tg && tg.initDataUnsafe) || {}
  let start = told.start_param || ''
  try { const once = `${start} ${told.hash || ''}`; if (start && sessionStorage.getItem('came') === once) start = ''; else if (start) sessionStorage.setItem('came', once) } catch (_) { /* no store: at worst it is read again */ }
  const link = start || query.get('s') || ''
  if (query.has('s')) history.replaceState(null, '', location.pathname + location.hash)
  return placeOf(link)
}
/** Where a link can lead, by its first word, and how many words may follow it: the server's `link.rs` makes no others,
 *  and `arrive.js` goes there. */
const PLACES = {
  p: [1, 2],
  c: [1, 1],
  a: [2, 2],
  e: [2, 2],
  o: [1, 1],
  b: [1, 1],
  shop: [0, 0],
  friends: [0, 0],
  hall: [0, 0],
  me: [0, 0],
  bout: [0, 0],
  vote: [0, 0],
  land: [0, 0],
  board: [0, 0],
}
/** The first part of a link that is a place here, as [what, …]: its parts stand in any order, a friend's code and the
 *  place it was met at among them. Nothing in a link written otherwise. */
export function placeOf(link) {
  if (!/^[A-Za-z0-9_-]{1,64}$/.test(link)) return []
  for (const part of link.split('-')) { const [what, ...rest] = part.split('_'), many = Object.hasOwn(PLACES, what) && PLACES[what]; if (many && rest.length >= many[0] && rest.length <= many[1] && rest.every(Boolean)) return [what, ...rest] }
  return []
}
