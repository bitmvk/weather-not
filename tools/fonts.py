"""Cuts the app's fonts down to what it draws with them, which makes them about seven times smaller.

Usage: python3 tools/fonts.py <folder with the full fonts> assets/fonts

Needs fontTools. The full fonts are Archivo, Yellowtail, Nothing You Could Do, Just Me Again Down Here,
Gloria Hallelujah and Protest Revolution from https://github.com/google/fonts, and Bedstead with its
Condensed and Ultra Condensed widths from https://bjh21.me.uk/bedstead.
"""

import sys

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

SOURCE, OUT = sys.argv[1:3]
# What Barry writes: letters, numbers, and a few marks.
WRITTEN = [*range(0x20, 0x7F), *map(ord, "°−–—‘’“”…é")]
# Print also has the names of towns: every language that writes in Latin letters.
PRINTED = [*range(0x20, 0x7F), *range(0xA0, 0x370), *range(0x1E00, 0x1F00), *range(0x2000, 0x2070)]
PRINTED += [*map(ord, "€−≤≥≈×©®™ʻʼ"), *range(0x2190, 0x2200)]


def cut(name, letters, features=("kern", "liga", "mark", "mkmk", "ccmp", "locl", "calt"), family=None):
    font = TTFont(f"{SOURCE}/{name}")
    if "fvar" in font:
        # The app's print is always this wide, see `parts::style`, and never thinner than 400.
        font = instantiateVariableFont(font, {"wdth": 85, "wght": (400, 900)})
    options = Options()
    options.layout_features = list(features)
    # Phones draw text without these.
    options.hinting = False
    options.glyph_names = False
    options.name_IDs = [0, 1, 2, 3, 4, 6, 13, 14, 16, 17]
    options.notdef_outline = True
    options.drop_tables += ["DSIG", "STAT", "MVAR"]
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=letters)
    subsetter.subset(font)
    if family:
        # Widths of one family would be taken for the same letters.
        for record in [record for record in font["name"].names if record.nameID in (16, 17)]:
            font["name"].names.remove(record)
        font["name"].setName(family, 1, 3, 1, 0x409)
        font["OS/2"].usWidthClass = 5
    font.save(f"{OUT}/{name}")
    print(name, len(font.getGlyphOrder()), "glyphs")


cut("Archivo.ttf", PRINTED)
for name in ("Yellowtail", "NothingYouCouldDo", "JustMeAgainDownHere", "GloriaHallelujah", "ProtestRevolution"):
    cut(f"{name}.ttf", WRITTEN)
# Its accents are ready-made letters, so it needs no rules to put them together.
for width in ("", " Condensed", " Ultra Condensed"):
    family = f"Bedstead{width}"
    cut(f"{family.replace(' ', '')}.otf", PRINTED, features=(), family=family)
