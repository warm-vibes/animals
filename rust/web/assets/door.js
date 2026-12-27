// The way from the plain page into Telegram, where a viewer has a name and can act. Nothing throws a visitor out
// by itself: what they tapped opens this sheet, and its link carries what they wanted, so that the island opens
// in Telegram on that very thing.

// `want` is what they were about to do: 'p_<power>' or 'p_<power>_<kind>', 'c_<kind>', 'a_<world>_<animal>', 'vote'.
export function openDoor(sheet, state, want) {
  const link = `web${want ? `-${want}` : ''}`, box = document.createElement('div')
  box.innerHTML = '<h2>Остров ждёт тебя</h2><p>В Telegram всё в одно касание: голос и опека бесплатны, твой выбор уже там.</p><figure class="qr"><img alt="QR-код острова"><figcaption>Наведи камеру телефона</figcaption></figure><a class="go">В Telegram</a>'
  const picture = box.querySelector('img'), go = box.querySelector('a')
  picture.src = `/qr/${link}.png`
  picture.onerror = () => { picture.parentNode.hidden = true }
  go.href = `${(state && state.door) || `https://t.me/${(state && state.bot) || 'animals_reserve_bot'}?start=`}${link}`
  go.target = '_blank'; go.rel = 'noopener'
  sheet.replaceChildren(box); sheet.hidden = false; sheet.onclick = e => { if (e.target === sheet) sheet.hidden = true }
}

// What the link that opened the island here was carrying, as [what, …], and forgotten once read: in the Mini App's
// own start word, or in the address when it was opened by the bot's button. The start word is still there when the
// page is loaded again; that it was read is remembered by this opening's own signature.
export function wanted(tg) {
  const query = new URLSearchParams(location.search), told = (tg && tg.initDataUnsafe) || {}
  let start = told.start_param || ''
  try { const once = `${start} ${told.hash || ''}`; if (start && sessionStorage.getItem('came') === once) start = ''; else if (start) sessionStorage.setItem('came', once) } catch (_) { /* no store: at worst it is read again */ }
  const link = start || query.get('s') || ''
  if (query.has('s')) history.replaceState(null, '', location.pathname + location.hash)
  const at = link.indexOf('-')
  return at > 0 && /^[\w-]{1,64}$/.test(link) ? link.slice(at + 1).split('_') : []
}
