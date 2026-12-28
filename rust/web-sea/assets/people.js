// Those who play: the ranks their stars give, the light that goes with them, one's friends and what they bring, the
// hall of the most generous, the thanks after a payment, and the place of the page a link opens. All names come from
// the server as they may be shown, and go on the page as text and never as markup.
import { el } from './cards.js'

const $ = id => document.getElementById(id), { sin, cos, floor } = Math
let how = {}, told = null, ranks = [], hidden = false, admin = false, able = false

/** Where a link can lead, by its first word: the server's `link.rs` makes no others. */
const PLACES = {
  p: power => how.offer(power),
  shop: () => how.shop(),
  edit: () => { how.say({ edit: 'open' }) },
  kin: () => how.kin(),
  friends: () => sheet(),
  hall: () => hall(),
  me: () => { },
  land: () => how.land(),
  up: () => how.up(),
}
/** Goes where the link that opened the page leads, once: `start` is the signed word of a Mini App's link, or what the
 *  bot's own button carried in the address. */
export function arrive(tg) {
  let start = tg && tg.initDataUnsafe && tg.initDataUnsafe.start_param || ''
  // A page loaded again still has the word: that it was followed is remembered by this opening's own signature.
  try { const once = `${start} ${tg && tg.initDataUnsafe && tg.initDataUnsafe.hash || ''}`; if (start && sessionStorage.getItem('sea-came') === once) start = ''; else if (start) sessionStorage.setItem('sea-came', once) } catch { /* no memory here: at worst it is followed again */ }
  const asked = new URLSearchParams(location.search).get('s'); if (asked !== null) history.replaceState(null, '', location.pathname + location.hash)
  const place = placeOf(start || asked || ''); if (place) PLACES[place[0]](place[1])
}
/** The first part of a link that is a place here, as [word, what]; nothing in a word written otherwise. */
export function placeOf(link) {
  if (!/^[A-Za-z0-9_-]{1,64}$/.test(link)) return null
  for (const part of link.split('-')) { const at = part.indexOf('_'), word = at < 0 ? part : part.slice(0, at), what = at < 0 ? '' : part.slice(at + 1); if (Object.hasOwn(PLACES, word) && (word === 'p') === (what !== '')) return [word, what] }
  return null
}

// ---------------------------------------------------------------- the ranks
const LIGHT = [null, [.55, .85, 1], [.5, 1, .65], [1, .62, 1], [1, .84, .3]]
export const rank = n => n > 0 && ranks[n - 1] ? ranks[n - 1][1] : ''
/** A name with its rank before it. */
export function named(name, status) { const b = el('b', '', name); if (rank(status)) b.prepend(el('i', `s-rank r${status}`, rank(status))); return b }
/** The light round whoever has a rank, and from the third on a crown of sparks over them. */
export function aura(stage, at, r, status, time) {
  const c = LIGHT[status]; if (!c) return
  stage.spark(...at, -(r * 1.5 + 1), ...c, .12 + status * .04 + .03 * sin(time * 2))
  const many = status < 3 ? status + 1 : 5, high = status < 3 ? 0 : r * .9 + .5
  for (let n = 0; n < many; n++) { const a = time * (status < 3 ? 1.1 : .7) + n * 6.283 / many, wide = status < 3 ? r + .6 : r * .55 + .3; stage.spark(at[0] + cos(a) * wide, at[1] + high + (status < 3 ? sin(a * 2) * r * .4 : 0), at[2] + sin(a) * wide, .16 + status * .03, ...c, .9) }
}

