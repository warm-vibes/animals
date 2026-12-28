// Makes crates/island-draw/art/hud.png, the page's drawings as the video wants them: run once in a browser, on a page
// that has assets/pixel.js with `ICONS, icon, scene, frameOf, SCENES, HOMES` exported from it, whenever one of those has
// changed. Rows: the icons, 18 dots each, those of the moves beside the seasons; the scenes of the cards, 30 by 24, in their three looks; the four seasons
// an animal stands in; the frames, 40 by 54, good and ill by rarity; the grain of the wood. `kit.rs` reads it.
import { ICONS, icon, scene, frameOf, SCENES, blank } from './assets/pixel.js'
const out = blank(432, 232), g = out.getContext('2d')
const names = Object.keys(ICONS), first = names.indexOf('wave')
names.slice(0, first).forEach((name, i) => g.drawImage(icon(name, true), i * 18, 0))
names.slice(first).forEach((name, i) => g.drawImage(icon(name, true), 126 + i * 18, 94))
;[...Object.keys(SCENES), 'leaf', 'flame'].forEach((name, i) => {
  for (let f = 0; f < 3; f++) { const c = blank(30, 24); scene(c.getContext('2d'), { icon: name, good: name !== 'flame' }, f); g.drawImage(c, i * 30, 20 + f * 24) }
})
for (let season = 0; season < 4; season++) { const c = blank(30, 24); scene(c.getContext('2d'), { art: 'nothing', season }, 0); g.drawImage(c, season * 30, 92) }
for (let i = 0; i < 8; i++) g.drawImage(frameOf(i < 4, i % 4, ' '), i * 40, 120)
const grain = new Image(); grain.src = getComputedStyle(document.documentElement).getPropertyValue('--grain').match(/url\("?(.*?)"?\)/)[1]
await grain.decode(); g.drawImage(grain, 0, 180)
document.body.append(out) // to be saved from here
