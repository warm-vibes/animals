// Skins: how each pattern looks, small, for its button; and the way to one of them in stars.
const { min, floor, sin, hypot } = Math
/** The colour a body has under each pattern, by its number; none keeps its own. */
export const UNDER = [null, [.97, .74, .36], [1, .56, .18], [.13, .09, .27], [.97, .96, .92], [.95, .84, .6], [.05, .07, .14], null, null]
const hash = (x, y) => { const s = sin(x * 127.1 + y * 311.7) * 43758.5453; return s - floor(s) }
const noise = (x, y) => { const i = floor(x), j = floor(y), f = x - i, g = y - j, a = f * f * (3 - 2 * f), b = g * g * (3 - 2 * g), l = (p, q, k) => p + (q - p) * k; return l(l(hash(i, j), hash(i + 1, j), a), l(hash(i, j + 1), hash(i + 1, j + 1), a), b) }
function near(x, y) { let a = 9, b = 9; for (let i = floor(x) - 1; i <= floor(x) + 1; i++) for (let j = floor(y) - 1; j <= floor(y) + 1; j++) { const d = hypot(i + .15 + hash(i, j) * .7 - x, j + .15 + hash(j + 7, i) * .7 - y); if (d < a) { b = a; a = d } else if (d < b) b = d } return [a, b] }
const to = (a, b, k) => a.map((x, n) => x + (b[n] - x) * Math.max(0, min(1, k)))
/** One dot of a swatch. */
function dot(n, x, y) {
  const own = UNDER[n] || [.35, .8, .75]
  if (n === 1) { const [a] = near(x * 3.4, y * 3.4), broken = noise(x * 9, y * 9) > .3; return a < .2 ? [.72, .43, .16] : a < .37 && broken ? [.16, .08, .05] : own }
  if (n === 2) return sin(x * 13 + noise(x * 3, y * 4) * 6) > .45 ? [.08, .05, .05] : own
  if (n === 3) { const s = hash(floor(x * 26), floor(y * 26)); return s > .955 ? [1, 1, .95] : to(own, [.62, .22, .75], noise(x * 3, y * 3) * 1.5 - .5) }
  if (n === 4) return sin(x * 15 + noise(x * 2.5, y * 4) * 6) > .05 ? [.07, .07, .09] : own
  if (n === 5) { const [a, b] = near(x * 3, y * 3); return b - a > .12 ? [.68, .37, .14] : own }
  if (n === 6) { const k = Math.abs(noise(x * 5, y * 5) - .5); return k < .06 ? [.35, 1, .85] : own }
  if (n === 7) { const [a] = near(x * 3.2, y * 3.2); return a < .3 ? [1, .97, .92] : own }
  if (n === 8) return [0, 2.1, 4.2].map(p => .6 + .4 * sin(x * 6 + y * 3 + p))
  return own
}
export function swatch(n, w = 56, h = 36) {
  const c = document.createElement('canvas'); c.width = w; c.height = h; const g = c.getContext('2d'), d = g.createImageData(w, h)
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const [r, q, b] = dot(n, x / h, y / h), light = 1.08 - y / h * .35, o = (y * w + x) * 4; d.data[o] = r * 255 * light; d.data[o + 1] = q * 255 * light; d.data[o + 2] = b * 255 * light; d.data[o + 3] = 255 }
  g.putImageData(d, 0, 0); return c
}
async function post(what, body) { try { const r = await fetch(`api/${what}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }); return await r.json().catch(() => ({ error: 'Вода не ответила' })) } catch { return { error: 'Нет связи' } } }
/** Buys a skin for good; `did` when it is worn. An admin is given it. */
export async function buy(n, { ask, tg, admin, note, door, did }) {
  if (!admin && !tg) return door()
  const init = ask(), r = await post('cast', { init, power: 'skin', n, gift: !!admin }); if (r.error) return note(r.error)
  const settle = async () => { for (let k = 0; k < 20; k++) { await new Promise(then => setTimeout(then, 900 + k * 250)); const s = await post('order', { init, id: r.order }); if (s.state === 'done') return did(); if (s.state === 'back') return note(`Не вышло: ${s.why}. Звёзды возвращаются`) } }
  if (!r.link) return settle()
  if (!tg.openInvoice) return note('Обнови Telegram, чтобы платить звёздами')
  tg.openInvoice(r.link, how => { if (how === 'paid') { note('Надеваю окрас'); settle() } })
}
