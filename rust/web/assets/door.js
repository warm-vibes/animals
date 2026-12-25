// The way from the plain page into Telegram, where a viewer has a name and can act. Nothing throws a visitor out by
// itself: what they tapped opens this sheet, and only its button leaves the page.

// `want` is what they were about to do: 'p_<power>' or 'p_<power>_<kind>', 'c_<kind>', 'a_<world>_<animal>', 'vote',
// 'o_<offer>', 'b_<auction>'. The bot's link does not carry it yet.
export function openDoor(sheet, state, want) {
  const box = document.createElement('div')
  box.dataset.want = want || ''
  box.innerHTML = '<h2>Остров ждёт тебя</h2><p>В Telegram всё в одно касание: голос и опека бесплатны, а остров запомнит твоё имя.</p><a class="go">В Telegram</a>'
  box.querySelector('a').href = `https://t.me/${(state && state.bot) || 'animals_reserve_bot'}?start=site`
  sheet.replaceChildren(box); sheet.hidden = false; sheet.onclick = e => { if (e.target === sheet) sheet.hidden = true }
}
