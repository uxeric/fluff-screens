#!/usr/bin/env python3
"""Rasterize a fluff frame dump with the user's monospace font.

    FLUFF_LOOK=/tmp/fluff-look cargo test --lib look_frames -- --ignored --exact
    python3 tools/look.py /tmp/fluff-look
"""

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

FONT = "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf"
SIZE = 22


def rgb(value, fallback):
    if isinstance(value, list) and len(value) == 3:
        return tuple(value)
    return fallback


def raster(path: Path, font: ImageFont.FreeTypeFont, cell_w: int, cell_h: int) -> Image.Image:
    frame = json.loads(path.read_text())
    image = Image.new("RGB", (frame["width"] * cell_w, frame["height"] * cell_h), (8, 0, 0))
    draw = ImageDraw.Draw(image)
    for cell in frame["cells"]:
        x = cell["x"] * cell_w
        y = cell["y"] * cell_h
        background = rgb(cell["bg"], None)
        if background is not None:
            draw.rectangle((x, y, x + cell_w, y + cell_h), fill=background)
        foreground = rgb(cell["fg"], (255, 40, 32))
        draw.text((x, y), cell["s"], font=font, fill=foreground)
    return image


def main() -> None:
    source = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/fluff-look")
    font = ImageFont.truetype(FONT, SIZE)
    ascent, descent = font.getmetrics()
    cell_h = ascent + descent
    cell_w = max(1, round(font.getlength("█")))
    for path in sorted(source.glob("*.json")):
        image = raster(path, font, cell_w, cell_h)
        out = path.with_suffix(".png")
        image.save(out)
        print(out)


if __name__ == "__main__":
    main()
