// A power paid for in TON, on the plain page only: within Telegram digital things are sold for Stars, and nothing
// here is shown there. The donor has no account: this browser keeps their key, and the key holds what they sent
// and have not spent. The server names an order's code, the wallet sends it as the transfer's comment.

const kept = { get(k) { try { return localStorage.getItem(k) || '' } catch (_) { return '' } }, set(k, v) { try { localStorage.setItem(k, v) } catch (_) {} } }
let key = kept.get('purse'), watched = 0
const make = (tag, text = '', name = '') => { const e = document.createElement(tag); e.textContent = text; e.className = name; return e }

// Whether this page is open within Telegram in any way: as its Mini App, also one that was told nothing of its
// viewer, or in its browser; or within another page, which is how Telegram on the web shows it.
const told = /tgWebApp/.test(location.hash + location.search)
function inTelegram() {
  const app = window.Telegram && window.Telegram.WebApp
  return told || window.parent !== window || !!window.TelegramWebviewProxy || !!window.TelegramWebview || !!(app && (app.initData || (app.platform && app.platform !== 'unknown')))
}
export const takesTon = state => !!(state && state.ton) && !inTelegram()

async function post(what, body) {
  try { return await (await fetch(`/api/${what}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(key ? { key, ...body } : body) })).json() } catch (_) { return { error: 'Нет связи, попробуй ещё раз' } }
}

function open(sheet, box) { sheet.replaceChildren(box); sheet.hidden = false; sheet.onclick = e => { if (e.target === sheet) sheet.hidden = true } }
async function copy(text, toast) {
  try { await navigator.clipboard.writeText(text); toast('Скопировано') } catch (_) { toast('Не скопировалось. Выдели и скопируй сам') }
}

const RULE = 'Крипту не возвращаем: недоплата станет запасом на следующий раз. Запас помнит только этот браузер.'

// The first sheet: the price, what is in credit, and the name the island will say. `item` is one of the menu's,
// `kind` a kind's number or -1.
export async function openTon(sheet, state, item, kind, toast) {
  const price = state.ton[item.id], box = make('div'), has = make('p'), name = make('input'), go = make('button', 'Дальше', 'go')
  name.placeholder = 'Твоё имя'; name.maxLength = 32; name.value = kept.get('nick'); name.autocomplete = 'nickname'
  box.append(make('h2', `${item.label}: ${price} TON`), has, name, make('p', RULE, 'rule'), go)
  has.textContent = 'Имя увидят все, кто смотрит остров.'
  go.onclick = async () => {
    go.disabled = true
    kept.set('nick', name.value.trim())
    const r = await post('ton', { power: item.id, ...(kind >= 0 ? { kind } : {}), name: name.value })
    go.disabled = false
    if (r.error || !(r.paid || r.code)) return toast(r.error || 'Сейчас крипту не принимаем')
    if (r.key) { key = r.key; kept.set('purse', key) }
    if (r.paid) { sheet.hidden = true; return toast('Принято. Смотри на остров') }
    transfer(sheet, item, r, toast)
  }
  open(sheet, box)
  if (!key) return
  const purse = await post('purse', {})
  if (!+purse.credit) return
  has.textContent = `В запасе ${purse.credit} TON. ${has.textContent}`
  if (+purse.credit >= +price) go.textContent = 'Из запаса'
}

// The second: whom to send to, how much, and the comment, with the state of the transfer below.
function transfer(sheet, item, bill, toast) {
  const box = make('div'), title = make('h2'), note = make('p'), figure = make('figure', '', 'qr'), code = make('img'), wallet = make('a', 'Открыть кошелёк', 'go'), rows = make('div', '', 'copies'), how = make('p', '', 'how')
  code.alt = 'QR-код перевода'; figure.append(code, make('figcaption', 'Наведи камеру кошелька'))
  let shows = ''
  const show = bill => {
    if (shows === bill.ton) return
    shows = bill.ton
    title.textContent = `Переведи ${bill.ton} TON`
    note.textContent = (+bill.ton < +bill.price ? `«${item.label}» стоит ${bill.price} TON, остальное есть в запасе. ` : '') + 'Комментарий обязателен: по нему остров узнает твой перевод.'
    code.src = `/ton/${bill.code}.png?${bill.ton}`; wallet.href = bill.link
    rows.replaceChildren(...[['Комментарий', bill.code], ['Сумма', bill.ton], ['Адрес', bill.address]].map(([what, text]) => { const b = make('button'); b.append(make('small', what), make('span', text)); b.onclick = () => copy(text, toast); return b }))
  }
  how.setAttribute('role', 'status'); how.textContent = 'Ждём перевод. Счёт живёт полчаса.'
  box.append(title, note, figure, wallet, rows, how, make('p', RULE, 'rule'))
  show(bill); open(sheet, box)
  follow(bill.code, item, r => {
    if (r.order === 'wait') {
      if (+r.got) show(r.bill)
      how.textContent = !r.fresh ? 'Ждём сеть. Перевод не потеряется.' : +r.got ? `Пришло ${r.got} TON, это уже в запасе. Осталось ${r.bill.ton} TON с тем же комментарием.` : 'Ждём перевод. Счёт живёт полчаса.'
    } else if (r.order === 'paid') how.textContent = 'Перевод пришёл. Остров отвечает…'
    else if (r.order === 'late') how.textContent = 'Счёт устарел. Перевод, который ещё в пути, станет запасом.'
    else {
      if (box.isConnected) sheet.hidden = true
      toast(r.order === 'done' ? 'Принято. Смотри на остров' : `Сила не сработала: ${r.why}. ${r.bill.price} TON снова в запасе`)
    }
  })
}

// Asks after an order until it is settled, also with its sheet closed: a wallet takes the donor away from the page.
async function follow(code, item, tell) {
  const mine = ++watched
  while (mine === watched) {
    await new Promise(r => setTimeout(r, 5000))
    if (document.hidden || mine !== watched) continue
    const r = await post('purse', { code })
    if (r.error || !r.order || mine !== watched) continue
    tell(r)
    if (!['wait', 'paid'].includes(r.order)) return
  }
}

// The admins' part of the «Эфир» sheet: the rate, what has come, and transfers that named no code. `ask` asks the
// server as an admin; `now` is what it told of the rail.
export function tonDesk(box, now, ask, toast) {
  if (!now) return
  const told = make('p'), rate = make('input'), save = make('button', 'Сохранить', 'go'), lost = make('div')
  rate.type = 'number'; rate.inputMode = 'numeric'; rate.min = 0; rate.max = 100000; rate.placeholder = 'звёзд за 1 TON'
  const show = now => {
    rate.value = now.rate || ''
    told.textContent = `${now.rate ? `1 TON = ${now.rate} ⭐, цены в TON считаются по этому курсу` : 'Выключено: впиши, сколько звёзд стоит 1 TON'}. Пришло ${now.got} TON, из них в запасах зрителей ${now.credit}. Кошелёк ${now.address}${now.fresh ? '' : '. Сеть сейчас не читается, пробую сам'}`
    lost.replaceChildren(...now.lost.map(t => {
      const line = make('div', '', 'lost'), code = make('input'), give = make('button', 'Зачесть')
      code.placeholder = 'ISL-…'; code.autocapitalize = 'characters'; code.autocomplete = 'off'
      give.onclick = async () => { const r = await ask('desk', { ton_give: { hash: t.hash, code: code.value.trim().toUpperCase() } }); if (r.error) return toast(r.error); show(r.ton); toast('Зачтено в запас зрителя') }
      line.append(make('span', `${new Date(t.at * 1000).toLocaleString('ru')}: ${t.ton} TON, комментарий «${t.comment}»`), code, give); return line
    }))
    if (now.lost.length) lost.prepend(make('p', 'Переводы без нашего кода. Зритель назовёт свой код, и перевод станет его запасом:'))
  }
  save.onclick = async () => { const r = await ask('desk', { ton: +rate.value || 0 }); if (r.error) return toast(r.error); show(r.ton); toast(r.ton.rate ? 'Курс записан, «Криптой» есть на сайте вне Telegram' : 'Крипта выключена') }
  show(now); box.append(make('h2', 'Крипта'), told, rate, save, lost)
}
