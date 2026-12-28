// Telegram: who the viewer is, what the page asks of the server in their name, and their Stars.
import { game, tell, toast } from './core.js'

// A private preview may be tried with no Telegram: its address ends with #dev=<its key>, kept for the next visit.
let devKey = (location.hash.match(/dev=([\w-]+)/) || [])[1] || ''
try { if (devKey) { localStorage.setItem('dev', devKey); history.replaceState(null, '', location.pathname) } else devKey = localStorage.getItem('dev') || '' } catch (_) {}
// The key is read once, as the page opens: its link opened again over an open page is taken as a new visit.
addEventListener('hashchange', () => { if (/dev=/.test(location.hash)) location.reload() })
export const real = window.Telegram && window.Telegram.WebApp && window.Telegram.WebApp.initData ? window.Telegram.WebApp : null
export const tg = real || (devKey ? { initData: `dev:${devKey}`, openInvoice: (_, then) => then('paid'), ready() {}, expand() {} } : null)
// Said at once, before the island is there: Telegram takes its own curtain away, and ours is under it.
const SEA = '#1f3d63'
if (tg) { tg.ready(); tg.expand(); try { tg.disableVerticalSwipes(); tg.setHeaderColor(SEA); tg.setBackgroundColor(SEA) } catch (_) { /* an older Telegram */ } }
// The whole screen from the start, on a phone: Telegram's own buttons then lie over the top, and the page's edges
// (`--st`) leave them their place. One who leaves it is not put back.
if (real && /^(ios|android)/.test(real.platform || '') && real.isVersionAtLeast && real.isVersionAtLeast('8.0')) {
  try { real.onEvent('fullscreenFailed', () => {}); real.requestFullscreen() } catch (_) { /* it stays as tall as it is */ }
  for (const what of ['fullscreenChanged', 'safeAreaChanged', 'contentSafeAreaChanged']) real.onEvent(what, () => dispatchEvent(new Event('resize')))
}

/** A touch the hand feels: 'tap', 'pick', 'ok', 'bad'. An older Telegram, or a phone without it, does nothing. */
export function buzz(how = 'tap') {
  try {
    const h = tg.HapticFeedback
    if (how === 'pick') h.selectionChanged(); else if (how === 'tap') h.impactOccurred('light'); else h.notificationOccurred(how === 'ok' ? 'success' : 'warning')
  } catch (_) {}
}

// Telegram signs who the viewer is when the island is opened, and the server takes its word for a day. A page
// open for longer is refused once (401), and from then on says why at each tap without asking the server again:
// only opening the island anew brings a fresh signature. The picture and the music need none and go on.
let stale = ''
export async function post(what, body) {
  if (stale) return { error: stale }
  try {
    const r = await fetch(`/api/${what}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ init: tg ? tg.initData : '', ...body }) }), said = await r.json()
    if (r.status === 401) { stale = said.error || 'Закрой остров и открой его заново'; return { error: stale } }
    return said
  } catch (e) { return { error: 'Нет связи, попробуй ещё раз' } }
}

/** On the plain page an act opens the way into Telegram instead: true when it did. */
export function needTelegram(want) { if (tg) return false; tell('door', want); return true }

/** Asks for something free; true when it was done, or all that was answered when the `whole` is wanted, and otherwise the viewer has been told why not. */
export async function ask(what, body, want, whole = false) {
  if (needTelegram(want || what)) return false
  const r = await post(what, body); if (r.error) { toast(r.error); return false }
  buzz('pick'); return whole ? r : true
}

/** Asks the server for an invoice and has Telegram show it; true once it is paid. */
export async function buy(what, body, want) {
  if (needTelegram(want || what)) return false
  if (tg.isVersionAtLeast && !tg.isVersionAtLeast('6.1')) { toast('Обнови Telegram, чтобы платить звёздами'); return false }
  const r = await post(what, body); if (r.error) { toast(r.error); return false }
  const how = await new Promise(then => { try { tg.openInvoice(r.link, then) } catch (_) { then('busy') } })
  if (how === 'failed') toast('Оплата не прошла, звёзды на месте')
  else if (how === 'busy') toast('Счёт уже открыт')
  else if (how === 'pending') toast('Платёж в пути. Остров ответит, как только он дойдёт')
  return how === 'paid'
}

/** The viewer's animal as the server tells of it; and, once, how the one before it ended. */
export function own(ward) {
  if (ward && ward.passed) tell('passed', ward)
  return ward && ward.id ? ward : null
}

/** Who the viewer is, asked anew. */
export async function readMe() {
  if (!tg) return {}
  const r = await post('me', { tz: -new Date().getTimezoneOffset() })
  if (r.error) { if (!real) toast(r.error); return r }
  // A server that does not tell of the viewer's own animal leaves the page with what it saw itself.
  game.wards = 'ward' in r
  if (game.wards) r.ward = own(r.ward)
  if (!game.wards && game.me.ward) r.ward = game.me.ward
  game.me = r; tell('me'); return r
}
