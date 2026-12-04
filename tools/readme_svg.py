#!/usr/bin/env python3
"""Build the README's animated hero from fluff frame dumps.

    FLUFF_LOOK=/tmp/fluff-hero FLUFF_LOOK_SCREEN=store FLUFF_LOOK_SIZE=110x32 \\
        FLUFF_LOOK_TICKS=400,700,1000,1300 cargo test --lib look_frames -- --ignored
    python3 tools/readme_svg.py /tmp/fluff-hero assets/readme/hero.svg

The frames play in order, each held a few seconds: the store with a beam
reading a tile's barcode, the dialog asking the customer to confirm, the
retina scan, and the account confirmed. With reduced motion only the first
shows.

Cells are drawn as shapes, not font glyphs, wherever a font could let them
down: backgrounds, block elements, box-drawing lines and braille dots. Only
letters, digits and punctuation are text, each run stretched to its cells so
any monospace face lines up.
"""

import json
import sys
from pathlib import Path

CELL_W, CELL_H = 8, 16  # one terminal cell, in SVG units
PAD = 24
BACKGROUND = "#030a10"
FONT = "font-family=\"'JetBrains Mono',ui-monospace,Menlo,Consolas,monospace\" font-size=\"13\""
LINE = 1.25  # box-drawing stroke
# How long each frame holds, in seconds.
HOLDS = [3.5, 2.5, 3.5, 2.5]
LABEL = (
    "fluff playing the store: a cyan storefront terminal with category tiles of "
    "barcodes. A beam reads one tile, a dialog grows out of it asking the customer "
    "to confirm their account, scans their retina, and confirms it."
)

# Block elements as (x0, y0, x1, y1) fractions of a cell.
BLOCKS = {
    "█": [(0, 0, 1, 1)],
    "▀": [(0, 0, 1, 0.5)],
    "▄": [(0, 0.5, 1, 1)],
    "▌": [(0, 0, 0.5, 1)],
    "▐": [(0.5, 0, 1, 1)],
    "▊": [(0, 0, 0.75, 1)],
    "▍": [(0, 0, 0.375, 1)],
    "▎": [(0, 0, 0.25, 1)],
    "▏": [(0, 0, 0.125, 1)],
    "▁": [(0, 0.875, 1, 1)],
    "▔": [(0, 0, 1, 0.125)],
}
# Box drawing as the arms reaching out from the cell's centre.
ARMS = {
    "─": "lr",
    "│": "ud",
    "┌": "rd",
    "┐": "ld",
    "└": "ru",
    "┘": "lu",
    "├": "udr",
    "┤": "udl",
    "┬": "lrd",
    "┴": "lru",
    "┼": "lrud",
}


def hex_colour(rgb) -> str:
    return "#{:02x}{:02x}{:02x}".format(*rgb)


def arm_rects(arms: str):
    cx, cy, half = CELL_W / 2, CELL_H / 2, LINE / 2
    for arm in arms:
        if arm == "l":
            yield (0, cy - half, cx + half, cy + half)
        elif arm == "r":
            yield (cx - half, cy - half, CELL_W, cy + half)
        elif arm == "u":
            yield (cx - half, 0, cx + half, cy + half)
        elif arm == "d":
            yield (cx - half, cy - half, cx + half, CELL_H)


def braille_rects(symbol: str):
    bits = ord(symbol) - 0x2800
    # Dot k of the pattern: column, row.
    spots = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)]
    size = 1.6
    for k, (col, row) in enumerate(spots):
        if bits >> k & 1:
            x = CELL_W * (0.3 + 0.4 * col) - size / 2
            y = CELL_H * (0.125 + 0.25 * row) - size / 2
            yield (x, y, x + size, y + size)


def merge(rects):
    """Neighbouring rects of one colour and height become one."""
    merged = []
    for rect in sorted(rects, key=lambda r: (r[1], r[3], r[4], r[0])):
        last = merged[-1] if merged else None
        if last and (last[1], last[3], last[4]) == (rect[1], rect[3], rect[4]) and abs(last[2] - rect[0]) < 1e-6:
            merged[-1] = (last[0], last[1], rect[2], last[3], last[4])
        else:
            merged.append(rect)
    return merged


