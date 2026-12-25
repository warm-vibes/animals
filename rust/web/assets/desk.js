// The admins' desk under the «Эфир» sheet: what each power costs, the Twitch channel whose chat votes, and how far
// the week's newcomers have come. `post` asks the server, `toast` says a line to the admin.

const make = (tag, text = '', name = '') => { const e = document.createElement(tag); e.textContent = text; e.className = name; return e }
const PLACES = { '': 'Сами', tv: 'Видео', web: 'Сайт', r: 'Друзья' }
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

  // The people.
  const table = make('table', '', 'people'), row = (cells, tag) => { const tr = make('tr'); tr.append(...cells.map(c => make(tag, c))); table.append(tr) }
  const steps = f => [f.opened, f.acted, f.billed, f.paid, f.stars]
  row(['Откуда', 'открыли', 'сделали', 'счёт', 'купили', '⭐'], 'th')
  for (const f of now.places) row([place(f.src), ...steps(f)], 'td')
  row(['Все', ...steps(now.all)], 'th')

  box.append(make('h2', 'Цены'), list, more, save, make('h2', 'Чат Twitch'), told, channel, join, make('h2', 'Новые за неделю'), table)
}
