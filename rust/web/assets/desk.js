// The admins' desk under the «Эфир» sheet: what each power costs, the Twitch channel whose chat votes, the
// Telegram channel the island posts to, the evening letters, the rate of TON, and how far the week's newcomers have come. `post` asks the server, `toast` says a line to the admin.

import { tonDesk } from './ton.js'

const make = (tag, text = '', name = '') => { const e = document.createElement(tag); e.textContent = text; e.className = name; return e }
const PLACES = { ch_pin: 'Закреп', '': 'Сами', tv: 'Видео', web: 'Сайт', r: 'Друзья' }
const place = src => PLACES[src] || (src.startsWith('ch_') ? `Пост ${src.slice(3)}` : src)

export async function openDesk(box, post, toast) {
  const now = await post('desk', {})
  if (now.error) return toast(now.error)

  // Prices. Only those the admin changed are sent; a field left empty gives the game's own price back.
  const list = make('div', '', 'prices'), fields = new Map()
  for (const p of now.prices) {
    const line = make('label', p.label), field = make('input')
    field.type = 'number'; field.inputMode = 'numeric'; field.min = 5; field.max = 10000; field.placeholder = p.own; field.value = p.stars
    line.append(field); list.append(line); fields.set(p.id, field)
  }
  let known = now.prices
  const more = make('button', '+20%', 'go'), save = make('button', 'Сохранить', 'go')
  more.onclick = () => { for (const p of known) { const field = fields.get(p.id); field.value = Math.min(10000, Math.max(5, Math.round((+field.value || p.own) * 1.2 / 5) * 5)) } }
  save.onclick = async () => {
    const prices = {}
    for (const p of known) { const text = fields.get(p.id).value.trim(), stars = text === '' ? null : +text; if (stars !== p.stars) prices[p.id] = stars }
    if (!Object.keys(prices).length) return toast('Цены те же')
    save.disabled = true; const r = await post('desk', { prices }); save.disabled = false
    if (r.error) return toast(r.error)
    known = r.prices; for (const p of known) fields.get(p.id).value = p.stars
    toast('Новые цены уже на кнопках. Выставленные счета остались по старой цене')
  }

  // The chat.
  const how = r => r.chat ? `Чат twitch.tv/${r.chat} ${r.chat_on ? 'читается: зрители голосуют словами !дождь, !трава, !1, !2, !3 и болеют словами !олени, !волки' : 'подключается, это до минуты'}` : 'Назови канал, и его зрители смогут голосовать прямо из чата'
  const told = make('p', how(now)), channel = make('input'), join = make('button', 'Сохранить', 'go')
  channel.placeholder = 'имя канала'; channel.value = now.chat; channel.autocapitalize = 'none'; channel.autocomplete = 'off'
  join.onclick = async () => { const r = await post('desk', { chat: channel.value }); if (r.error) return toast(r.error); channel.value = r.chat; told.textContent = how(r); toast(r.chat ? 'Канал записан' : 'Чат выключен') }

  // The channel and the evening letters. Each switch acts at once and by itself.
  const tick = (what, text, sent) => {
    const line = make('label', '', 'check'), box = make('input'); box.type = 'checkbox'; box.checked = now[what].on; line.append(box, make('span', text))
    box.onchange = async () => { const r = await post('desk', { [what]: box.checked }); if (r.error) { box.checked = !box.checked; return toast(r.error) } box.checked = r[what].on; sent(r); toast(r[what].on ? 'Включено' : 'Выключено') }
    return line
  }
  const where = r => r.herald.trouble ? `Канал не принимает посты: ${r.herald.trouble}. Дай боту право публиковать и закреплять, потом включи посты снова`
    : r.herald.channel ? `Канал «${r.herald.channel}». Постов за неделю: ${r.herald.posts}${r.herald.loose ? `. Закреп вышел, но не закреплён: ${r.herald.loose}. Дай боту право закреплять сообщения, и он закрепит его сам` : ''}` : 'Сделай бота админом канала, и он появится здесь сам. Или впиши его имя'
  const reach = r => `Можно написать: ${r.push.may}. Отправлено за сутки: ${r.push.sent}`
  const paper = make('p', where(now)), name = make('input'), tie = make('button', 'Сохранить', 'go'), letters = make('p', reach(now))
  name.placeholder = '@канал'; name.autocapitalize = 'none'; name.autocomplete = 'off'
  tie.onclick = async () => { if (!name.value.trim()) return toast('Впиши имя канала'); const r = await post('desk', { channel: name.value }); if (r.error) return toast(r.error); name.value = ''; paper.textContent = where(r); toast('Канал записан') }
  const posts = tick('herald', 'Посты в канал: до пяти событий острова в день и закреп', r => { paper.textContent = where(r) })
  const evenings = tick('push', 'Вечернее письмо зрителю о его звере, не чаще раза в день', r => { letters.textContent = reach(r) })

  // The people.
  const table = make('table', '', 'people'), row = (cells, tag) => { const tr = make('tr'); tr.append(...cells.map(c => make(tag, c))); table.append(tr) }
  const steps = f => [f.opened, f.acted, f.billed, f.paid, f.stars]
  row(['Откуда', 'открыли', 'сделали', 'счёт', 'купили', '⭐'], 'th')
  for (const f of now.places) row([place(f.src), ...steps(f)], 'td')
  row(['Все', ...steps(now.all)], 'th')

  box.append(make('h2', 'Цены'), list, more, save, make('h2', 'Чат Twitch'), told, channel, join, make('h2', 'Канал'), paper, posts, name, tie, make('h2', 'Письма'), letters, evenings)
  tonDesk(box, now.ton, post, toast)
  box.append(make('h2', 'Новые за неделю'), table)
}
