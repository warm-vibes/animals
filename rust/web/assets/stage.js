// What is the loudest thing on the screen just now. Everything that moves to be noticed asks here first, so that one
// thing calls at a time: the news before an auction's last seconds, those before a new offer, that before an open
// vote, and only when none of them calls does a gleam run over the two sides. The page's style reads `data-loud`.
import { tell } from './core.js'

const ORDER = ['news', 'hot', 'offer', 'vote'], calling = new Set()
export const loudest = () => ORDER.find(one => calling.has(one)) || 'idle'
/** One of them begins to call or stops. */
export function loud(what, on) {
  const was = document.body.dataset.loud
  if (on) calling.add(what); else calling.delete(what)
  const now = loudest(); if (now === was) return
  document.body.dataset.loud = now; tell('loud', now)
}