// ---------------------------------------------------------------- the sheets
const stars = hundredths => (hundredths / 100).toLocaleString('ru-RU', { maximumFractionDigits: 2 })
const plain = h => Math.max(0, h || 0)
async function ask(what, body = {}) { try { const r = await fetch(`api/${what}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ init: how.ask(), ...body }) }); return await r.json() } catch { return { error: 'Нет связи, попробуй ещё раз' } } }
async function learn() { const r = await ask('people'); if (r.error) { how.note(r.error); return false } told = r; if (r.me) hidden = !!r.me.hidden; purse(); return true }
function box(of, name) { const b = $('sheet'), shut = el('button', 's-shut', '×'); b.dataset.of = of; b.hidden = false; shut.setAttribute('aria-label', 'Закрыть'); shut.onclick = () => { b.hidden = true }; return [b, shut, el('h2', '', name)] }
const go = (words, then, kind = 's-main') => { const b = el('button', kind, words); b.onclick = then; return b }
const open = link => { const tg = how.tg; try { tg.openTelegramLink(link) } catch { window.open(link, '_blank', 'noopener') } }

/** Hands one's own link on to a friend. */
function call() { const me = told && told.me; if (me && me.share) open(me.share); else how.note('Ссылка ещё готовится, попробуй через минуту') }
function linkRow(me) {
  const row = el('div', 's-link'), copy = go('Копировать', async () => { try { await navigator.clipboard.writeText(me.link); how.note('Ссылка у тебя') } catch { how.note(me.link, 9) } }, '')
  row.append(el('span', '', me.link || 'Ссылка ещё готовится'), copy); return row
}
const RULE = shares => `С каждой оплаты тех, кого позвал ты, тебе ${shares[0]}%, кого позвали они, ${shares[1]}%, и ещё круг дальше ${shares[2]}%: навсегда.`

export async function sheet() {
  if (!able) return how.door()
  const [b, shut, head] = box('friends', 'Друзья'); b.replaceChildren(shut, head, el('p', 's-dim', 'Секунду…')); if (!await learn() || b.dataset.of !== 'friends') return
  const me = told.me; if (!me) return b.replaceChildren(shut, head, el('p', '', 'Сначала появись в воде.'))
  const row = (name, much) => { const r = el('div', 's-row'); r.append(el('span', '', name), el('b', '', much)); return r }
  const status = el('p'); status.append(rank(me.status) ? named('', me.status) : 'Звания пока нет', me.next ? ` · до «${me.next[0]}» ${me.next[1]}★` : '')
  const out = go('Вывести', async () => { out.disabled = true; const r = await ask('out'); how.note(r.error || `Заявка на ${r.stars}★ у админов`); sheet() }, 's-main s-free'); out.disabled = me.has < me.least * 100 || me.waiting > 0
  const asks = (told.asks || []).map(one => { const r = el('div', 's-ask'), end = paid => async () => { const said = await ask('settle', { id: one.id, paid }); if (said.error) how.note(said.error); sheet() }; r.append(el('b', '', `${one.name} · ${one.stars}★`), el('small', '', `id ${one.uid}`), go('Выплачено', end(true), ''), go('Отклонить', end(false), '')); return r })
  b.replaceChildren(shut, head, status, linkRow(me), go('Позвать', call), el('p', 's-dim', RULE(me.shares)),
    row('Позвал ты', me.invited[0]), row('Позвали они', me.invited[1]), row('Ещё круг дальше', me.invited[2]),
    row('Заработано', `${stars(me.earned)}★`), row('Потрачено', `${stars(me.spent)}★`), ...(me.out ? [row('Выведено', `${stars(me.out)}★`)] : []), row('Ждёт выплаты', `${stars(me.waiting)}★`), row('На счету', `${stars(plain(me.has))}★`),
    out, el('p', 's-dim', `Со счёта можно платить за любую силу. Вывести можно от ${me.least}★, выплачивают админы вручную.`), shows(), go('Зал меценатов', hall, 's-switch'), ...(asks.length ? [el('h2', '', 'Просят вывести'), ...asks] : []))
}

/** The most generous of the day and of all time. */
export async function hall() {
  const [b, shut, head] = box('hall', 'Зал меценатов'); b.replaceChildren(shut, head, el('p', 's-dim', 'Секунду…')); if (!await learn() || b.dataset.of !== 'hall') return
  const list = (name, all) => { const ol = el('ol', 's-top10'); ol.append(...all.map(p => { const li = el('li'); li.append(named(p.name, p.status), el('span', '', `${p.stars}★`)); return li })); return [el('h2', '', name), all.length ? ol : el('p', 's-dim', 'Пока никого. Место первого свободно.')] }
  const day = how.world() && how.world().day
  b.replaceChildren(shut, head, el('p', 's-dim', ranks.map(([from, name]) => `${name}: от ${from}★`).join(' · ')), ...list('Сегодня', told.hall.today), ...list('За всё время', told.hall.ever), ...(day ? [el('p', '', `Лучший за день: ${day[0]}, съедено ${day[1]}`)] : []), go('Друзья', sheet, 's-switch'))
}

/** After a payment that was carried out: the thanks, the rank, and the link that brings something back. */
export async function thanks(name) {
  const was = told && told.me ? told.me.status : 0; if (!await learn() || !told.me) return
  const me = told.me, [b, shut, head] = box('thanks', 'Спасибо!'), status = el('p', 's-big'); if (rank(me.status)) status.append(named('', me.status))
  b.replaceChildren(shut, head, status, el('p', '', me.hidden ? `${name}: сделано. Ты сейчас «Аноним», имя никто не видит.` : `${name}: сделано, и это видят все. ${me.status > was ? 'Звание у тебя новое!' : ''}`), el('p', 's-dim', RULE(me.shares)), linkRow(me), go('Позвать друга', call), shows())
  how.sound('birth')
}

/** The switch: shown by name, or not at all. */
function shows() {
  const b = el('button', 's-switch s-shows'), say = () => { b.textContent = hidden ? 'Показывать меня: нет, я Аноним' : 'Показывать меня: да'; b.setAttribute('aria-pressed', !hidden) }; say()
  b.onclick = async () => { b.disabled = true; const r = await ask('hide', { on: !hidden }); b.disabled = false; if (r.error) return how.note(r.error); hidden = r.hidden; document.querySelectorAll('.s-shows').forEach(one => one.dispatchEvent(new Event('turned'))) }
  b.addEventListener('turned', say); return b
}

// ---------------------------------------------------------------- under the button that pays
let from = null, card = null
/** What the hand shows now: it may be paid for out of the balance when there is enough. */
export function shown(it) { card = it; purse() }
function purse() { if (!from) return; const has = plain(told && told.me && told.me.has); from.hidden = !card || has < card.stars * 100; if (card) from.textContent = `Со счёта · ${card.stars}★ из ${stars(has)}★` }

export function begin(all) {
  how = all; ({ ranks = [], hidden = false, admin = false, able = false } = all)
  if (!from && able) { from = go('', () => how.buy('balance'), 's-switch'); from.hidden = true; const row = el('div', 's-purse'); row.append(from, shows()); $('tray').append(row) }
  if (able) learn()
}
/** The buttons one's own line has here: the free meal, one's friends and the hall. */
export function doors(me) {
  const left = me ? me.meal : 1, row = el('div', 's-does'), one = (name, words, then, off) => { const b = el('button', 's-act'); b.append(el('b', '', name), el('small', '', words)); b.disabled = !!off; b.onclick = then; return b }
  row.append(one('Покормить', left > 0 ? `через ${left >= 3600 ? `${floor(left / 3600)} ч ` : ''}${floor(left % 3600 / 60) + 1} мин` : 'обед ждёт, даром', () => how.say({ feed: 1 }), !me || left > 0), one('Друзья', 'доля с их оплат', sheet), one('Зал', 'кто щедрее всех', hall)); return row
}
