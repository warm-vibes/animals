// The cards of the sea, dot by dot: the island's hand with pictures of its own. A picture is a few discs laid one on
// another: [x, y, radius, colour], with a fifth number for how far it sways.
export const el = (tag, name = '', text = '') => { const e = document.createElement(tag); if (name) e.className = name; if (text) e.textContent = text; return e }
const EDGE = '#140e0a'
const { round, max, min, abs, floor, hypot } = Math

/** The nearest size to `px` at which a dot of a drawing covers whole pixels of the screen: any other size draws some
 *  dots wider than others. */
export const snap = px => { const fine = window.devicePixelRatio || 1; return max(1, round(px * fine)) / fine }

// The sizes everything drawn is in, told to the page's style: `--k` puts right what is a round number of dots there,
// `--u` is a dot of the cards in the hand and `--big` of a card shown alone, `--t` to `--t3` the font's three sizes.
export function fit() {
  const w = innerWidth, h = innerHeight, tell = (name, value) => document.documentElement.style.setProperty(name, value)
  const u = h <= 700 ? 2 : w >= 900 ? 3 : w >= 390 ? 3 : w >= 360 ? 2.5 : 2
  tell('--k', snap(2) / 2); tell('--u', `${snap(u)}px`); tell('--big', `${snap(h <= 620 ? 2.5 : 3.5)}px`)
  tell('--t', `${snap(1.5) * 10}px`); tell('--t2', `${snap(2) * 10}px`); tell('--t3', `${snap(3) * 10}px`)
}
fit(); addEventListener('resize', fit)

export function blank(w, h) { const c = document.createElement('canvas'); c.width = w; c.height = h; return c }

// ---------------------------------------------------------------- letters
// Each is nine signs: the letter, how many dots it is wide, and its seven rows, a row being one digit to the base 32.
// Small letters are written as capitals and Ё as Е; `*` is a star. The page's own font is made of these same dots, by
// ostrov.py, for lines that are read and names that may have any letter in them.
const LETTERS = { '*': [7, [8, 28, 127, 62, 28, 54, 34]] }
{
  const all = 'А4699f999Б4f88e99eВ4e99e99eГ4f888888Д5eaaaavhЕ4f88e88fЖ5lleelllЗ4e11611eИ499bd999Й46099bd9К49aacaa9Л47555559М5hrllhhhН4999f999О46999996П4f999999Р4e99e888С46988896Т37222222У4999711eФ54ellle4Х49996999Ц5iiiiiv1Ч49997111Ш5llllllvЩ5lllllv1Ъ5o88e99eЫ5hhhpllpЬ4888e99eЭ4e11711eЮ5illtlliЯ479975990469bd99613262222724691248f34e11611e44999f11154f8e119664688e99674f112444846996996946997116 20000000:10100100+30027200-30007000!11111101?46912404.10000001,20000012·10001000▲504eevv0▼50vvee40D4e99999eF4f88e888G4788b997I37222227J43111196L4888888fN5hppljjhQ469999a5R4e99ea99S4788611eU49999996V5hhhhaa4W5hhhlllaY5hha4444Z4f12488f'
  for (let i = 0; i < all.length; i += 9) LETTERS[all[i]] = [+all[i + 1], [...all.slice(i + 2, i + 9)].map(c => parseInt(c, 32))]
  for (const [i, c] of [...'ABCEHKMOPTX'].entries()) LETTERS[c] = LETTERS['АВСЕНКМОРТХ'[i]]
}
// A colour is two: of a letter's upper half and of its lower.
const INK = {
  ink: ['#fffdf2', '#f1d79e'], gold: ['#fff6b0', '#ffb81f'], jade: ['#e2ffe6', '#6be89a'], leaf: ['#63e592', '#1f9a52'],
  ember: ['#ffd9b0', '#ff6a3c'], red: ['#ffd0c0', '#ff4b2e'], dark: ['#3b2a10', '#3b2a10'], pale: ['#ffd9c4', '#ffb49a'], edge: [EDGE, EDGE],
}
const letter = c => LETTERS[c] || LETTERS[' ']
const plain = words => String(words).toUpperCase().replace(/Ё/g, 'Е')
/** How many dots wide a line is. */
export const wide = words => { let w = -1; for (const c of plain(words)) w += letter(c)[0] + 1; return max(0, w) }

