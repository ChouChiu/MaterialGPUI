"""Build the gallery images from the pinned sources

Run by `cargo xtask art build` through `uv run --with pillow`:

    build.py <source-dir> <out-dir> <name>...

Each name picks its crop from its prefix: `memory-` is a 3:2 card at 960 by 640, `photo-` a
480 square grid tile and `cover-` a 640 square album cover, each center cropped. Sizes are the
largest the gallery draws at 2x. Output is lossy WebP, which GPUI decodes, written with fixed
settings so a rebuild with the pinned Pillow reproduces the same bytes
"""

import sys
from pathlib import Path

from PIL import Image

SIZES = {"memory": (960, 640), "photo": (480, 480), "cover": (640, 640)}


def crop(im, w, h):
    # Largest box of the target aspect ratio, centered
    scale = min(im.width / w, im.height / h)
    cw, ch = round(w * scale), round(h * scale)
    left, top = (im.width - cw) // 2, (im.height - ch) // 2
    return im.crop((left, top, left + cw, top + ch)).resize((w, h), Image.Resampling.LANCZOS)


def main():
    src, out, names = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.webp"):
        old.unlink()
    for name in names:
        w, h = SIZES[name.split("-", 1)[0]]
        with Image.open(src / name) as im:
            im = crop(im.convert("RGB"), w, h)
        im.save(out / f"{name}.webp", "WEBP", quality=80, method=6, exact=False)


if __name__ == "__main__":
    main()
