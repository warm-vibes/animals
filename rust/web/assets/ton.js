// A power paid for in TON, on the plain page only: within Telegram digital things are sold for Stars, and nothing
// here is shown there. The donor has no account: this browser keeps their key (the server's cookie keeps it too, for
// browsers that forget what a script wrote), and the key opens what they sent and have not spent. The server names an
// order's code, the wallet sends it as the transfer's comment.

const kept = { get(k) { try { return localStorage.getItem(k) || '' } catch (_) { return '' } }, set(k, v) { try { localStorage.setItem(k, v) } catch (_) {} } }
let key = kept.get('purse'), watched = 0
const number = () => [...crypto.getRandomValues(new Uint8Array(16))].map(byte => byte.toString(16).padStart(2, '0')).join('')
const make = (tag, text = '', name = '') => { const e = document.createElement(tag); e.textContent = text; e.className = name; return e }

// Whether this page is open within Telegram in any way: as its Mini App, also one that was told nothing of its
// viewer, or in its browser; or within another page, which is how Telegram on the web shows it.
const told = /tgWebApp/.test(location.hash + location.search)
function inTelegram() {
  const app = window.Telegram && window.Telegram.WebApp
  return told || window.parent !== window || !!window.TelegramWebviewProxy || !!window.TelegramWebview || !!(app && (app.initData || (app.platform && app.platform !== 'unknown')))
}
export const takesTon = state => !!(state && state.ton) && !inTelegram()

