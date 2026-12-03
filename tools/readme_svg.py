#!/usr/bin/env python3
"""Build the README's animated hero from fluff frame dumps.

    FLUFF_LOOK=/tmp/fluff-hero FLUFF_LOOK_SIZE=110x32 \\
        FLUFF_LOOK_TICKS=0,105,3152 cargo test --lib look_frames -- --ignored
    python3 tools/readme_svg.py /tmp/fluff-hero assets/readme/hero.svg

The first frame is the resting skull, the second a glitch beam, the third the
jump scare. The skull rests, the beam flickers, and every few seconds the scare
flashes. With reduced motion only the resting skull shows.
"""

import json
import sys
from pathlib import Path

PIXEL = 8  # one half-block pixel, in SVG units
PAD = 24
BACKGROUND = "#0b0101"


def pixels(path: Path):
    """Yield (x, y, colour) for every lit half-block pixel in a frame dump."""
    frame = json.loads(path.read_text())
    for cell in frame["cells"]:
        x, y = cell["x"], cell["y"] * 2
        fg, bg = cell["fg"], cell["bg"]
        if cell["s"] == "▀":
            if fg:
                yield x, y, tuple(fg)
            if bg:
                yield x, y + 1, tuple(bg)
        elif cell["s"] == "▄" and fg:
            yield x, y + 1, tuple(fg)


def size(path: Path):
    frame = json.loads(path.read_text())
    return frame["width"], frame["height"] * 2


def runs(path: Path):
    """Horizontal runs of one colour, so a scanline is one rect, not dozens."""
    rows = {}
    for x, y, colour in pixels(path):
        # Quantise a little so neighbouring pixels share a run.
        colour = tuple(min(255, (c + 4) // 8 * 8) for c in colour)
        rows.setdefault(y, {})[x] = colour
    out = []
    for y, row in sorted(rows.items()):
        start = None
        for x in range(min(row), max(row) + 2):
            colour = row.get(x)
            if start is not None and colour != run_colour:
                out.append((start, y, x - start, run_colour))
                start = None
            if colour is not None and start is None:
                start, run_colour = x, colour
    return out


def group(path: Path, name: str) -> str:
    rects = "".join(
        f'<rect x="{x * PIXEL}" y="{y * PIXEL}" width="{w * PIXEL}" height="{PIXEL}" '
        f'fill="#{r:02x}{g:02x}{b:02x}"/>'
        for x, y, w, (r, g, b) in runs(path)
    )
    return f'<g class="{name}">{rects}</g>'


def main() -> None:
    source = Path(sys.argv[1])
    out = Path(sys.argv[2])
    frames = sorted(source.glob("*.json"))
    if len(frames) != 3:
        sys.exit("expected three frame dumps: rest, glitch, scare")
    rest, glitch, scare = frames
    wide, high = size(rest)
    width, height = wide * PIXEL + PAD * 2, high * PIXEL + PAD * 2
    # A 9 second loop: a beam flickers at 2.2s, the scare lands at 6s and holds a
    # quarter of a second. Each is one flash, never a strobe.
    style = (
        ".glitch,.scare{opacity:0}"
        ".glitch{animation:glitch 9s steps(1) infinite}"
        ".scare{animation:scare 9s steps(1) infinite}"
        "@keyframes glitch{0%{opacity:0}24.4%{opacity:1}25.6%{opacity:0}26.7%{opacity:1}27.4%{opacity:0}}"
        "@keyframes scare{0%{opacity:0}66.7%{opacity:1}69.5%{opacity:0}}"
        "@media (prefers-reduced-motion:reduce){.glitch,.scare{animation:none;opacity:0}}"
    )
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}" role="img" '
        f'aria-label="fluff playing the skull: a red scanline hologram with three glowing eyes '
        f'and long drips. A glitch beam flickers across it, then it lunges over a red flood.">'
        f"<style>{style}</style>"
        f'<rect width="{width}" height="{height}" rx="14" fill="{BACKGROUND}"/>'
        f'<g transform="translate({PAD} {PAD})" shape-rendering="crispEdges">'
        f'{group(rest, "rest")}{group(glitch, "glitch")}{group(scare, "scare")}'
        f"</g></svg>\n"
    )
    out.write_text(svg)
    print(f"{out} {len(svg) // 1024} KiB")


if __name__ == "__main__":
    main()
