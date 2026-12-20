#!/usr/bin/env python3
"""Build crates/pdf-core/assets/fonts/Palim*.ttf — the fonts for new text.

Liberation Sans / Serif (metric-compatible with Arial / Times New Roman, SIL OFL 1.1),
regular and bold, cut down to Latin, Greek, Cyrillic and common punctuation/symbols,
without hinting or layout tables (the PDF writer doesn't shape text). ~55 KB each.

"Liberation" is a Reserved Font Name, so the modified fonts must be renamed:
Palim Sans / Palim Serif. The license travels with them (assets/fonts/OFL.txt).

Usage: pip install fonttools && python3 scripts/gen_fallback_font.py [liberation font dir]
       (default: /usr/share/fonts/truetype/liberation, Liberation 2.1.5)
"""
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

SOURCE_DIR = Path(sys.argv[1] if len(sys.argv) > 1 else "/usr/share/fonts/truetype/liberation")
OUT_DIR = Path(__file__).resolve().parents[1] / "crates/pdf-core/assets/fonts"

# (source file, new family, style, PostScript name)
FONTS = [
    ("LiberationSans-Regular.ttf", "Palim Sans", "Regular", "PalimSans"),
    ("LiberationSans-Bold.ttf", "Palim Sans", "Bold", "PalimSans-Bold"),
    ("LiberationSerif-Regular.ttf", "Palim Serif", "Regular", "PalimSerif"),
    ("LiberationSerif-Bold.ttf", "Palim Serif", "Bold", "PalimSerif-Bold"),
]

UNICODES = (
    "U+0020-007E,U+00A0-024F,"  # Latin, Latin-1, Latin Extended-A/B
    "U+0370-03FF,U+0400-045F,U+0490-0491,"  # Greek, Cyrillic (incl. Ukrainian Ґ)
    "U+2010-2027,U+2030-203A,U+2044,"  # dashes, quotes, bullets, ellipsis, per mille
    "U+20AC,U+20B4,U+20BD,U+2116,U+2122,"  # € ₴ ₽ № ™
    "U+2190-2195,U+2212,U+2219,U+221E,U+2248,U+2260,U+2264,U+2265,U+25A0,U+25CF,U+FB01-FB02"
)

for source, family, style, ps_name in FONTS:
    options = subset.Options()
    options.hinting = False
    options.layout_features = []
    options.drop_tables += ["DSIG", "GSUB", "GPOS", "GDEF", "kern", "gasp", "FFTM"]
    options.name_IDs = ["*"]
    options.name_languages = ["*"]
    options.notdef_outline = True

    font = TTFont(SOURCE_DIR / source)
    original = font["name"].getDebugName(4)
    version = font["name"].getDebugName(5)
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=subset.parse_unicodes(UNICODES))
    subsetter.subset(font)

    renamed = {
        1: family,
        2: style,
        3: f"{family} {style} (derived from {original}, {version})",
        4: f"{family} {style}" if style != "Regular" else family,
        6: ps_name,
        16: family,
        17: style,
    }
    name = font["name"]
    name.names = [r for r in name.names if r.platformID == 3]
    for record in name.names:
        if record.nameID in renamed:
            record.string = renamed[record.nameID]

    out = OUT_DIR / f"{ps_name if '-' in ps_name else ps_name + '-Regular'}.ttf"
    font.save(out)
    print(f"wrote {out.name} ({out.stat().st_size} bytes, {len(font.getGlyphOrder())} glyphs)")
