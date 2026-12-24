#!/usr/bin/env python3
"""Rebuilds the bundled font subsets. Needs fontTools (4.58 was used).

    python -I assets/subset-fonts.py INTER_DIR PHOSPHOR_TTF

INTER_DIR holds the static Inter-Regular.ttf and Inter-SemiBold.ttf of the official
Inter release (4.1), PHOSPHOR_TTF is the Regular TTF of @phosphor-icons/web (2.1.2).
The icon code points are read from src/ui/icons.rs; add the constant there first.
The files are written next to this script.

Inter is changed in three ways. Its TrueType hinting is removed: at 13 pixels it makes
the letters a pixel taller at the same width, so they look condensed. The other two
are there because egui cannot switch on OpenType features: digits and the signs inside times and values use the glyphs of the `tnum` feature,
and those glyphs are not kerned, so that values do not jump while they change.
"""

import re
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

ASSETS = Path(__file__).resolve().parent
ICONS = ASSETS.parent / "src" / "ui" / "icons.rs"

# Latin, Latin Extended-A, punctuation and the few signs beyond them.
INTER_UNICODES = [
    *range(0x0020, 0x007F),
    *range(0x00A0, 0x0180),
    *range(0x0218, 0x021C),
    *range(0x2000, 0x2070),
    0x20AC, 0x2116, 0x2122, *range(0x2190, 0x2194), 0x2212,
]
TABULAR = "0123456789:.,+\u2212"
# No `calt` and no `liga`: they swap glyphs next to digits and change widths.
LAYOUT_FEATURES = ["ccmp", "locl", "kern", "mark", "mkmk"]


def tnum_mapping(font):
    """Glyph name -> tabular glyph name, from the `tnum` feature."""
    gsub = font["GSUB"].table
    mapping = {}
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag != "tnum":
            continue
        for index in record.Feature.LookupListIndex:
            lookup = gsub.LookupList.Lookup[index]
            for sub in lookup.SubTable:
                sub = sub.ExtSubTable if lookup.LookupType == 7 else sub
                mapping.update(getattr(sub, "mapping", {}))
    return mapping


def use_tabular_digits(font):
    mapping = tnum_mapping(font)
    for table in font["cmap"].tables:
        if not table.isUnicode():
            continue
        for char in TABULAR:
            name = table.cmap.get(ord(char))
            # Tables can share one dict: then the name is already the tabular one.
            if name in mapping:
                table.cmap[ord(char)] = mapping[name]


def drop_kerning(font, glyphs):
    """Removes every pair adjustment in which one of `glyphs` takes part."""
    if "GPOS" not in font:
        return
    for lookup in font["GPOS"].table.LookupList.Lookup:
        for sub in lookup.SubTable:
            kind = lookup.LookupType
            if kind == 9:
                kind, sub = sub.ExtensionLookupType, sub.ExtSubTable
            if kind != 2:
                continue
            first = sub.Coverage.glyphs
            if sub.Format == 1:
                for pairs in sub.PairSet:
                    pairs.PairValueRecord = [r for r in pairs.PairValueRecord if r.SecondGlyph not in glyphs]
                    pairs.PairValueCount = len(pairs.PairValueRecord)
                kept = [(g, p) for g, p in zip(first, sub.PairSet) if g not in glyphs]
                sub.Coverage.glyphs = [g for g, _ in kept]
                sub.PairSet = [p for _, p in kept]
                sub.PairSetCount = len(kept)
            else:
                sub.Coverage.glyphs = [g for g in first if g not in glyphs]
                # As second glyph they fall into class 0, the class without a value.
                for name in glyphs:
                    sub.ClassDef2.classDefs.pop(name, None)
                for row in sub.Class1Record:
                    value = row.Class2Record[0]
                    for record in (value.Value1, getattr(value, "Value2", None)):
                        assert record is None or not getattr(record, "XAdvance", 0), "class 0 is kerned"


def options():
    opts = subset.Options()
    opts.name_IDs = ["*"]
    opts.name_languages = ["*"]
    opts.recalc_timestamp = False
    opts.notdef_outline = True
    return opts


def write(font, unicodes, opts, out):
    subsetter = subset.Subsetter(opts)
    subsetter.populate(unicodes=unicodes)
    subsetter.subset(font)
    font.save(out)


def inter(source, out):
    font = TTFont(source, recalcTimestamp=False)
    use_tabular_digits(font)
    opts = options()
    opts.layout_features = LAYOUT_FEATURES
    opts.hinting = False
    write(font, INTER_UNICODES, opts, out)
    font = TTFont(out, recalcTimestamp=False)
    cmap = font.getBestCmap()
    drop_kerning(font, {cmap[ord(c)] for c in TABULAR})
    font.save(out)


def phosphor(source, out):
    codes = [int(c, 16) for c in re.findall(r"\\u\{([0-9A-Fa-f]+)\}", ICONS.read_text(encoding="utf-8"))]
    font = TTFont(source, recalcTimestamp=False)
    missing = [hex(c) for c in codes if c not in font.getBestCmap()]
    assert not missing, f"not in the Phosphor font: {missing}"
    opts = options()
    opts.layout_features = []
    write(font, codes, opts, out)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    inter_dir, phosphor_ttf = Path(sys.argv[1]), Path(sys.argv[2])
    inter(inter_dir / "Inter-Regular.ttf", ASSETS / "inter-regular.ttf")
    inter(inter_dir / "Inter-SemiBold.ttf", ASSETS / "inter-semibold.ttf")
    phosphor(phosphor_ttf, ASSETS / "phosphor-subset.ttf")


if __name__ == "__main__":
    main()
