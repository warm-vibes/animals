// For admins: where the video goes, and what the world has earned.
import { $, el, game, on, toast } from './core.js'
import { openSheet, shutSheet } from './sheet.js'
import { post } from './tg.js'

const button = $('admin')
on('me', () => { button.hidden = !game.me.admin })
button.onclick = openStreams

async function openStreams() {
  const box = el('div'), now = await post('streams', {}), { earned } = game.me
  if (now.error) return toast(now.error)
  const going = r => `Видео идёт на: ${(r.targets || []).join(', ') || 'никуда'}`
  box.innerHTML = '<h2>Эфир</h2><p></p><label class="check"><input type="checkbox"><span></span></label><p></p><textarea placeholder="rtmp://a.rtmp.youtube.com/live2/КЛЮЧ&#10;rtmps://live.twitch.tv/app/КЛЮЧ"></textarea>'
  const [, about, open, hint, field] = box.children, tick = open.firstChild
  about.textContent = `Заработано: ${earned ? earned.stars : 0} звёзд за ${earned ? earned.orders : 0} вмешательств. ${going(now)}.`
  // The player's switch acts at once and by itself, and says so: it stands above the field, apart from its button.
  tick.checked = !!now.open; open.lastChild.textContent = 'Плеер по ссылке /tv/live.m3u8: делать видео и без трансляций, пока его кто-то смотрит. Применяется сразу'
  tick.onchange = async () => { const r = await post('streams', { open: tick.checked }); if (r.error) { tick.checked = !tick.checked; return toast(r.error) } toast(r.open ? 'Плеер открыт' : 'Плеер закрыт') }
  hint.textContent = 'Новые адреса трансляции с ключом, по одному в строке. «Сохранить» заменит ими нынешние, и видео пойдёт туда сразу.'
  const set = async targets => {
    const r = await post('streams', { targets }); if (r.error) return toast(r.error)
    // A line that was not taken is named by its number: the server never says a key back.
    const refused = (r.refused || []).length ? `. Не приняты строки: ${r.refused.join(', ')}. Адрес начинается с rtmp:// или rtmps://, без пробелов и кавычек, адресов не больше шести` : ''
    shutSheet(); toast(`${going(r)}${refused}`)
  }
  // Keys are never shown back, so the field opens empty: saved so, it would end every broadcast. From an empty field
  // nothing is saved, and turning the streams off is a button of its own, pressed twice.
  const save = el('button', 'go', 'Сохранить'); save.disabled = true
  field.oninput = () => { save.disabled = !field.value.trim() }
  save.onclick = () => set(field.value.split('\n').map(s => s.trim()).filter(Boolean))
  box.append(save)
  if ((now.targets || []).length) {
    const off = el('button', 'go', 'Выключить')
    off.onclick = () => { if (off.dataset.sure) return set([]); off.dataset.sure = '1'; off.textContent = 'Точно выключить?' }
    box.append(off)
  }
  openSheet(box)
}
