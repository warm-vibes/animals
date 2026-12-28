// Everything on the page that is drawn dot by dot: the letters of its big words and numbers, its icons, its cards
// and the animals on its buttons. All of it is painted here from the few lines of data below, so nothing is fetched
// but the game's own sheets of animals, which the viewer has fetched already.
import { el } from './core.js'

const EDGE = '#140e0a'
const { round, max, min, abs, floor, hypot } = Math

/** The nearest size to `px` at which a dot of a drawing covers whole pixels of the screen: any other size draws some
 *  dots wider than others. */
export const snap = px => { const fine = window.devicePixelRatio || 1; return max(1, round(px * fine)) / fine }

// The sizes everything drawn is in, told to the page's style: `--k` puts right what is a round number of dots there,
// `--u` is a dot of the cards in the hand and `--big` of a card shown alone, `--t` to `--t3` the font's three sizes.
export function fit() {
  const w = innerWidth, h = innerHeight, tell = (name, value) => document.documentElement.style.setProperty(name, value)
  const u = w >= 900 ? h > 640 ? 3.5 : 2.5 : h <= 560 ? 2 : w >= 360 && h >= 740 ? 3 : 2.5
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

/** A ring that runs out: `part` of it, of 1, is still lit. */
export function ring(canvas, dots, part, colour) {
  canvas.width = canvas.height = dots
  const g = canvas.getContext('2d'), middle = (dots - 1) / 2
  for (let y = 0; y < dots; y++) for (let x = 0; x < dots; x++) {
    const far = hypot(x - middle, y - middle)
    if (far > middle + .3 || far < middle - 4.3) continue
    let turn = Math.atan2(x - middle, middle - y) / 6.2832; if (turn < 0) turn += 1
    g.fillStyle = far > middle - .7 || far < middle - 3.3 ? EDGE : turn < part ? colour : 'rgba(48,34,24,.9)'
    g.fillRect(x, y, 1, 1)
  }
}

// ---------------------------------------------------------------- icons
// Rows of colours by letter, parted by `/`; a number says how many times the next letter stands, a dot is nothing.
const PAINT = {k:'#1a1423',w:'#ffffff',c:'#fff3d6',y:'#ffd34d',o:'#ff9a2e',r:'#e8432e',m:'#8f1d2c',p:'#7b3fa6',b:'#3fa7ff',n:'#1f5fbf',t:'#9be8ff',g:'#5fcf5a',d:'#2e8f46',l:'#b8f06a',s:'#9aa3b5',h:'#4f586c',e:'#7a4b2e',a:'#c98f5a',f:'#ff9fbd'}
const ICONS = {
  rain:'16./5.4w7./3.8w5./..12w../.14w./.14w./.ss10wss./..12s../16./3.b4.b4.b../..bt3.bt3.bt../..b4.b4.b3./6.b4.b4./5.bt3.bt4./5.b4.b5./16.',
  grass:'16./12.f3./3.f7.fyf../..fyf3.l3.f3./3.f4.l3.d3./3.d.l..ll..d.l./.l.d.l..lg..d.l./.l.d.lg.lg.ld.lg/.lgd.lg.lg.lg.lg/.lgdllg.gg.lgdlg/.ggdlgg.gdlggdgg/.gddggdggdggddgd/.3dg3dgddg4d/.15d/..13e./16.',
  heal:'16./.y12.y./3.3r3.3r4./..rffrr.5r3./.rrf10r../.5r3w5r../.5r3w5r../.3r7w3r../.3r7w3r../..4r3w4r3./3.3r3w3r4./4.7r5./.y3.5r6./6.3r5.y./7.r8./16.',
  brood:'16./16./7.cc7./6.4c6./..cc..4c..cc../.4c.cwcc.4c./.cwcc.4c.cwcc./.4c.4c.4c./.e3ca4ca3ce./.eaccaaccaaccae./.ee10aee./..eaeaaeaeaaee../..eeaeeaeea3e../3.10e3./16./16.',
  ark:'16./7.k8./6.ekrr6./6.ek3r5./4.6e6./4.e4ae6./4.eakkae6./.14e./.e12ae./..e3aeaae3ae../..ee8aee../b..10e..b/tbb.bbttbb.bbttb/bbt5bt5btb/nnb9nb3n/16.',
  lands:'16./..y5.l7./.3y3.ll.l5./..y4.lgll..y../7.dgl6./5.3gd3g4./3.3g3ldl3g../..gg9ldg./..g10ldg./..gg8lddg./..ee3g3l3gee./..ea3e3g3eae./..e3a5e3ae./3.ee3ae3aee../5.3ea3e4./7.3e6.',
  dry:'7.o8./..o4.o4.o3./3.o8.o3./4.o5yo5./3.o7yo4./3.9y4./oo.9y.oo./3.9y4./3.o7yo4./4.o5yo5./3.o7.o4./..o4.o4.o3./6ak5ak3a/aakaakk3akkaaka/akk4akaak3akk/16e',
  frost:'7.w8./5.t.w.t6./..t3.twt3.t3./3.t3.w3.t4./4.t..w..t5./.t3.t.w.t3.t../..t3.twt3.t3./15w./..t3.twt3.t3./.t3.t.w.t3.t../4.t..w..t5./3.t3.w3.t4./..t3.twt3.t3./5.t.w.t6./7.w8./16.',
  plague:'16./..l..6c..l../4.8c4./.l.10c3./3.10c.l./3.c3kcc3kc3./3.c3kcc3kc3./3.4ckk4c3./4.3ckk3c4./.l3.6c5./5.ckckck..l../5.ckckck5./..l3.4c6./12.l3./16./16.',
  wolves:'16./..h9.h3./..hh7.hh3./..hsh5.hsh3./..hss5hssh3./..h9sh3./..h9sh3./..hsyk3skysh3./..h9sh3./3.hss3wssh4./3.hswwkwwsh4./4.hwwkwwh5./4.hh3whh5./6.3h7./16./16.',
  fire:'16./7.r8./6.rr8./6.3r3.r3./5.rror..rr3./4.rroorr.rr3./4.rooyo4r3./3.rrooyyo3r3./3.roo4yorr3./..rroo4yoorr../..rroyyccyyorr../..rrooyccyoorr../3.rrooyyoorr3./4.3roo3r4./6.4r6./16.',
  meteor:'12.yy.o/10.oyyo../9.oyyo.o./7.ooyyo4./6.ooyyoo.o../5.rooyyo5./4.rrooyo..o3./3.3hroo7./..h3shro7./.hsshsshr7./.h5shh7./.hsh3shh7./.h3shshh7./..hhsshh8./3.4h9./16.',
  snd:'12./5.c3.c../4.cc4.c./.sccsc.c..c./.5c..c.c./.5c..c.c./.sccsc.c..c./4.sc4.c./5.s3.c../12./12./12.',
  mute:'12./5.c6./4.cc6./.sccsc.r..r./.5c..rr../.5c..rr../.sccsc.r..r./4.sc6./5.s6./12./12./12.',
  map:'12./.3c..4c../.cggcc3gcc./.c5grggc./.cgbbggrrgc./.cg3b4gc./.cggbb4gc./.c7gcc./.3cgg4c../3.4c5./12./12.',
  sun:'5.oo5./.o3.yy3.o./..y6.y../4.4y4./3.y3cyy3./oy.yccyyo.yo/oy.yc3yo.yo/3.4yoo3./4.y3o4./..y6.y../.o3.yy3.o./5.oo5.',
  rainc:'12./4.3w5./..7w3./.10w./.10w./..8s../12./..b..b..b3./.b..b..b4./12./3.b..b..b../..b..b..b3.',
  snow:'5.t6./3.t.w.t4./4.twt5./.t3.w3.t../..t..w..t3./tt7wtt./..t..w..t3./.t3.w3.t../4.twt5./3.t.w.t4./5.t6./12.',
  leaf:'12./7.3g../5.3gllg./4.gg4lg./3.gg3lgl../..ggllgllg../..gllgllgg../..glgllgg3./..ggllgg4./.d4g6./.d10./12.',
  flame:'5.r6./4.rr6./4.3r..r../3.rror.rr../..rroo4r../..rooyo3r../.rrooyyorr../.rro4yor../.rroyccyor../..rooyyorr../3.6r3./12.',
  eye:'............/............/...wwwwww.../.wwwbbbbwww./wwwbbkkbbwww/wwwbbkkbbwww/.wwwbbbbwww./...wwwwww.../............/............/............/............',
  crown:'............/............/.y...yy...y./.yy..yy..yy./.yyyyyyyyyy./.yyryybyyry./.yyyyyyyyyy./.oooooooooo./.yyyyyyyyyy./............/............/............',
  mast:'...s....s.../....s..s..../.....ss...../.hhhhhhhhhh./.httttttthh./.httttttthr./.httttttthh./.httttttthy./.hhhhhhhhhh./..hh....hh../............/............',
  back:'............/............/.s..rrrr..s./s..rrrrrr..s/s.rrfrrrrr.s/s.rrrrrrrr.s/s.rrrrrrrr.s/s..rrrrrr..s/.s..rrrr..s./............/............/............',
  // The moves of a chase.
  wave:'............/..tt....tt../.tbbt..tbbt./tbbbbttbbbbt/bbnnbbbbnnbb/............/..tt....tt../.tbbt..tbbt./tbbbbttbbbbt/bbnnbbbbnnbb/............/............',
  tree:'....gggg..../..gglgggdg../.gglggggggd./.glggggggdd./ggggglgggggd/.gggggggddd./.gdggggddd../..ddddddd.../.....ee...../.....ee...../....eeee..../............',
  herd:'.a..a......./.aaaa.a..a../.akak.aaaa../..aa..akak../..ee...aa.../aaaaaaaeeaa./aaaaaaaaaaaa/aaeaaaaeaaaa/e.e.e.ee.e.e/e.e.e.ee.e.e/............/............',
  hole:'............/............/....eeee..../..eeaaaaee../.eaaaaaaaae./eaaakkkkaaae/eaakkkkkkaae/eakkkkkkkkae/eakkkkkkkkae/eeeeeeeeeeee/............/............',
  zig:'...yyyyy..../..yyyyy...../..yyyy....../.yyyy......./.yyyyyyy..../.yyyyyyy..../....yyyy..../...yyyy...../...yyy....../..yyy......./..yy......../..y.........',
  ring:'....rrrr..../..rr....rr../.r..r..r..r./.r........r./r....cc....r/r.r.cccc.r.r/r.r.cccc.r.r/r....cc....r/.r........r./.r..r..r..r./..rr....rr../....rrrr....',
  chase:'............/............/rr...rr...../.rr...rr..../..rr...rr.../...rr...rr../....rr...rr./...rr...rr../..rr...rr.../.rr...rr..../rr...rr...../............',
  eyes:'............/...d..d..d../.dddddddddd./dddddddddddd/ddyyddddyydd/dyykydddkyyd/ddyyddddyydd/dddddddddddd/.dddddddddd./..dd.dd.dd../............/............',
  horn:'c..........c/cc........cc/.cc......cc./.cc......cc./..cc....cc../..ccc..ccc../...cccccc.../....aaaa..../....akka..../....aaaa..../.....kk...../............',
}
const drawn = {}
/** An icon as a canvas, with its dark edge about it if asked. */
function icon(name, edged) {
  const key = name + (edged ? 1 : 0)
  if (drawn[key]) return drawn[key]
  const rows = ICONS[name].replace(/(\d+)(.)/g, (_, n, c) => c.repeat(n)).split('/'), side = rows.length, by = edged ? 1 : 0
  const c = blank(side + 2 * by, side + 2 * by), g = c.getContext('2d')
  const each = put => rows.forEach((row, y) => { for (let x = 0; x < side; x++) if (PAINT[row[x]]) put(x, y, PAINT[row[x]]) })
  if (edged) { g.fillStyle = EDGE; each((x, y) => g.fillRect(x, y, 3, 3)) }
  each((x, y, colour) => { g.fillStyle = colour; g.fillRect(x + by, y + by, 1, 1) })
  return drawn[key] = c
}
const address = {}
/** Makes `node` show an icon. */
export function dress(node, name) {
  if (node.dataset.icon === name) return node
  node.dataset.icon = name; node.classList.add('ic'); node.style.setProperty('--n', icon(name, true).width)
  node.style.backgroundImage = `url(${address[name] || (address[name] = icon(name, true).toDataURL())})`
  return node
}
export const iconOf = name => dress(el('i'), name)

// What each power looks like, where its picture has another name, and the word on its button. A power the page does
// not know yet still has a picture and a word.
const LOOKS = { bloom: 'grass', litter: 'brood', land: 'lands', drought: 'dry', breath: 'heal', fog: 'frost', bone: 'brood', trap: 'plague', aid: 'wolves' }
const VERBS = {
  rain: 'Пролить', bloom: 'Вырастить', heal: 'Исцелить', litter: 'Подарить', ark: 'Призвать', land: 'Открыть',
  mutant: 'Пробудить', revolt: 'Поднять', drought: 'Иссушить', frost: 'Заморозить', plague: 'Наслать', wolves: 'Спустить', fire: 'Поджечь', meteor: 'Обрушить', breath: 'Вдохнуть', fog: 'Напустить', bone: 'Бросить', trap: 'Поставить', aid: 'Позвать',
}
export const look = (id, good) => { const name = LOOKS[id] || id; return ICONS[name] ? name : good ? 'leaf' : 'flame' }
export const verb = (id, good) => VERBS[id] || (good ? 'Сделать' : 'Устроить')
/** What a card shows: a power its picture, and a living card one like it or, with none, the animal it is for. */
export const faceOf = (it, state) => { const id = it.icon || it.id; return !ICONS[LOOKS[id] || id] && it.kind != null && state.kinds[it.kind] ? { art: state.kinds[it.kind].art, season: state.season } : { icon: look(id, it.good) } }
/** How rare a thing of this price is: 0 common to 3 legendary. */
export const rankOf = it => it.rarity ?? rarity(it.stars)
export const rarity = stars => stars < 50 ? 0 : stars < 100 ? 1 : stars < 200 ? 2 : 3
export const RARE = ['Обычная', 'Редкая', 'Эпическая', 'Легендарная']

// ---------------------------------------------------------------- the animals
const sheets = {}
/** The game's sheet of a kind, by its name among the sprites: the viewer and the cards share the one picture. */
export function sheet(art) {
  if (!sheets[art]) { sheets[art] = new Image(); sheets[art].src = `/art/${art}_atlas.png` }
  return sheets[art]
}
/** An animal that breathes, about `size` times its own 32 dots. */
export function sprite(art, size = 1) {
  const s = el('span', 'spr'), i = el('i')
  s.style.setProperty('--s', snap(size)); i.style.backgroundImage = `url(/art/${art}_atlas.png)`; s.append(i)
  return s
}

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

// The scene behind a card's window: the sky's three colours, the ground's two, what drifts through it, and maybe
// where a sun or a moon stands and its colour.
const SCENES = {
  rain:['#33466e','#52699a','#8299bd','#3f8f4a','#2c6a38','r'],grass:['#62bdff','#a3defc','#dff5c8','#63c14b','#3f9a3c','s',26,'#fff3a0'],
  heal:['#ffb5cc','#ffd9e4','#fff3e0','#8fd67a','#5fb45a','s'],brood:['#ff9f6a','#ffcc8a','#ffefc0','#7cc457','#4f9c3d','h',4,'#fff6c0'],
  ark:['#62bdff','#a3defc','#e4f6ff','#2f7fd0','#1c58a8','w',25,'#fff3a0'],lands:['#62bdff','#a3defc','#e4f6ff','#2f7fd0','#1c58a8','w'],
  dry:['#f07a1c','#ffab3c','#ffd97a','#c98f5a','#8a5a34','d'],frost:['#2b5590','#6aa3d8','#c6e2fb','#eef6ff','#b4d0ea','n'],
  plague:['#24102f','#472757','#5f7a34','#46562a','#2a361a','b'],wolves:['#0e1130','#1c2350','#353d74','#1f3a2e','#12241c','t',25,'#f4f0c8'],
  fire:['#26080f','#651317','#c23c1a','#3a1a12','#1d0c09','e'],meteor:['#090920','#18123c','#451c46','#2a1a2e','#140c18','t']
}
const DRIFT = { r: '#bfe0ff', n: '#fff', e: '#ffd34d', b: '#b8f06a', t: '#fff', s: '#fff', h: '#ff9fbd', d: '#fff0b0', w: '#e4f6ff' }
// Where an animal stands, by the season.
const HOMES = ['brood', 'grass', 'dry', 'frost']

function scene(g, what, f) {
  const place = SCENES[what.art ? HOMES[what.season] || 'grass' : what.icon] || SCENES[what.good ? 'grass' : 'wolves'], drift = place[5]
  g.fillStyle = place[0]; g.fillRect(0, 0, 30, 24); g.fillStyle = place[1]; g.fillRect(0, 7, 30, 17); g.fillStyle = place[2]; g.fillRect(0, 13, 30, 11)
  for (let x = 0; x < 30; x += 2) { g.fillStyle = place[1]; g.fillRect(x, 6, 1, 1); g.fillStyle = place[2]; g.fillRect(x + 1, 12, 1, 1) }
  if (place[6]) { g.fillStyle = place[7]; g.fillRect(place[6] - 2, 2, 5, 7); g.fillRect(place[6] - 3, 3, 7, 5) }
  g.fillStyle = place[3]; g.fillRect(0, 18, 30, 6); g.fillStyle = place[4]; g.fillRect(0, 21, 30, 3)
  for (let x = 0; x < 30; x += 4) g.fillRect((x + (drift === 'w' ? f : 0)) % 30, 19 + (x & 4 ? 1 : 0), 2, 1)
  if (what.art) {
    const animals = sheet(what.art)
    if (animals.complete && animals.naturalWidth) g.drawImage(animals, f % 4 * 32, 96, 32, 32, -1, -4, 32, 32) // seen from its side, all of it
  } else {
    const picture = icon(what.icon, true), falls = what.icon === 'meteor' ? f : 0, side = picture.width
    if (what.icon === 'fire' && f & 1) { g.save(); g.scale(-1, 1); g.drawImage(picture, -24, 1); g.restore() }
    else g.drawImage(picture, round(15 - side / 2) - falls, 1 + falls + (18 - side >> 1) + (drift === 'w' || what.icon === 'heal' ? f & 1 : 0))
  }
  g.fillStyle = DRIFT[drift]
  for (let i = 0; i < 7; i++) {
    const x = (i * 37 + 11) % 30, y = (i * 53 + 7) % 24
    if (drift === 'r') g.fillRect(x, (y + f * 5) % 24, 1, 3)
    else if (drift === 'n') g.fillRect((x + (f & 1)) % 30, (y + f * 2) % 24, 1 + (i & 1), 1 + (i & 1))
    else if (drift === 'e' || drift === 'b') g.fillRect(x, (y + 48 - f * 3) % 24, 1, 1 + (i & 1))
    else if (drift === 't') { if ((i + f) % 3) g.fillRect(x, y % 13, 1, 1) }
    else if (drift === 's') { if ((i + f) % 3 < 1) { const up = y % 15 + 1; g.fillRect(x, up - 1, 1, 3); g.fillRect(x - 1, up, 3, 1) } }
    else if (drift === 'h') { if (i < 4) g.fillRect(x, (y + 40 - f * 2) % 18, 2, 2) }
    else if (drift === 'd') g.fillRect((x + f) % 30, 14 + i % 4, 3, 1)
    else g.fillRect((x + f * 2) % 30, 19 + i % 4, 2, 1)
  }
}
const cards = new WeakMap()
function paint(host, f) {
  const c = cards.get(host), g = c.canvas.getContext('2d')
  g.clearRect(0, 0, 40, 54); g.save(); g.beginPath(); g.rect(5, 5, 30, 24); g.clip(); g.translate(5, 5); scene(g, c.what, f); g.restore()
  g.drawImage(frameOf(c.what.good, c.what.rank, c.what.price || 0), 0, 0)
}

/** Makes `host`, which is on the page already, a card: { good, rank, name, price?, icon } for a power, or with
 *  { art, season } in place of the icon for an animal. */
export function card(host, what) {
  host.classList.add('card'); host.classList.toggle('ill', !what.good); host.dataset.rank = what.rank
  const lift = el('span', 'lift'), rim = el('i', 'rim'), canvas = blank(40, 54), foil = el('span', 'foil'), plate = el('span', 'plate')
  canvas.className = 'cardface'; rim.style.backgroundImage = rimOf(what.good); foil.append(el('i'))
  // The name is as large as it can be on its plate of 28 by 10 dots, a word a line.
  const dot = parseFloat(getComputedStyle(host).getPropertyValue('--u')) || 2.5, words = plain(what.name).split(' '), n = words.length
  const size = max(1, min(floor(dot * 1.2) / 2, floor((28 * dot - 2) / max(1, ...words.map(wide)) * 2) / 2, floor((10 * dot - n + 1) / (7 * n) * 2) / 2))
  plate.append(...words.map(word => written(word, { colour: what.good ? 'dark' : 'pale', size, edge: false })))
  lift.append(rim, canvas, foil, plate); host.replaceChildren(lift)
  cards.set(host, { canvas, what }); paint(host, 0)
  const animals = what.art && sheet(what.art)
  if (animals && !animals.complete) animals.addEventListener('load', () => cards.get(host).what === what && paint(host, 0), { once: true })
  return host
}
/** A picture of the card as it is now, to fly on its own. */
export function copyOf(host) { const c = blank(40, 54); c.getContext('2d').drawImage(cards.get(host).canvas, 0, 0); return c }

// Only the one card in front of the viewer moves: three looks, a little under four a second.
let lively = null, look3 = 0
export const enliven = host => { lively = host }
setInterval(() => { if (lively && lively.isConnected && cards.has(lively) && !document.hidden) paint(lively, look3 = (look3 + 1) % 3) }, 280)

// The grain of the wood and the nap of the cloth, dot by dot as all else is, laid thinly over their colours.
{
  let seed = 7; const chance = () => (seed = seed * 16807 % 2147483647) / 2147483647
  const cloth = (name, lay) => { const c = blank(48, 48); lay(c.getContext('2d')); document.documentElement.style.setProperty(name, `url(${c.toDataURL()})`) }
  cloth('--grain', g => { for (let y = 0; y < 48; y++) for (let n = 0; n < 2; n++) { g.fillStyle = chance() < .6 ? 'rgba(10,5,2,.16)' : 'rgba(255,226,180,.07)'; const x = floor(chance() * 48), long = 5 + floor(chance() * 20); g.fillRect(x, y, long, 1); g.fillRect(x - 48, y, long, 1) } })
  cloth('--nap', g => { for (let n = 0; n < 520; n++) { g.fillStyle = chance() < .5 ? 'rgba(0,0,0,.13)' : 'rgba(255,255,255,.055)'; g.fillRect(floor(chance() * 48), floor(chance() * 48), 1, 1) } })
}