/** Sets the dots of a line, each `dot` pixels of the canvas, from `left` and `top` on, with a dark edge about them
 *  `edge` pixels wide and twice that below. */
function letters(g, words, left, top, colour, edge = 0, dot = 1) {
  const dots = []
  let x = 0
  for (const c of words) {
    const [w, rows] = letter(c)
    for (let r = 0; r < 7; r++) for (let b = 0; b < w; b++) if (rows[r] >> (w - 1 - b) & 1) dots.push([left + (x + b) * dot, top + r * dot, r, c === '*' && colour !== INK.dark])
    x += w + 1
  }
  if (edge) { g.fillStyle = EDGE; for (const [x, y] of dots) g.fillRect(x - edge, y - edge, dot + edge * 2, dot + edge * 3) }
  for (const [x, y, r, star] of dots) { g.fillStyle = (star ? INK.gold : colour)[r < 4 ? 0 : 1]; g.fillRect(x, y, dot, dot) }
}

/** Writes `words` on a canvas of the page, a dot about `size` pixels; written the same again, it does nothing. */
export function write(canvas, words, { colour = 'ink', size = 2, edge = true } = {}) {
  size = snap(size)
  const line = plain(words), key = `${line}|${colour}|${size}|${edge}`
  if (canvas.dataset.k === key) return canvas
  canvas.dataset.k = key
  // The canvas is in the screen's own pixels. Its letters stand one dot apart, so the edge is under half a dot: any
  // wider, and the edges of two would run together into a black board.
  const fine = window.devicePixelRatio || 1, dot = round(size * fine), by = edge ? max(1, floor((dot - 1) / 2)) : 0, w = wide(line) * dot + by * 2, h = 7 * dot + by * 3
  canvas.width = w; canvas.height = h; canvas.style.width = `${w / fine}px`; canvas.style.height = `${h / fine}px`
  letters(canvas.getContext('2d'), line, by, by, INK[colour], by, dot)
  return canvas
}
export const written = (words, how) => write(el('canvas', 'pt'), words, how)

