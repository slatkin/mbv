#!/usr/bin/env python3
"""Build `mbv-password-dots.woff2`: a font whose every glyph is one disc.

Blitz 0.3 paints an `<input type="password">` as plain text: it reads no
`-webkit-text-security`, and its editor has no mask. A secret field therefore
asks for this face (`--field-secret-font-family` in `app.css`), and the input
paints a disc for each character while its value stays the real text.

One glyph answers every code point from U+0020 to U+10FFFF through a cmap
format 13 subtable (many-to-one ranges), so a password with accents, CJK, or
emoji paints discs too and never falls back to a face that shows the letter.
A format 4 subtable repeats the Basic Multilingual Plane's first block for
readers that skip format 13.

The output is original work with no third-party licence. Regenerate with:

    python3 -I crates/mbv-gui/assets/fonts/generate-password-dots.py

(fontTools and brotli are required.)
"""

import math
import pathlib
import struct

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables._c_m_a_p import cmap_format_13

UNITS_PER_EM = 1000
ADVANCE = 600  # the mono faces' advance, so a disc takes one character cell
DISC_RADIUS = 175
DISC_CENTRE = (ADVANCE // 2, 330)  # on the lowercase letters' middle
LAST_CODE_POINT = 0x10FFFF
FIRST_CODE_POINT = 0x20


def disc():
    """A closed contour of 8 off-curve points: TrueType's implied on-curve
    midpoints make it a circle of `DISC_RADIUS`."""
    corners = 8
    reach = DISC_RADIUS / math.cos(math.pi / corners)
    cx, cy = DISC_CENTRE
    # Clockwise, the outer-contour winding of TrueType.
    points = [
        (
            round(cx + reach * math.cos(-2 * math.pi * (i + 0.5) / corners)),
            round(cy + reach * math.sin(-2 * math.pi * (i + 0.5) / corners)),
        )
        for i in range(corners)
    ]
    pen = TTGlyphPen(None)
    pen.qCurveTo(*points, None)
    pen.closePath()
    return pen.glyph()


def build(path):
    builder = FontBuilder(UNITS_PER_EM, isTTF=True)
    builder.setupGlyphOrder([".notdef", "disc"])
    # Format 4 covers U+0020..U+00FF; format 13 (below) covers the rest.
    builder.setupCharacterMap({code: "disc" for code in range(FIRST_CODE_POINT, 0x100)})
    builder.setupGlyf({".notdef": TTGlyphPen(None).glyph(), "disc": disc()})
    builder.setupHorizontalMetrics({".notdef": (ADVANCE, 0), "disc": (ADVANCE, 0)})
    builder.setupHorizontalHeader(ascent=800, descent=-200)
    builder.setupNameTable(
        {"familyName": "mbv Password Dots", "styleName": "Regular"}
    )
    builder.setupOS2(
        sTypoAscender=800,
        sTypoDescender=-200,
        usWinAscent=800,
        usWinDescent=200,
        sxHeight=500,
        sCapHeight=700,
    )
    builder.setupPost()

    # Format 13 maps a whole range to one glyph: one group `(first, last,
    # glyph)` is the whole subtable, written as the table's raw bytes because
    # fontTools builds a compiled table from a code-by-code dict otherwise.
    disc_gid = builder.font.getGlyphID("disc")
    group = struct.pack(">LLL", FIRST_CODE_POINT, LAST_CODE_POINT, disc_gid)
    wide = cmap_format_13(13)
    wide.platformID, wide.platEncID, wide.language = 3, 10, 0
    wide.reserved, wide.length, wide.nGroups = 0, 16 + len(group), 1
    wide.data = group
    wide.cmap = {}
    builder.font["cmap"].tables.append(wide)
    builder.font.flavor = "woff2"
    builder.save(path)


if __name__ == "__main__":
    build(pathlib.Path(__file__).with_name("mbv-password-dots.woff2"))
