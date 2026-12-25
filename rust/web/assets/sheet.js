// What opens over the island and how it is closed: by a tap beside it, by Escape, by Telegram's own Back.
import { $, el } from './core.js'
import { tg } from './tg.js'

// Each thing that opens, the topmost first: whether it is open, and how to shut it.
const layers = []
export function layer(height, open, shut) { layers.push({ height, open, shut }); layers.sort((a, b) => b.height - a.height) }
const top = () => layers.find(one => one.open())
/** Shuts the topmost thing that is open. */
export function back() { const one = top(); if (one) one.shut(); mind() }
/** Something has opened or shut: Telegram's Back is there while it has something to shut. */
export function mind() { try { tg.BackButton[top() ? 'show' : 'hide']() } catch (_) {} }

const sheet = $('sheet')
export const shutSheet = () => { sheet.hidden = true }
layer(9, () => !sheet.hidden, shutSheet)
// Any part may fill and show the sheet by itself, so it is watched and not told of.
new MutationObserver(mind).observe(sheet, { attributes: true, attributeFilter: ['hidden'] })

/** Shows a sheet of paper with `box` on it. */
export function openSheet(box) {
  const x = el('button', 'x'); x.setAttribute('aria-label', 'Закрыть'); x.onclick = shutSheet
  box.prepend(x); sheet.replaceChildren(box); sheet.hidden = false
  sheet.onclick = e => { if (e.target === sheet) shutSheet() }
  return box
}

addEventListener('keydown', e => { if (e.key === 'Escape') back() })
try { tg.BackButton.onClick(back) } catch (_) {}
