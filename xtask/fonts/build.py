"""Build the embedded static fonts from the pinned variable sources

Run by `cargo xtask fonts build` through `uv run --with fonttools`:

    build.py <symbols.ttf> <roboto-flex.ttf> <out-dir>

Material Symbols Outlined is pinned at opsz 24, weight 400, grade 0, once unfilled and once
filled (family "Material Symbols Outlined Filled"), because GPUI selects fonts by family, weight
and style only and cannot set variation axes. Roboto Flex is pinned at its defaults except for
weight, one file per weight the type scale uses
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROBOTO_WEIGHTS = {400: "Regular", 500: "Medium", 700: "Bold"}


def rename(font, family, subfamily):
    full = f"{family} {subfamily}"
    ps = f"{family.replace(' ', '')}-{subfamily.replace(' ', '')}"
    names = font["name"]
    for rec in list(names.names):
        if rec.nameID in (16, 17, 21, 22, 25):
            names.removeNames(nameID=rec.nameID)
    for name_id, value in ((1, family), (2, subfamily), (3, ps), (4, full), (6, ps)):
        names.setName(value, name_id, 3, 1, 0x409)
        names.setName(value, name_id, 1, 0, 0)
    for table in ("STAT",):
        if table in font:
            del font[table]


def save(font, path):
    # Keep the head timestamps of the source so rebuilds are byte for byte reproducible
    font.recalcTimestamp = False
    font.save(path)
    print(f"wrote {path} ({path.stat().st_size} bytes)")


def main():
    symbols, flex, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    out.mkdir(parents=True, exist_ok=True)
    for fill, family, name in ((0, "Material Symbols Outlined", "MaterialSymbolsOutlined"),
                               (1, "Material Symbols Outlined Filled", "MaterialSymbolsOutlinedFilled")):
        font = instancer.instantiateVariableFont(TTFont(symbols), {"FILL": fill, "GRAD": 0, "opsz": 24, "wght": 400})
        rename(font, family, "Regular")
        font["OS/2"].usWeightClass = 400
        save(font, out / f"{name}.ttf")
    for weight, subfamily in ROBOTO_WEIGHTS.items():
        source = TTFont(flex)
        pins = {axis.axisTag: None for axis in source["fvar"].axes}
        pins["wght"] = weight
        font = instancer.instantiateVariableFont(source, pins)
        rename(font, "Roboto Flex", subfamily)
        font["OS/2"].usWeightClass = weight
        save(font, out / f"RobotoFlex-{subfamily}.ttf")


if __name__ == "__main__":
    main()
