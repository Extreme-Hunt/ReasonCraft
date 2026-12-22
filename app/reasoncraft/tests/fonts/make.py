"""Makes scripts.ttf, the font the tests use for scripts egui's fonts lack.

    python make.py scripts.ttf

Its glyphs are plain boxes, drawn here and copied from no font, so it is
part of ReasonCraft and under the same licence (MIT OR Apache-2.0). Needs
fontTools; the result is committed, so the tests do not.
"""

import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

EM = 1000


def box(width, bottom, top):
    pen = TTGlyphPen(None)
    if width:
        pen.moveTo((60, bottom))
        pen.lineTo((60, top))
        pen.lineTo((width - 60, top))
        pen.lineTo((width - 60, bottom))
        pen.closePath()
    return pen.glyph()


def span(first, last):
    return range(first, last + 1)


# Characters, advance and height; a different width per script, so a test
# sees which one was measured.
GROUPS = [
    (span(0x05D0, 0x05EA), 560, 600),  # Hebrew
    (span(0x0627, 0x064A), 520, 640),  # Arabic
    (span(0x0905, 0x0939), 640, 620),  # Devanagari letters
    ([0x093E, 0x093F, 0x0940, 0x094D], 300, 620),  # its signs aa, i, ii, virama
    (span(0x0E01, 0x0E30), 580, 560),  # Thai letters
    ([0x0E34, 0x0E35, 0x0E48], 200, 760),  # its marks i, ii, mai ek
    (span(0x3041, 0x3096), 1000, 700),  # hiragana
    ([ord(c) for c in "中文字日本語漢人東京大学生活的是不在有我"], 1000, 800),
    ([ord(c) for c in "한국어글자말"], 920, 760),
    # A macron as wide as a letter, which some fonts have: it stands beside
    # the letter instead of on it.
    ([0x0078, 0x0304], 1000, 500),
]
# Drawn as nothing: ideographic space, Braille blank and Hangul filler, and the
# Hebrew points, which have no width.
BLANK = [0x3000, 0x2800, 0x1160]
POINTS = span(0x05B0, 0x05C2)

glyphs = {".notdef": box(500, 0, 700)}
widths = {".notdef": 500}
cmap = {}
for chars, width, top in GROUPS:
    for code in chars:
        name = f"uni{code:04X}"
        glyphs[name] = box(width, 0, top)
        widths[name] = width
        cmap[code] = name
for code in [*BLANK, *POINTS]:
    name = f"uni{code:04X}"
    glyphs[name] = TTGlyphPen(None).glyph()
    widths[name] = 0 if code in POINTS else 1000
    cmap[code] = name

font = FontBuilder(EM, isTTF=True)
font.setupGlyphOrder(list(glyphs))
font.setupCharacterMap(cmap)
font.setupGlyf(glyphs)
font.setupHorizontalMetrics({n: (w, 60) for n, w in widths.items()})
font.setupHorizontalHeader(ascent=900, descent=-300)
font.setupNameTable(
    {
        "familyName": "ReasonCraft Test Scripts",
        "styleName": "Regular",
        "psName": "ReasonCraftTestScripts-Regular",
        "licenseDescription": "MIT OR Apache-2.0",
    }
)
font.setupOS2(sTypoAscender=900, sTypoDescender=-300, usWinAscent=900, usWinDescent=300, fsType=0)
font.setupPost()
font.font["head"].created = font.font["head"].modified = 3849984000
font.font.recalcTimestamp = False
font.save(sys.argv[1])