def frame_svg(path: Path, name: str) -> str:
    frame = json.loads(path.read_text())
    fills = []  # backgrounds, drawn first: (x0, y0, x1, y1, colour) in SVG units
    rects = []  # everything drawn as shapes over them
    lines = []
    texts = {}  # row -> [(column, symbol, colour)]
    for cell in frame["cells"]:
        x, y, symbol = cell["x"], cell["y"], cell["s"]
        ox, oy = x * CELL_W, y * CELL_H
        fg = tuple(cell["fg"]) if cell["fg"] else None
        if cell["bg"]:
            fills.append((ox, oy, ox + CELL_W, oy + CELL_H, tuple(cell["bg"])))
        if symbol == " " or fg is None:
            continue
        shapes = None
        if symbol in BLOCKS:
            shapes = [(a * CELL_W, b * CELL_H, c * CELL_W, d * CELL_H) for a, b, c, d in BLOCKS[symbol]]
        elif symbol in ARMS:
            shapes = list(arm_rects(ARMS[symbol]))
        elif 0x2800 < ord(symbol[0]) <= 0x28FF:
            shapes = list(braille_rects(symbol))
        elif symbol == "╱":
            lines.append((ox, oy + CELL_H, ox + CELL_W, oy, fg))
            continue
        if shapes is not None:
            rects.extend((ox + a, oy + b, ox + c, oy + d, fg) for a, b, c, d in shapes)
        else:
            texts.setdefault(y, []).append((x, symbol, fg))
    out = [f'<g class="{name}">']
    for x0, y0, x1, y1, colour in merge(fills) + merge(rects):
        out.append(
            f'<rect x="{x0:g}" y="{y0:g}" width="{x1 - x0:g}" height="{y1 - y0:g}" fill="{hex_colour(colour)}"/>'
        )
    for x0, y0, x1, y1, colour in lines:
        out.append(
            f'<line x1="{x0}" y1="{y0}" x2="{x1}" y2="{y1}" stroke="{hex_colour(colour)}" stroke-width="{LINE}"/>'
        )
    # Text in runs of one colour, each stretched across exactly its cells.
    for y, cells in sorted(texts.items()):
        cells.sort()
        run = []
        for cell in cells + [(None, None, None)]:
            if run and (cell[0] != run[-1][0] + 1 or cell[2] != run[0][2]):
                start, colour = run[0][0], run[0][2]
                body = "".join(symbol for _, symbol, _ in run)
                body = body.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
                out.append(
                    f'<text x="{start * CELL_W}" y="{y * CELL_H + 12}" textLength="{len(run) * CELL_W}" '
                    f'lengthAdjust="spacingAndGlyphs" fill="{hex_colour(colour)}">{body}</text>'
                )
                run = []
            if cell[0] is not None:
                run.append(cell)
    out.append("</g>")
    return "".join(out)


def main() -> None:
    source = Path(sys.argv[1])
    out = Path(sys.argv[2])
    frames = sorted(source.glob("*.json"))
    if len(frames) != len(HOLDS):
        sys.exit(f"expected {len(HOLDS)} frame dumps, found {len(frames)}")
    first = json.loads(frames[0].read_text())
    width = first["width"] * CELL_W + PAD * 2
    height = first["height"] * CELL_H + PAD * 2
    # Each frame shows for its hold, then hands over: hard cuts, no strobing.
    total = sum(HOLDS)
    style = [f".f0,.f1,.f2,.f3{{opacity:0;animation:{total:g}s steps(1) infinite}}"]
    elapsed = 0.0
    for k, hold in enumerate(HOLDS):
        start = elapsed / total * 100
        end = (elapsed + hold) / total * 100
        keys = f"0%{{opacity:{1 if k == 0 else 0}}}"
        if k > 0:
            keys += f"{start:.1f}%{{opacity:1}}"
        if k < len(HOLDS) - 1:
            keys += f"{end:.1f}%{{opacity:0}}"
        keys += "100%{opacity:0}"
        style.append(f".f{k}{{animation-name:f{k}}}@keyframes f{k}{{{keys}}}")
        elapsed += hold
    style.append("@media (prefers-reduced-motion:reduce){.f1,.f2,.f3{animation:none;opacity:0}.f0{animation:none;opacity:1}}")
    groups = "".join(frame_svg(path, f"f{k}") for k, path in enumerate(frames))
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}" role="img" aria-label="{LABEL}">'
        f"<style>{''.join(style)}</style>"
        f'<rect width="{width}" height="{height}" rx="14" fill="{BACKGROUND}"/>'
        f'<g transform="translate({PAD} {PAD})" {FONT} shape-rendering="crispEdges">'
        f"{groups}</g></svg>\n"
    )
    out.write_text(svg)
    print(f"{out} {len(svg) // 1024} KiB")


if __name__ == "__main__":
    main()