// `lost`: no answer came, so what was asked for may have been done all the same.
async function post(what, body) {
  try {
    const r = await (await fetch(`/api/${what}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(key ? { key, ...body } : body) })).json()
    if (r.key) { key = r.key; kept.set('purse', key) }
    return r
  } catch (_) { return { error: 'Нет связи, попробуй ещё раз', lost: true } }
}

function open(sheet, box) { sheet.replaceChildren(box); sheet.hidden = false; sheet.onclick = e => { if (e.target === sheet) sheet.hidden = true } }
async function copy(text, toast) {
  try { await navigator.clipboard.writeText(text); toast('Скопировано') } catch (_) { toast('Не скопировалось. Выдели и скопируй сам') }
}
const line = (what, text, toast) => { const b = make('button'); b.append(make('small', what), make('span', text)); b.onclick = () => copy(text, toast); return b }

const RULE = 'Придёт больше или меньше цены, ничего не пропадёт: это твой запас на следующую силу. Обратно на кошелёк остров перевести не может. Запас помнит этот браузер, а по коду запаса он откроется в любом.'
const own = toast => line('Код запаса. Сохрани его и никому не показывай', key, toast)

// The donor's purse: its code to keep, and the way back to a purse whose code was kept. `changed` is told what is
// in the purse once it is another.
function purseBox(toast, changed) {
  const box = make('div', '', 'copies'), have = make('button', 'Есть код'), field = make('input'), join = make('button', 'Вернуть')
  field.placeholder = 'Код запаса'; field.autocapitalize = 'none'; field.autocomplete = 'off'
  const show = () => box.replaceChildren(...(key ? [own(toast)] : []), have)
  have.onclick = () => { box.replaceChildren(...(key ? [own(toast)] : []), field, join); field.focus() }
  join.onclick = async () => {
    join.disabled = true; const r = await post('purse', { join: field.value }); join.disabled = false
    if (r.error) return toast(r.error)
    show(); changed(r); toast(`Запас снова с тобой: ${r.credit} TON`)
  }
  show()
  return { box, show }
}

// Wishes whose answer was lost on its way: asked for again by the same number, a wish is not bought twice.
const wishes = new Map()

// The first sheet: the price, what is in credit, and the name the island will say. `item` is one of the menu's,
// `kind` a kind's number or -1.
export async function openTon(sheet, state, item, kind, toast) {
  const price = state.ton[item.id], box = make('div'), has = make('p'), name = make('input'), go = make('button', 'Дальше', 'go'), wish = `${item.id}:${kind}`
  const holds = purse => {
    const some = +purse.credit > 0
    has.textContent = `${some ? `В запасе ${purse.credit} TON. ` : ''}Имя увидят все, кто смотрит остров.`
    go.textContent = some && +purse.credit >= +price ? 'Из запаса' : 'Дальше'
  }
  const mine = purseBox(toast, holds)
  name.placeholder = 'Твоё имя'; name.maxLength = 32; name.value = kept.get('nick'); name.autocomplete = 'nickname'
  box.append(make('h2', `${item.label}: ${price} TON`), has, name, go, make('p', RULE, 'rule'), mine.box)
  holds({ credit: 0 })
  go.onclick = async () => {
    go.disabled = true
    kept.set('nick', name.value.trim())
    if (!wishes.has(wish)) wishes.set(wish, number())
    const r = await post('ton', { power: item.id, ...(kind >= 0 ? { kind } : {}), name: name.value, once: wishes.get(wish) })
    go.disabled = false
    if (!r.lost) wishes.delete(wish)
    if (r.error || !(r.paid || r.code)) return toast(r.error || 'Сейчас крипту не принимаем')
    if (r.paid) { sheet.hidden = true; return toast('Принято. Смотри на остров') }
    transfer(sheet, item.label, r, toast)
  }
  open(sheet, box)
  // Asked also with no key here: the cookie may have it still.
  const had = key, purse = await post('purse', {})
  if (key !== had) mine.show()
  if (!purse.error) holds(purse)
}

// The second: whom to send to, how much, and the comment, with the state of the transfer below. `now` is how the
// order stands, when that is known already.
function transfer(sheet, label, bill, toast, now) {
  const box = make('div'), title = make('h2'), note = make('p'), figure = make('figure', '', 'qr'), code = make('img'), wallet = make('a', 'Открыть кошелёк', 'go'), rows = make('div', '', 'copies'), how = make('p', '', 'how'), safe = make('div', '', 'copies')
  code.alt = 'QR-код перевода'; figure.append(code, make('figcaption', 'Наведи камеру кошелька'))
  let shows = ''
  const show = bill => {
    if (shows === bill.ton) return
    shows = bill.ton
    title.textContent = `Переведи ${bill.ton} TON`
    note.textContent = (+bill.ton < +bill.price ? `«${label}» стоит ${bill.price} TON, остальное есть в запасе. ` : '') + 'Комментарий обязателен: по нему остров узнает твой перевод.'
    code.src = `/ton/${bill.code}.png?${bill.ton}`; wallet.href = bill.link
    rows.replaceChildren(...[['Комментарий', bill.code], ['Сумма', bill.ton], ['Адрес', bill.address]].map(([what, text]) => line(what, text, toast)))
  }
  how.setAttribute('role', 'status'); how.textContent = 'Ждём перевод. Счёт живёт полчаса.'
  if (key) safe.append(own(toast))
  box.append(title, note, figure, wallet, rows, how, make('p', RULE, 'rule'), safe)
  // A wallet takes the donor away, and the phone may close the page behind it: opened again, it goes on from here.
  kept.set('bill', JSON.stringify({ code: bill.code, label }))
  show(bill); open(sheet, box)
  const tell = r => {
    if (r.order === 'wait') {
      if (+r.got) show(r.bill)
      how.textContent = !r.fresh ? 'Ждём сеть. Перевод не потеряется.' : +r.got ? `Пришло ${r.got} TON, это уже в запасе. Осталось ${r.bill.ton} TON с тем же комментарием.` : 'Ждём перевод. Счёт живёт полчаса.'
    } else if (r.order === 'look') how.textContent = 'Полчаса прошло. Если перевод уже отправлен, подожди: проверяю сеть. Новый по этому счёту не отправляй.'
    else if (r.order === 'paid') how.textContent = 'Перевод пришёл. Остров отвечает…'
    else if (r.order === 'late') how.textContent = +r.got ? 'Счёт закрыт. Всё, что пришло, ждёт тебя в запасе.' : 'Счёт закрыт. Открой силу ещё раз, и будет новый.'
    else {
      if (box.isConnected) sheet.hidden = true
      settled(r, toast)
    }
  }
  if (now) tell(now)
  follow(bill.code, tell)
}

const settled = (r, toast) => toast(r.order === 'done' ? 'Принято. Смотри на остров' : `Сила не сработала: ${r.why}. ${r.bill.price} TON снова в запасе`)
const going = r => ['wait', 'look', 'paid'].includes(r.order)

// Asks after an order until it is settled, also with its sheet closed: a wallet takes the donor away from the page.
async function follow(code, tell) {
  const mine = ++watched
  while (mine === watched) {
    await new Promise(r => setTimeout(r, 5000))
    if (document.hidden || mine !== watched) continue
    const r = await post('purse', { code })
    if (r.error || !r.order || mine !== watched) continue
    if (!going(r)) kept.set('bill', '')
    tell(r)
    if (!going(r)) return
  }
}

// The page opens anew with a transfer under way: its sheet is there again, and what came of it is told.
export async function resumeTon(sheet, toast) {
  let bill = null
  try { bill = JSON.parse(kept.get('bill') || 'null') } catch (_) { /* not ours */ }
  if (!bill || !bill.code || inTelegram()) return
  const r = await post('purse', { code: bill.code })
  if (r.error) return
  if (!going(r)) { kept.set('bill', ''); if (r.order && r.order !== 'late') settled(r, toast); return }
  if (r.order !== 'paid') return transfer(sheet, bill.label, r.bill, toast, r)
  toast('Перевод пришёл. Остров отвечает…')
  follow(bill.code, r => { if (!going(r)) settled(r, toast) })
}

// The admins' part of the «Эфир» sheet: the rate, what has come, and transfers that named no code. `ask` asks the
// server as an admin; `now` is what it told of the rail.
export function tonDesk(box, now, ask, toast) {
  if (!now) return
  const told = make('p'), rate = make('input'), save = make('button', 'Сохранить', 'go'), lost = make('div')
  rate.type = 'number'; rate.inputMode = 'numeric'; rate.min = 0; rate.max = 100000; rate.placeholder = 'звёзд за 1 TON'
  const codeField = hint => { const field = make('input'); field.placeholder = hint; field.autocapitalize = 'characters'; field.autocomplete = 'off'; return field }
  const show = now => {
    rate.value = now.rate || ''
    told.textContent = `${now.rate ? `1 TON = ${now.rate} ⭐, цены в TON считаются по этому курсу` : 'Выключено: впиши, сколько звёзд стоит 1 TON'}. Пришло ${now.got} TON, из них в запасах зрителей ${now.credit}. Кошелёк ${now.address}${now.fresh ? '' : '. Сеть сейчас не читается, пробую сам'}`
    lost.replaceChildren(...now.lost.map(t => {
      const line = make('div', '', 'lost'), code = codeField('ISL-…'), give = make('button', 'Зачесть'), pass = make('button', 'Не наш')
      give.onclick = () => credit(t.hash, code)
      pass.onclick = async () => { const r = await ask('desk', { ton_pass: t.hash }); if (r.error) return toast(r.error); show(r.ton); toast('Убрано из списка') }
      line.append(make('span', `${new Date(t.at * 1000).toLocaleString('ru')}: ${t.ton} TON, комментарий «${t.comment}»`), code, give, pass); return line
    }))
    if (now.lost.length) lost.prepend(make('p', `Переводы без нашего кода${now.lost_all > now.lost.length ? `, самые крупные из ${now.lost_all}` : ''}. Зритель назовёт свой код, и перевод станет его запасом:`))
  }
  const credit = async (hash, code) => { const r = await ask('desk', { ton_give: { hash, code: code.value } }); if (r.error) return toast(r.error); show(r.ton); code.value = ''; toast('Зачтено в запас зрителя') }

  // A transfer by its hash, for one the list does not show.
  const byHash = make('div', '', 'lost'), hash = make('input'), whose = codeField('ISL-…'), give = make('button', 'Зачесть')
  hash.placeholder = 'Хэш перевода'; hash.autocapitalize = 'none'; hash.autocomplete = 'off'; hash.className = 'wide'
  give.onclick = async () => { await credit(hash.value, whose) }
  byHash.append(make('span', 'Перевода нет в списке? Зачти его по хэшу:'), hash, whose, give)

  // A viewer who lost the key of their purse. Codes are there for all to read on the chain, so the first tap shows
  // what speaks for them, and the second moves the money.
  const moving = make('div', '', 'lost'), from = codeField('Старый ISL-…'), to = codeField('Новый ISL-…'), move = make('button', 'Проверить'), says = make('span')
  const anew = () => { move.textContent = 'Проверить'; says.textContent = 'Зритель потерял код запаса? Пусть откроет новый счёт и пришлёт по нему 0.01 TON с того же кошелька:' }
  from.oninput = to.oninput = anew; anew()
  move.onclick = async () => {
    const sure = move.textContent === 'Перенести', r = await ask('desk', { ton_move: { from: from.value, to: to.value, sure } })
    if (r.error) return toast(r.error)
    show(r.ton)
    const pair = r.ton.pair
    if (sure) { from.value = to.value = ''; anew(); return toast(`Перенесено ${pair.moved} TON`) }
    if (!+pair.credit) return toast('По старому коду запас пуст')
    says.textContent = `По старому коду в запасе ${pair.credit} TON. ${pair.same ? 'Оба кода оплачены с одного кошелька. Если это кошелёк биржи, он у многих общий: спроси ещё время и сумму старого перевода.' : 'Перевода с того же кошелька по новому коду нет: коды видны в сети всем, и чужой запас может попросить кто угодно.'}`
    move.textContent = 'Перенести'
  }
  moving.append(says, from, to, move)

  save.onclick = async () => { const r = await ask('desk', { ton: +rate.value || 0 }); if (r.error) return toast(r.error); show(r.ton); toast(r.ton.rate ? 'Курс записан, «Криптой» есть на сайте вне Telegram' : 'Крипта выключена') }
  show(now); box.append(make('h2', 'Крипта'), told, rate, save, lost, byHash, moving)
}
