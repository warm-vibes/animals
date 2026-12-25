// What opens over the island and how it is closed: by a tap beside it, by a push down with the thumb, by Escape, by
// Telegram's own Back.
import { $, el } from './core.js'
import { wide, write } from './pixel.js'
import { tg } from './tg.js'

// Each thing that opens, the topmost first: whether it is open, and how to shut it.
const layers = []
export function layer(height, open, shut) { layers.push({ height, open, shut }); layers.sort((a, b) => b.height - a.height) }
const top = () => layers.find(one => one.open())
/** Shuts the topmost thing that is open. */
export function back() { const one = top(); if (one) one.shut(); mind() }
/** Something has opened or shut: Telegram's Back is there while it has something to shut. */
export function mind() { try { tg.BackButton[top() ? 'show' : 'hide']() } catch (_) {} }

/** Lets the thumb push `panel` down by any of its `handles`: it goes with the finger, and past 60 pixels it is shut.
 *  A touch that has not gone 8 pixels down is still a tap for whatever lies under it. */
export function drawer(panel, handles, shut) {
  let finger = null, from = 0, by = 0, pushed = false
  for (const handle of handles) {
    handle.addEventListener('pointerdown', e => { finger = e.pointerId; from = e.clientY; by = 0; pushed = false })
    handle.addEventListener('pointermove', e => {
      if (e.pointerId !== finger) return
      by = e.clientY - from
      if (!pushed) { if (by < 8) return; pushed = true; handle.setPointerCapture(finger); panel.style.transition = 'none' }
      panel.style.transform = `translateY(${Math.max(0, by)}px)`
    })
    const end = e => {
      if (e.pointerId !== finger) return
      finger = null; if (!pushed) return
      panel.style.transition = ''
      if (e.type === 'pointerup' && by > 60) shut()
      panel.style.transform = ''
    }
    handle.addEventListener('pointerup', end); handle.addEventListener('pointercancel', end)
    handle.addEventListener('click', e => { if (pushed) { pushed = false; e.stopPropagation(); e.preventDefault() } }, true)
  }
}

const sheet = $('sheet')
let going = 0
export function shutSheet() {
  if (sheet.hidden || going) return
  document.body.classList.remove('sheeted'); sheet.classList.add('going'); mind()
  going = setTimeout(() => { going = 0; sheet.hidden = true; sheet.classList.remove('going') }, 170)
}
layer(9, () => !sheet.hidden && !going, shutSheet)

/** Shows a sheet with `box` on it under a title; `side` is 'good' or 'ill' when it is of one of the two. */
export function openSheet(box, title, side = '') {
  clearTimeout(going); going = 0; sheet.classList.remove('going')
  const slab = el('div', `slab ${side}`), grab = el('div', 'grab'), x = el('button', 'x'), name = el('h2'), line = el('canvas', 'pt')
  x.setAttribute('aria-label', 'Закрыть'); x.onclick = shutSheet
  const room = Math.min(innerWidth, 460) - 104
  write(line, title, { size: wide(title) * 3 <= room ? 3 : wide(title) * 2 <= room ? 2 : 1.5, colour: side === 'ill' ? 'ember' : side === 'good' ? 'jade' : 'gold' })
  name.setAttribute('aria-label', title); name.append(line); grab.append(el('i'), name); box.classList.add('body')
  slab.setAttribute('role', 'dialog'); slab.append(grab, x, box); sheet.replaceChildren(slab); sheet.hidden = false
  document.body.classList.add('sheeted'); mind()
  drawer(slab, [grab], shutSheet)
  return box
}
sheet.onclick = e => { if (e.target === sheet) shutSheet() }

addEventListener('keydown', e => { if (e.key === 'Escape') back() })
try { tg.BackButton.onClick(back) } catch (_) {}
