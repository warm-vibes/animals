// The evening letters. While the page is open the server is told now and then that its viewer is here, so that no
// one is written to about an island they are looking at. And at a strong moment of the viewer's own animal, never
// as the page opens, they are asked whether the bot may write in the evening what came of it.

const HERE = 240000, LOOK = 40000, REST = 3 * 86400000

// `ask` is the server's word that the letters are on and this viewer has said neither yes nor no.
export function startLetters(tg, post, toast, ask) {
  let open = false
  const able = () => { try { return !!tg.requestWriteAccess && (!tg.isVersionAtLeast || tg.isVersionAtLeast('6.9')) } catch (_) { return false } }
  const rested = () => { try { return Date.now() - (+localStorage.getItem('letters') || 0) > REST } catch (_) { return true } }
  const later = () => { try { localStorage.setItem('letters', Date.now()) } catch (_) {} }
  ask = ask && able()

  function offer(moment) {
    open = true; later()
    const card = document.createElement('div'), text = document.createElement('div'), small = document.createElement('small'), yes = document.createElement('button'), no = document.createElement('button')
    card.className = 'card letters'; text.textContent = moment; small.textContent = 'Написать тебе вечером, что было дальше?'
    yes.textContent = 'Да'; no.textContent = 'Потом'; no.className = 'no'
    const shut = () => { card.remove(); open = false }
    no.onclick = shut
    yes.onclick = () => {
      shut()
      try { tg.requestWriteAccess(async may => { if (!may) return; const r = await post('push', { on: true }); if (r.error) return toast(r.error); ask = false; toast('Договорились. Напишу вечером, одно сообщение в день') }) } catch (_) { ask = false }
    }
    text.append(small); card.append(text, yes, no); document.body.append(card)
    setTimeout(() => { if (card.isConnected) shut() }, 20000)
  }

  async function look() {
    if (!document.hidden) { const r = await post('mine', {}); if (r.moment && ask && !open && rested()) offer(r.moment) }
    setTimeout(look, ask && rested() ? LOOK : HERE)
  }
  setTimeout(look, LOOK)
}
