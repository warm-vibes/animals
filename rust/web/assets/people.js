// Those who watch: the ranks their stars give, one's friends and what they bring, the hall of the most generous, the
// thanks after a payment, the free meal, and the switch by which one is seen or not. All names come from the server as
// they may be shown, and go on the page as text, never as markup.
import { $, el, on, toast } from './core.js'
import { iconOf } from './pixel.js'
import { openSheet } from './sheet.js'
import { needTelegram, post, real, tg } from './tg.js'

let told = null, hidden = false, open = ''
const sum = h => (h / 100).toLocaleString('ru-RU', { maximumFractionDigits: 2 })
const rank = n => n > 0 && told && told.ranks[n - 1] ? told.ranks[n - 1][1] : ''
const button = (words, then, kind = 'b3 jd wide') => { const b = el('button', kind); b.append(el('b', '', words)); b.onclick = then; return b }
const row = (name, much) => { const r = el('div', 'sum'); r.append(el('span', '', name), el('b', '', String(much))); return r }
const RULE = shares => `С каждой оплаты тех, кого позвал ты, тебе ${shares[0]}%, кого позвали они, ${shares[1]}%, и ещё круг дальше ${shares[2]}%: навсегда.`
async function learn() { const r = await post('people', {}); if (r.error) { toast(r.error); return false } told = r; if (r.me) hidden = !!r.me.hidden; purse(); return true }
export function named(name, status) { const b = el('b', '', name); if (rank(status)) b.prepend(el('i', `rank r${status}`, rank(status))); return b }

function call() { const me = told && told.me; if (!me || !me.share) return toast('Ссылка ещё готовится, попробуй через минуту'); try { real.openTelegramLink(me.share) } catch (_) { window.open(me.share, '_blank', 'noopener') } }
function linkRow(me) { const r = el('div', 'invite'); r.append(el('span', '', me.link || 'Ссылка ещё готовится'), button('Копировать', async () => { try { await navigator.clipboard.writeText(me.link); toast('Ссылка у тебя') } catch (_) { toast(me.link) } }, 'b3')); return r }
/** The switch: shown by name, or not at all. */
function shows() {
  const b = button('', async () => { b.disabled = true; const r = await post('hide', { on: !hidden }); b.disabled = false; if (r.error) return toast(r.error); hidden = r.hidden; document.querySelectorAll('.shows').forEach(one => one.dispatchEvent(new Event('turned'))) }, 'b3 shows'), say = () => { b.firstChild.textContent = hidden ? 'Показывать меня: нет, я Аноним' : 'Показывать меня: да'; b.setAttribute('aria-pressed', !hidden) }
  b.addEventListener('turned', say); say(); return b
}

export async function friends() {
  if (needTelegram('friends')) return
  open = 'friends'; if (!await learn() || open !== 'friends') return
  const me = told.me, box = el('div', 'story people'); if (!me || !me.shares) return toast('Открой остров в Telegram')
  const status = el('p'); status.append(me.status ? named('', me.status) : 'Звания пока нет', me.next ? ` · до «${me.next[0]}» ${me.next[1]}★` : '')
  const meal = button(me.meal > 0 ? `Кормёжка через ${Math.floor(me.meal / 3600)} ч ${Math.ceil(me.meal % 3600 / 60)} мин` : 'Покормить своего зверя даром', async () => { meal.disabled = true; const r = await post('feed', {}); toast(r.error || `${r.name}: сыт и доволен!`); friends() }); meal.disabled = me.meal > 0
  const out = button('Вывести', async () => { out.disabled = true; const r = await post('out', {}); toast(r.error || `Заявка на ${r.stars}★ у админов`); friends() }, 'b3 gd wide'); out.disabled = me.has < me.least * 100 || me.waiting > 0
  const asks = (told.asks || []).map(one => { const r = el('div', 'askout'), end = paid => async () => { const said = await post('settle', { id: one.id, paid }); if (said.error) toast(said.error); friends() }; r.append(el('b', '', `${one.name} · ${one.stars}★`), el('small', '', `id ${one.uid}`), button('Выплачено', end(true), 'b3 jd'), button('Отклонить', end(false), 'b3')); return r })
  box.append(status, meal, linkRow(me), button('Позвать', call), el('small', 'fine', RULE(me.shares)),
    row('Позвал ты', me.invited[0]), row('Позвали они', me.invited[1]), row('Ещё круг дальше', me.invited[2]),
    row('Заработано', `${sum(me.earned)}★`), row('Потрачено', `${sum(me.spent)}★`), ...(me.out ? [row('Выведено', `${sum(me.out)}★`)] : []), row('Ждёт выплаты', `${sum(me.waiting)}★`), row('На счету', `${sum(Math.max(0, me.has))}★`),
    out, el('small', 'fine', `Со счёта можно платить за любую силу. Вывести можно от ${me.least}★, выплачивают админы вручную.`), shows(), button('Зал меценатов', hall, 'b3 wide'), ...asks)
  openSheet(box, 'Друзья', 'good')
}

/** The most generous of the day and of all time. */
export async function hall() {
  if (needTelegram('hall')) return
  open = 'hall'; if (!await learn() || open !== 'hall') return
  const box = el('div', 'story people'), list = (name, all) => { const ol = el('ol', 'patrons'); ol.append(...all.map((p, n) => { const li = el('li'), who = el('span', 'who'); who.append(named(p.name, p.status), el('small', '', `${p.stars}★`)); li.append(el('i', `place p${n + 1}`, n + 1), who); return li })); return [el('b', '', name), all.length ? ol : el('p', '', 'Пока никого. Место первого свободно.')] }
  box.append(el('small', 'fine', told.ranks.map(([from, name]) => `${name}: от ${from}★`).join(' · ')), ...list('Сегодня', told.hall.today), ...list('За всё время', told.hall.ever), button('Друзья', friends, 'b3 wide'))
  openSheet(box, 'Зал меценатов', 'good')
}

/** After a payment: the thanks, the rank, and the link that brings something back. */
async function thanks(name) {
  open = 'thanks'
  // The island takes a few seconds to carry it out, and the camera is on it meanwhile.
  await new Promise(then => setTimeout(then, 6000)); if (!await learn() || open !== 'thanks' || !told.me) return
  const me = told.me, box = el('div', 'story people'), status = el('p', 'title'); if (me.status) status.append(named('', me.status))
  box.append(status, el('p', '', me.hidden ? `${name}. Ты сейчас «Аноним», имя никто не видит.` : `${name}. Твоё имя видят все, и в эфире тоже.`), el('small', 'fine', RULE(me.shares)), linkRow(me), button('Позвать друга', call), shows())
  openSheet(box, 'Спасибо!', 'good')
}
on('paid', thanks)

// ---------------------------------------------------------------- under the button that pays
let from = null, card = null
function purse() { if (!from) return; const has = Math.max(0, told && told.me && told.me.has || 0); from.hidden = !card || has < card.stars * 100; if (card) from.firstChild.textContent = `Со счёта · ${card.stars}★ из ${sum(has)}★` }
on('card', it => { card = it; purse() })
/** Puts the switch and the balance under the hand; `buy` pays for the chosen card out of the balance. */
export function underHand(buy) { if (!tg) return; from = button('', buy, 'b3 gd'); from.hidden = true; const line = el('div', 'purse'); line.append(from, shows()); $('tray').append(line); learn() }

const door = el('button', 'b3 tool'); door.setAttribute('aria-label', 'Друзья и меценаты'); door.append(iconOf('crown'), el('small', '', 'Друзья')); door.onclick = friends; $('annals').before(door)
