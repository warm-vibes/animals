#!/usr/bin/env python3
"""Makes assets/ostrov.woff2, the page's display face, and the same for the video in crates/island-draw/art, out of the same dots as the drawn words of assets/pixel.js: the
capitals, figures and signs are read from there, the small and the Latin letters are below. A letter is 7 dots high and
about 4 wide, and a dot is a tenth of the font's size: 20px, 30px and, where the screen is that fine, 15px fall on
whole pixels. Needs fonttools and brotli:  python3 rust/web/ostrov.py"""
import os, re
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
HERE = os.path.dirname(os.path.abspath(__file__))
pixel = open(f'{HERE}/assets/pixel.js', encoding='utf-8').read()
all_ = re.search(r"const all = '([^']+)'", pixel).group(1)
G = {}
for i in range(0, len(all_), 9):
    w, rows = int(all_[i+1]), [int(c, 32) for c in all_[i+2:i+9]]
    G[all_[i]] = (0, [''.join('#' if r >> (w-1-b) & 1 else '.' for b in range(w)) for r in rows])
def put(ch, art, top=None):
    rows = art.split('/'); G[ch] = ((7 - len(rows)) if top is None else top, rows)
low = {
 'а':'.##./...#/.###/#..#/.###','б':'.###/#.../###./#..#/#..#/#..#/.##.','в':'###./#..#/###./#..#/###.','г':'###/#../#../#../#..',
 'е':'.##./#..#/####/#.../.###','ж':'#.#.#/#.#.#/.###./#.#.#/#.#.#','з':'###./...#/.##./...#/###.','и':'#..#/#..#/#.##/##.#/#..#',
 'й':'.##./..../#..#/#..#/#.##/##.#/#..#','к':'#..#/#.#./##../#.#./#..#','л':'.###/.#.#/.#.#/.#.#/#..#','м':'#...#/##.##/#.#.#/#...#/#...#',
 'н':'#..#/#..#/####/#..#/#..#','о':'.##./#..#/#..#/#..#/.##.','п':'####/#..#/#..#/#..#/#..#','с':'.###/#.../#.../#.../.###','т':'###/.#./.#./.#./.#.',
 'х':'#..#/#..#/.##./#..#/#..#','ч':'#..#/#..#/.###/...#/...#','ш':'#.#.#/#.#.#/#.#.#/#.#.#/#####','ъ':'##.../.#.../.###./.#..#/.###.',
 'ы':'#....#/#....#/###..#/#..#.#/###..#','ь':'#.../#.../###./#..#/###.','э':'###./...#/.###/...#/###.','ю':'#..##./#.#..#/###..#/#.#..#/#..##.',
 'я':'.###/#..#/.###/.#.#/#..#','ё':'#..#/..../.##./#..#/####/#.../.###',
 'b':'#.../#.../###./#..#/#..#/#..#/###.','d':'...#/...#/.###/#..#/#..#/#..#/.###','f':'.##/#../###/#../#../#../#..','h':'#.../#.../###./#..#/#..#/#..#/#..#',
 'i':'#/./#/#/#/#/#','k':'#.../#.../#..#/#.#./##../#.#./#..#','l':'#./#./#./#./#./#./.#','m':'####./#.#.#/#.#.#/#.#.#/#.#.#','n':'###./#..#/#..#/#..#/#..#',
 'r':'#.#/##./#../#../#..','s':'.###/#.../.##./...#/###.','t':'.#./.#./###/.#./.#./.#./.##','u':'#..#/#..#/#..#/#..#/.###','v':'#...#/#...#/.#.#./.#.#./..#..',
 'w':'#...#/#.#.#/#.#.#/#.#.#/.#.#.','z':'####/...#/.##./#.../####',
 'D':'###./#..#/#..#/#..#/#..#/#..#/###.','F':'####/#.../#.../###./#.../#.../#...','G':'.###/#.../#.../#.##/#..#/#..#/.###','I':'###/.#./.#./.#./.#./.#./###',
 'J':'..##/...#/...#/...#/...#/#..#/.##.','L':'#.../#.../#.../#.../#.../#.../####','N':'#...#/##..#/##..#/#.#.#/#..##/#..##/#...#','Q':'.##./#..#/#..#/#..#/#..#/#.#./.#.#',
 'R':'###./#..#/#..#/###./#.#./#..#/#..#','S':'.###/#.../#.../.##./...#/...#/###.','U':'#..#/#..#/#..#/#..#/#..#/#..#/.##.','V':'#...#/#...#/#...#/#...#/.#.#./.#.#./..#..',
 'W':'#...#/#...#/#...#/#.#.#/#.#.#/#.#.#/.#.#.','Y':'#...#/#...#/.#.#./..#../..#../..#../..#..','Z':'####/...#/..#./.#../#.../#.../####',
 '(':'.#/#./#./#./#./#./.#',')':'#./.#/.#/.#/.#/.#/#.','/':'..#/..#/.#./.#./.#./#../#..','…':'#.#.#','№':'#..#.##./##.##..#/##.##..#/#.##.##./#.##..../#..#.###/#..#....','%':'##..#/##.#./..#../.#.##/#..##',
}
for ch, art in low.items(): put(ch, art)
put('★', '...#.../..###../#######/.#####./..###../.##.##./.#...#.')
for ch, art, top in [('д','.###./.#.#./.#.#./.#.#./#####/#...#',2),('р','###./#..#/#..#/#..#/###./#.../#...',2),('у','#..#/#..#/#..#/#..#/.###/...#/###.',2),
  ('ф','..#../..#../.###./#.#.#/#.#.#/#.#.#/.###./..#../..#..',0),('ц','#..#./#..#./#..#./#..#./#####/....#',2),('щ','#.#.#./#.#.#./#.#.#./#.#.#./######/.....#',2),
  ('g','.###/#..#/#..#/#..#/.###/...#/###.',2),('j','..#/.../..#/..#/..#/..#/..#/..#/##.',0),('q','.###/#..#/#..#/#..#/.###/...#/...#',2),
  (':','#/././#',3),(',','.#/#.',6),('Ё','#..#/..../####/#.../#.../###./#.../#.../####',-2),('«','.#.#/#.#./.#.#',3),('»','#.#./.#.#/#.#.',3),('—','#####',3),('–','####',3),('−','###',3),('×','#.#/.#./#.#',3),
  ("'",'#/#',0),('’','#/#',0),('"','#.#/#.#',0),('“','#.#/#.#',0),('”','#.#/#.#',0),('„','#.#/#.#',6),('_','####',7),('=','###/.../###',2),(';','.#/../../../.#/#.',2)]: put(ch, art, top)