/** How rare a thing of this price is: 0 common to 3 legendary. */
export const rarity = stars => stars < 50 ? 0 : stars < 100 ? 1 : stars < 200 ? 2 : 3
export const RARE = ['Обычная', 'Редкая', 'Эпическая', 'Легендарная']
// ---------------------------------------------------------------- cards
// 36 by 50 dots and a margin. The outline says whose it is: rounded for good, cut corners for ill. The metal of the
// frame says how rare it is: copper, steel, amethyst, gold.
const METAL = [['#e8c39a', '#b07a4a', '#6b4426'], ['#cfe6ff', '#5a8fe0', '#27407a'], ['#f0d0ff', '#a85be6', '#4d2385'], ['#fff7c0', '#ffc531', '#a8660f']]
const inside = (good, x, y) => {
  if (x < 0 || y < 0 || x > 35 || y > 49) return false
  const e = x < 18 ? x : 35 - x
  return good ? e >= (y < 7 ? [9, 6, 4, 3, 2, 1, 1][y] : y - 47) : e >= 5 - y && e >= y - 44
}
const depth = (good, x, y) => {
  let d = 0
  for (let k = 1; k < 4; k++) {
    for (const [a, b] of [[-k, -k], [k, -k], [-k, k], [k, k], [0, -k], [0, k], [-k, 0], [k, 0]]) if (!inside(good, x + a, y + b)) return d
    d = k
  }
  return d
}
const frames = {}
function frameOf(good, rank, price) {
  const key = `${good}|${rank}|${price}`
  if (frames[key]) return frames[key]
  const c = blank(40, 54), g = c.getContext('2d'), metal = METAL[rank], plate = good ? ['#8a6a34', '#fff8e6', '#efdcb0'] : ['#ff6a45', '#3a2240', '#1c0f20']
  for (let y = 0; y < 52; y++) for (let x = 0; x < 36; x++) {
    if (!inside(good, x, y)) { // the shadow it throws
      const near = inside(good, x, y - 1) ? .55 : inside(good, x, y - 2) ? .28 : 0
      if (near) { g.fillStyle = `rgba(8,5,3,${near})`; g.fillRect(x + 2, y + 2, 1, 1) }
      continue
    }
    const d = depth(good, x, y)
    if (d > 2 && x > 2 && x < 33 && y > 2 && y < 27) continue // the window the scene is seen through
    g.fillStyle = !d ? EDGE : d < 2 ? (x + y < 43 ? metal[0] : metal[2])
      : x > 1 && x < 34 && y < 28 ? '#1a1220'
        : x > 2 && x < 33 && y > 28 && y < 41 ? (x < 4 || x > 31 || y < 30 || y > 39 ? plate[0] : y < 35 ? plate[1] : plate[2])
          : y > 43 ? metal[2] : metal[1]
    g.fillRect(x + 2, y + 2, 1, 1)
  }
  for (let i = 0, x = 19 - rank * 2; i <= rank; i++, x += 4) { // a stud for each step of rarity
    g.fillStyle = EDGE; g.fillRect(x - 1, 27, 5, 5); g.fillStyle = metal[0]; g.fillRect(x + 1, 28, 1, 3); g.fillRect(x, 29, 3, 1)
  }
  if (price) { // the price in a gem on the corner, and below as many arrows as the card is strong
    const half = y => y < 4 ? 1 + y * 2 : y > 14 ? 1 + (18 - y) * 2 : 8
    const gem = (x, y) => y >= 0 && y < 19 && abs(x - 8) <= half(y)
    const deep = (x, y, k) => gem(x - k, y) && gem(x + k, y) && gem(x, y - k) && gem(x, y + k)
    for (let y = 0; y < 19; y++) for (let x = 0; x < 17; x++) if (gem(x, y)) {
      g.fillStyle = !deep(x, y, 1) ? EDGE : deep(x, y, 2) && y > 4 ? metal[2] : x + y < 13 ? metal[0] : metal[1]
      g.fillRect(x, y, 1, 1)
    }
    g.fillStyle = EDGE; g.fillRect(8, 1, 1, 1); g.fillRect(6, 2, 5, 1); g.fillRect(7, 3, 3, 1); g.fillRect(6, 4, 1, 1); g.fillRect(10, 4, 1, 1)
    const digits = String(price), x = 9 - round(wide(digits) / 2), arrows = (good ? '▲' : '▼').repeat(rank + 1)
    letters(g, digits, x, 7, INK.edge); letters(g, digits, x, 6, INK.ink)
    letters(g, arrows, 20 - round(wide(arrows) / 2), 43, INK[good ? 'jade' : 'ember'], 1)
  }
  return frames[key] = c
}
const rims = {}
function rimOf(good) {
  if (rims[good]) return rims[good]
  const c = blank(36, 50), g = c.getContext('2d'); g.fillStyle = good ? '#fff6c9' : '#ff8a5c'
  for (let y = 0; y < 50; y++) for (let x = 0; x < 36; x++) if (inside(good, x, y)) g.fillRect(x, y, 1, 1)
  return rims[good] = `url(${c.toDataURL()})`
}

