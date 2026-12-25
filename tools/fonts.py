import argparse

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

GOOGLE_FONTS = "https://github.com/google/fonts"
BEDSTEAD_FONTS = "https://bjh21.me.uk/bedstead"
HANDWRITING = ("Yellowtail", "NothingYouCouldDo", "JustMeAgainDownHere", "GloriaHallelujah", "ProtestRevolution")
BEDSTEAD_WIDTHS = ("", " Condensed", " Ultra Condensed")

LETTERS_BARRY_WRITES = [*range(0x20, 0x7F), *map(ord, "°−–—‘’“”…é")]
LETTERS_OF_TOWNS_IN_LATIN_SCRIPT = [*range(0xA0, 0x370), *range(0x1E00, 0x1F00)]
PRINTED_SIGNS = [*range(0x2000, 0x2070), *map(ord, "€−≤≥≈×©®™ʻʼ"), *range(0x2190, 0x2200)]
PRINTED_LETTERS = [*range(0x20, 0x7F), *LETTERS_OF_TOWNS_IN_LATIN_SCRIPT, *PRINTED_SIGNS]

WIDTH_OF_PRINT = 85
WEIGHTS_OF_PRINT = (400, 900)
RULES_THAT_PUT_LETTERS_TOGETHER = ("kern", "liga", "mark", "mkmk", "ccmp", "locl", "calt")
ACCENTS_ARE_READY_MADE = ()

FAMILY_NAME = 1
TYPOGRAPHIC_FAMILY_AND_STYLE = (16, 17)
KEPT_NAMES = [0, FAMILY_NAME, 2, 3, 4, 6, 13, 14, *TYPOGRAPHIC_FAMILY_AND_STYLE]
WINDOWS_UNICODE_ENGLISH = (3, 1, 0x409)
MEDIUM_WIDTH_CLASS = 5


def options_without_what_phones_ignore(features):
    options = Options()
    options.layout_features = list(features)
    options.hinting = False
    options.glyph_names = False
    options.name_IDs = KEPT_NAMES
    options.notdef_outline = True
    options.drop_tables += ["DSIG", "STAT", "MVAR"]
    return options


def make_a_family_of_its_own(font, family):
    for record in [record for record in font["name"].names if record.nameID in TYPOGRAPHIC_FAMILY_AND_STYLE]:
        font["name"].names.remove(record)
    font["name"].setName(family, FAMILY_NAME, *WINDOWS_UNICODE_ENGLISH)
    font["OS/2"].usWidthClass = MEDIUM_WIDTH_CLASS


def cut(paths, name, letters, features=RULES_THAT_PUT_LETTERS_TOGETHER, family=None):
    font = TTFont(f"{paths.source}/{name}")
    if "fvar" in font:
        font = instantiateVariableFont(font, {"wdth": WIDTH_OF_PRINT, "wght": WEIGHTS_OF_PRINT})
    subsetter = Subsetter(options_without_what_phones_ignore(features))
    subsetter.populate(unicodes=letters)
    subsetter.subset(font)
    if family:
        make_a_family_of_its_own(font, family)
    font.save(f"{paths.out}/{name}")
    print(name, len(font.getGlyphOrder()), "glyphs")


def main():
    parser = argparse.ArgumentParser(
        description="Cuts the app's fonts down to what it draws with them, which makes them about seven times smaller."
    )
    fonts_and_where_from = f"Archivo, Jersey 10 and the handwriting from {GOOGLE_FONTS}, Bedstead from {BEDSTEAD_FONTS}"
    parser.add_argument("source", help=f"folder with the full fonts: {fonts_and_where_from}")
    parser.add_argument("out", help="assets/fonts")
    paths = parser.parse_args()
    cut(paths, "Archivo.ttf", PRINTED_LETTERS)
    cut(paths, "Jersey10.ttf", PRINTED_LETTERS)
    for name in HANDWRITING:
        cut(paths, f"{name}.ttf", LETTERS_BARRY_WRITES)
    for width in BEDSTEAD_WIDTHS:
        family = f"Bedstead{width}"
        cut(paths, f"{family.replace(' ', '')}.otf", PRINTED_LETTERS, ACCENTS_ARE_READY_MADE, family)


if __name__ == "__main__":
    main()