for a, b in zip('ABCEHKMOPTXaceopxy', 'АВСЕНКМОРТХасеорху'): G[a] = G[b]
G['\u00a0'] = G[' ']
S = 100
def trace(cells):
    """The outline of a set of dots as closed ways, clockwise outside and the other way about holes."""
    out = {}
    for x, y in cells:
        for (nx, ny), a, b in [((x, y+1), (x, y+1), (x+1, y+1)), ((x+1, y), (x+1, y+1), (x+1, y)), ((x, y-1), (x+1, y), (x, y)), ((x-1, y), (x, y), (x, y+1))]:
            if (nx, ny) not in cells: out.setdefault(a, []).append(b)
    ways = []
    while out:
        start = at = next(iter(out)); way = []; came = None
        while True:
            goes = out[at]
            if len(goes) > 1 and came:  # where two dots touch by a corner, keep to the same dot: turn right
                dx, dy = at[0]-came[0], at[1]-came[1]
                goes.sort(key=lambda b: (b[0]-at[0], b[1]-at[1]) != (dy, -dx))
            to = goes.pop(0)
            if not goes: del out[at]
            way.append(at); came, at = at, to
            if at == start: break
        n = len(way)
        way = [p for i, p in enumerate(way) if (p[0]-way[i-1][0])*(way[(i+1)%n][1]-p[1]) != (p[1]-way[i-1][1])*(way[(i+1)%n][0]-p[0])]
        ways.append(way)
    return ways
glyphs, metrics, cmap, order = {}, {}, {}, ['.notdef']
def draw(name, top, rows):
    pen = TTGlyphPen(None); cells = {(x, 6-(top+r)) for r, row in enumerate(rows) for x, c in enumerate(row) if c == '#'}
    for way in trace(cells):
        pts = [((x+.5)*S, y*S) for x, y in way]; pts = [(int(a), int(b)) for a, b in pts]
        pen.moveTo(pts[0]); [pen.lineTo(p) for p in pts[1:]]; pen.closePath()
    g = pen.glyph(); glyphs[name] = g; metrics[name] = ((len(rows[0])+1)*S, 0)
draw('.notdef', 0, ['####']+['#..#']*5+['####'])
for ch, (top, rows) in sorted(G.items()):
    n = 'u%04X' % ord(ch); order.append(n); cmap[ord(ch)] = n
    draw(n, top, rows if ch not in ' \u00a0' else ['..'])
fb = FontBuilder(1000, isTTF=True); fb.setupGlyphOrder(order); fb.setupCharacterMap(cmap); fb.setupGlyf(glyphs)
for n in metrics: metrics[n] = (metrics[n][0], glyphs[n].xMin if glyphs[n].numberOfContours else 0)
fb.setupHorizontalMetrics(metrics); fb.setupHorizontalHeader(ascent=850, descent=-250)
fb.setupNameTable({'familyName': 'Ostrov', 'styleName': 'Regular', 'uniqueFontIdentifier': 'Ostrov 1', 'fullName': 'Ostrov', 'psName': 'Ostrov-Regular', 'version': 'Version 1.0'})
fb.setupOS2(sTypoAscender=850, sTypoDescender=-250, sTypoLineGap=0, usWinAscent=950, usWinDescent=300, sxHeight=500, sCapHeight=700, usWeightClass=700); fb.setupPost()
# The video writes with the same letters, and asks for them as they are.
fb.font.save(f'{HERE}/../crates/island-draw/art/ostrov.ttf')
f = fb.font; f.flavor = 'woff2'; f.save(f'{HERE}/assets/ostrov.woff2')
print(len(cmap), 'letters,', os.path.getsize(f'{HERE}/assets/ostrov.woff2'), 'bytes')