const WET = ['#0c3a5c', '#13678a', '#2f9fae', '#c9b98a', '#8f8460'], NIGHT = ['#0a0a2a', '#171746', '#2b2a6a', '#4a4668', '#2c2a48'], RED = ['#2a0612', '#5c0f1c', '#a02626', '#4a1c22', '#2a0d14'], SUN = ['#2a8fb0', '#5cc4c8', '#a8ecd8', '#e2cf96', '#b39c66']
// Behind each: the water's three colours and the sand's two, then the discs.
export const ART = {
  eye: [WET, [15, 12, 9, '#f6fbff'], [16, 12, 6, '#2fb8c8', 1], [17, 12, 3.4, '#10131f', 1], [13, 8, 1.8, '#ffffff']],
  tail: [SUN, [8, 12, 6, '#ff9a5c'], [14, 12, 4, '#ff8a6a', 1], [18, 11, 3, '#ff7a7a', 2], [22, 12, 2.2, '#f06a90', 3], [25, 13, 1.4, '#e05aa0', 4], [6, 10, 1.8, '#ffffff'], [5, 10, 1, '#10131f']],
  jaw: [WET, [14, 12, 9, '#e8536a'], [19, 12, 6, '#2a0612'], [17, 6, 1.6, '#fff8e8'], [21, 7, 1.6, '#fff8e8'], [17, 18, 1.6, '#fff8e8'], [21, 17, 1.6, '#fff8e8'], [10, 7, 2.2, '#ffffff'], [11, 7, 1.1, '#10131f']],
  spike: [SUN, [15, 14, 6.5, '#7ec86a'], [15, 6, 1.8, '#fff3d6'], [15, 3, 1, '#fff3d6'], [8, 9, 1.8, '#fff3d6'], [5, 7, 1, '#fff3d6'], [22, 9, 1.8, '#fff3d6'], [25, 7, 1, '#fff3d6'], [7, 16, 1.6, '#fff3d6'], [23, 16, 1.6, '#fff3d6'], [13, 13, 1.4, '#10131f'], [18, 13, 1.4, '#10131f']],
  shell: [WET, [15, 13, 9, '#e8d2a8'], [15, 13, 6.6, '#c98f5a'], [15, 13, 4.4, '#f1dfba'], [15, 13, 2.2, '#a86a3c'], [12, 7, 1.6, '#ffffff']],
  light: [NIGHT, [9, 17, 5.5, '#4a5ac8'], [13, 11, 1.4, '#6a7ae0'], [16, 8, 1.4, '#6a7ae0'], [20, 8, 6, '#6a6a3a', 1], [20, 8, 4, '#ffd34d', 1], [20, 8, 2.2, '#fffbe0', 1], [7, 16, 1.4, '#ffffff']],
  gland: [WET, [15, 12, 8.5, '#7b3fa6'], [12, 9, 2.4, '#b8f06a', 1], [18, 13, 3, '#8fdc4a', 2], [13, 16, 1.8, '#d8ff9a', 1], [19, 7, 1.4, '#d8ff9a', 2], [25, 5, 1.4, '#b8f06a', 3], [6, 20, 1.2, '#b8f06a', 3]],
  belly: [SUN, [15, 13, 9.5, '#ffb35c'], [15, 14, 6.5, '#ffd99a'], [12, 13, 1.8, '#ff6a45', 1], [17, 16, 1.8, '#ff6a45', 2], [18, 11, 1.4, '#ff6a45', 1], [11, 6, 1.8, '#ffffff']],
  fin: [WET, [9, 13, 5.5, '#ff9a5c'], [15, 9, 3.4, '#ffc27a', 1], [19, 7, 3, '#ffd99a', 1], [16, 14, 3.4, '#ffb35c', 2], [21, 13, 3, '#ffd99a', 2], [23, 10, 2.4, '#ffe9bf', 1], [6, 11, 1.8, '#ffffff'], [5, 11, 1, '#10131f']],
  gas: [SUN, [15, 10, 8.5, '#d8fbff', 1], [15, 11, 6.8, '#8fdcec', 1], [12, 7, 2, '#ffffff', 1], [15, 20, 2.6, '#ff9a5c', 1], [24, 5, 1.6, '#d8fbff', 2], [5, 15, 1.4, '#d8fbff', 3]],
  grip: [NIGHT, [15, 7, 6, '#ff8a9c'], [7, 14, 3, '#ff8a9c'], [23, 14, 3, '#ff8a9c'], [15, 15, 3, '#ff8a9c'], [5, 19, 2.6, '#ffc6b8'], [25, 19, 2.6, '#ffc6b8'], [15, 20, 2.6, '#ffc6b8'], [13, 6, 1.4, '#10131f'], [18, 6, 1.4, '#10131f']],
  wayLight: [SUN, [24, 4, 4, '#fff3a0'], [13, 14, 7.5, '#3fae4a'], [10, 12, 1.8, '#a8f06a', 1], [15, 11, 1.8, '#a8f06a', 2], [13, 17, 1.8, '#a8f06a', 3], [17, 16, 1.4, '#d8ff9a', 1], [9, 16, 1.2, '#10131f']],
  wayBreath: [WET, [14, 13, 7.5, '#e8432e'], [14, 13, 4, '#ff8a5a', 1], [23, 6, 2.2, '#d8fbff', 1], [25, 12, 1.6, '#d8fbff', 2], [5, 6, 1.8, '#d8fbff', 3], [11, 10, 1.4, '#ffffff']],
  wayVent: [RED, [15, 23, 7, '#1a1220'], [15, 18, 3, '#ffb347', 1], [14, 13, 2.4, '#ff7a3a', 2], [17, 9, 2, '#ff5a3a', 3], [13, 5, 1.6, '#c23c4a', 1], [23, 14, 3.4, '#b06ae0', 2], [24, 13, 1, '#10131f', 2]],
  wayGuest: [SUN, [15, 12, 9, '#ffd9b0'], [16, 13, 4.6, '#4fbf52', 1], [15, 12, 1.2, '#10131f', 1], [18, 12, 1.2, '#10131f', 1], [11, 7, 1.8, '#ffffff']],
  shield: [WET, [15, 12, 10, '#9be8ff', 1], [15, 12, 8.2, '#13678a', 1], [14, 13, 4.6, '#ff9a5c'], [13, 11, 1.4, '#ffffff'], [13, 11, .8, '#10131f'], [9, 6, 1.6, '#ffffff', 1]],
  return: [NIGHT, [15, 14, 6, '#d8fbff', 1], [15, 14, 3.6, '#ffd34d', 1], [8, 6, 1.4, '#ffd34d', 2], [22, 6, 1.4, '#ffd34d', 3], [15, 3, 1.6, '#fffbe0', 2], [13, 13, 1, '#10131f', 1], [17, 13, 1, '#10131f', 1]],
  rare: [NIGHT, [15, 13, 8, '#7b3fa6'], [15, 12, 5.5, '#b06ae0'], [15, 11, 3, '#f0d0ff', 1], [6, 6, 1.4, '#ffd34d', 2], [24, 7, 1.4, '#ffd34d', 3], [23, 18, 1.2, '#ffd34d', 1]],
  brood: [SUN, [8, 15, 4, '#ff9fbd', 1], [16, 10, 4, '#8fe0a0', 2], [23, 16, 4, '#9bb8ff', 3], [7, 14, 1, '#10131f', 1], [10, 14, 1, '#10131f', 1], [15, 9, 1, '#10131f', 2], [18, 9, 1, '#10131f', 2], [22, 15, 1, '#10131f', 3], [25, 15, 1, '#10131f', 3]],
  leap: [RED, [8, 15, 4.5, '#5fcf8a'], [19, 12, 6.5, '#e05aa0', 1], [24, 5, 2.6, '#ffd34d', 2], [26, 16, 2.6, '#9be8ff', 3], [18, 11, 1.8, '#ffffff', 1], [18, 11, .9, '#10131f', 1], [8, 14, 1, '#10131f']],
  calm: [WET, [15, 12, 9, '#e8f6ff'], [15, 12, 7, '#2f9fae'], [12, 12, 1.8, '#e8f6ff'], [18, 12, 1.8, '#e8f6ff']],
  rain: [SUN, [6, 5, 1.8, '#ffd34d', 1], [12, 11, 1.8, '#ffb35c', 2], [18, 6, 1.8, '#ffd34d', 3], [24, 12, 1.8, '#ffb35c', 1], [8, 17, 1.8, '#ffd34d', 2], [16, 17, 1.8, '#ffd34d', 1], [25, 4, 1.8, '#ffd34d', 2]],
  murk: [WET, [9, 9, 5.5, '#1a1530', 1], [18, 8, 6.5, '#120e24', 2], [14, 15, 6, '#1a1530', 3], [24, 14, 4, '#120e24', 1], [11, 11, 1.4, '#ffffff'], [17, 11, 1.4, '#ffffff']],
  float: [SUN, [8, 9, 4, '#5fcf8a', 1], [20, 6, 3.6, '#ff9fbd', 2], [15, 15, 3, '#9bb8ff', 3], [8, 18, 1, '#ffffff', 2], [20, 14, 1, '#ffffff', 1], [25, 18, 1, '#ffffff', 3], [7, 8, 1, '#10131f', 1], [19, 5, 1, '#10131f', 2]],
  honey: [RED, [15, 5, 6, '#ffb81f'], [10, 12, 3, '#ffc93f', 1], [16, 15, 3.4, '#ffb81f', 2], [21, 11, 2.6, '#ffd96a', 3], [16, 21, 1.8, '#ffc93f', 1]],
  whirl: [WET, [15, 12, 10, '#5cc4c8'], [15, 12, 8, '#13678a'], [16, 12, 6, '#5cc4c8'], [16, 12, 4.4, '#0c3a5c'], [16, 12, 2, '#a8ecd8'], [6, 6, 1.4, '#ff9a5c', 1], [24, 18, 1.4, '#ffd34d', 2]],
  famine: [NIGHT, [15, 13, 7, '#6a6078'], [15, 14, 4.6, '#2c2a48'], [12, 10, 1.8, '#ffffff'], [18, 10, 1.8, '#ffffff'], [12, 11, .9, '#10131f'], [18, 11, .9, '#10131f'], [25, 5, 1.4, '#4a4668', 1]],
  jaws: [WET, [8, 12, 5, '#5fcf8a'], [12, 12, 3, '#2a0612'], [12, 9, 1.1, '#fff8e8'], [12, 15, 1.1, '#fff8e8'], [22, 12, 5, '#e8536a'], [20, 13, 1, '#10131f'], [7, 9, 1.1, '#10131f']],
  blood: [RED, [15, 9, 7.5, '#ff5a3a'], [13, 7, 1.8, '#c23c1a'], [18, 11, 1.4, '#c23c1a'], [6, 19, 2, '#2a0612', 1], [22, 19, 2, '#2a0612', 2], [6, 18, .8, '#ffd34d', 1], [22, 18, .8, '#ffd34d', 2]],
  ocean: [SUN, [15, 14, 6.5, '#d8fbff', 1], [15, 14, 5, '#5cc4c8', 1], [8, 7, 3.4, '#d8fbff', 2], [8, 7, 2.2, '#8fdcec', 2], [23, 6, 2.6, '#d8fbff', 3], [23, 6, 1.5, '#8fdcec', 3], [13, 12, 1.4, '#ffffff', 1]],
  huge: [SUN, [15, 15, 11, '#5fcf8a'], [11, 9, 3, '#ffffff'], [19, 9, 3, '#ffffff'], [12, 10, 1.5, '#10131f'], [19, 10, 1.5, '#10131f'], [15, 17, 2.4, '#2a7a4a'], [3, 20, 1.6, '#ff9a5c', 1]],
  giant: [NIGHT, [17, 12, 10, '#3f58a8'], [9, 14, 5, '#120e24'], [8, 10, 1.4, '#fff8e8'], [11, 18, 1.4, '#fff8e8'], [16, 6, 2.4, '#ffd34d'], [16, 6, 1.1, '#10131f'], [3, 14, 1.4, '#ff9a5c', 1]],
  wave: [RED, [6, 14, 4, '#5fcf8a', 1], [13, 9, 4, '#ffd34d', 2], [20, 14, 4, '#e05aa0', 3], [26, 8, 3.4, '#9be8ff', 1], [6, 13, 1.1, '#10131f', 1], [13, 8, 1.1, '#10131f', 2], [20, 13, 1.1, '#10131f', 3], [26, 7, 1.1, '#10131f', 1]],
  flesh: [WET, [6, 14, 4.5, '#5fcf8a', 0], [12, 11, 4.5, '#6ee0a0', 1], [18, 12, 4.2, '#7ff0b0', 2], [24, 9, 3.6, '#a8ffcc', 3], [5, 12, 1.4, '#10131f']],
  bud: [SUN, [13, 14, 7.5, '#ff9fbd'], [21, 9, 4, '#ffc6d8', 1], [22, 8, 1.2, '#10131f', 1], [7, 7, 3, '#ffc6d8', 2], [7, 6, 1, '#10131f', 2], [11, 12, 1.4, '#10131f'], [16, 12, 1.4, '#10131f']],
}
function scene(g, what, f) {
  const [sky, ...discs] = ART[what.icon] || ART.eye
  g.fillStyle = sky[0]; g.fillRect(0, 0, 30, 24); g.fillStyle = sky[1]; g.fillRect(0, 7, 30, 17); g.fillStyle = sky[2]; g.fillRect(0, 14, 30, 10)
  for (let x = 0; x < 30; x += 2) { g.fillStyle = sky[1]; g.fillRect(x, 6, 1, 1); g.fillStyle = sky[2]; g.fillRect(x + 1, 13, 1, 1) }
  g.fillStyle = sky[3]; g.fillRect(0, 21, 30, 3); g.fillStyle = sky[4]; for (let x = 0; x < 30; x += 5) g.fillRect(x, 22, 3, 1)
  const ball = (x, y, r, colour) => { g.fillStyle = colour; for (let b = floor(y - r); b <= y + r; b++) for (let a = floor(x - r); a <= x + r; a++) if (hypot(a - x, b - y) <= r) g.fillRect(a, b, 1, 1) }
  const put = by => { for (const [x, y, r, colour, sway = 0] of discs) ball(x, y + [0, 1, -1][(f + sway) % 3] * (sway ? 1 : 0), r + by, by ? EDGE : colour) }
  put(1.1); put(0)
  g.fillStyle = 'rgba(255,255,255,.7)'; for (let n = 0; n < 5; n++) g.fillRect((n * 37 + 4) % 30, (n * 53 + 40 - f * 3) % 22, 1, 1)
}
/** The picture of an organ alone, without its card. */
export function icon(id) { const c = blank(30, 24); scene(c.getContext('2d'), { icon: id }, 0); c.className = 'pt'; return c }
const cards = new WeakMap()
function paint(host, f) {
  const c = cards.get(host), g = c.canvas.getContext('2d')
  g.clearRect(0, 0, 40, 54); g.save(); g.beginPath(); g.rect(5, 5, 30, 24); g.clip(); g.translate(5, 5); scene(g, c.what, f); g.restore()
  g.drawImage(frameOf(c.what.good, c.what.rank, c.what.price || 0), 0, 0)
}

/** Makes `host`, which is on the page already, a card: { good, rank, name, price?, icon }. */
export function card(host, what) {
  host.classList.add('card'); host.classList.toggle('ill', !what.good); host.dataset.rank = what.rank
  const lift = el('span', 'lift'), rim = el('i', 'rim'), canvas = blank(40, 54), foil = el('span', 'foil'), plate = el('span', 'plate')
  canvas.className = 'cardface'; rim.style.backgroundImage = rimOf(what.good); foil.append(el('i'))
  // The name is as large as it can be on its plate of 28 by 10 dots, a word a line.
  const dot = parseFloat(getComputedStyle(host).getPropertyValue('--u')) || 2.5, words = plain(what.name).split(' '), n = words.length
  const size = max(.7, min(floor(dot * 1.2) / 2, floor((28 * dot - 2) / max(1, ...words.map(wide)) * 4) / 4, floor((10 * dot - n + 1) / (7 * n) * 2) / 2))
  plate.append(...words.map(word => written(word, { colour: what.good ? 'dark' : 'pale', size, edge: false })))
  lift.append(rim, canvas, foil, plate); host.replaceChildren(lift)
  cards.set(host, { canvas, what }); paint(host, 0)
  return host
}
/** A picture of the card as it is now, to fly on its own. */
export function copyOf(host) { const c = blank(40, 54); c.getContext('2d').drawImage(cards.get(host).canvas, 0, 0); return c }

// Only the one card in front of the viewer moves: three looks, a little under four a second.
let lively = null, look3 = 0
export const enliven = host => { lively = host }
setInterval(() => { if (lively && lively.isConnected && cards.has(lively) && !document.hidden) paint(lively, look3 = (look3 + 1) % 3) }, 280)
