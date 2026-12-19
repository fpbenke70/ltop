#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 ltop contributors
"""Turn one frame of `ltop --snapshot WxH` into an SVG picture.

    ltop --demo --snapshot 120x36 > frame.ansi
    python3 tools/ansi2svg.py frame.ansi docs/screenshots/ltop.svg

Understands what ltop writes: SGR colours (truecolor and 256), bold, cursor
positioning (f/H) and moves (A/B/C/D), clear screen. Every run of cells with
the same colours becomes one <text> with a fixed textLength, so braille and
box drawing characters keep the grid even when a font sets them wider.
"""
import re
import sys
from html import escape

FONT_SIZE = 14
CELL_W = 8.4
CELL_H = 17
DEFAULT_FG = (204, 204, 204)
DEFAULT_BG = (12, 12, 12)
FONT = "ui-monospace, 'DejaVu Sans Mono', 'Cascadia Mono', Menlo, Consolas, monospace"

VERTICAL = "│┃║"

CSI = re.compile(r"\x1b\[([?0-9;]*)([A-Za-z])")


def color256(n):
    if n < 16:
        base = [(0, 0, 0), (205, 0, 0), (0, 205, 0), (205, 205, 0), (0, 0, 238), (205, 0, 205),
                (0, 205, 205), (229, 229, 229), (127, 127, 127), (255, 0, 0), (0, 255, 0),
                (255, 255, 0), (92, 92, 255), (255, 0, 255), (0, 255, 255), (255, 255, 255)]
        return base[n]
    if n < 232:
        n -= 16
        steps = [0, 95, 135, 175, 215, 255]
        return (steps[n // 36], steps[(n // 6) % 6], steps[n % 6])
    v = 8 + 10 * (n - 232)
    return (v, v, v)


def render(data, width, height):
    """Play the escape sequences onto a grid of [char, fg, bg, bold] cells."""
    grid = [[[" ", None, None, False] for _ in range(width)] for _ in range(height)]
    row = col = 0
    fg = bg = None
    bold = False
    pos = 0
    while pos < len(data):
        m = CSI.match(data, pos)
        if m:
            params, final = m.group(1), m.group(2)
            pos = m.end()
            if params.startswith("?"):
                continue
            nums = [int(p) if p else 0 for p in params.split(";")] if params else []
            if final == "m":
                nums = nums or [0]
                i = 0
                while i < len(nums):
                    n = nums[i]
                    if n == 0:
                        fg = bg = None
                        bold = False
                    elif n == 1:
                        bold = True
                    elif n == 22:
                        bold = False
                    elif n == 39:
                        fg = None
                    elif n == 49:
                        bg = None
                    elif n in (38, 48) and i + 1 < len(nums):
                        if nums[i + 1] == 2 and i + 4 < len(nums):
                            c = tuple(nums[i + 2:i + 5])
                            i += 4
                        elif nums[i + 1] == 5 and i + 2 < len(nums):
                            c = color256(nums[i + 2])
                            i += 2
                        else:
                            c = None
                        if n == 38:
                            fg = c
                        else:
                            bg = c
                    elif 30 <= n <= 37:
                        fg = color256(n - 30)
                    elif 90 <= n <= 97:
                        fg = color256(n - 90 + 8)
                    elif 40 <= n <= 47:
                        bg = color256(n - 40)
                    i += 1
            elif final in "fH":
                row = (nums[0] if nums else 1) - 1
                col = (nums[1] if len(nums) > 1 else 1) - 1
            elif final in "ABCD":
                n = (nums[0] if nums else 1) or 1
                if final == "A":
                    row -= n
                elif final == "B":
                    row += n
                elif final == "C":
                    col += n
                else:
                    col -= n
            elif final == "J":
                grid = [[[" ", None, None, False] for _ in range(width)] for _ in range(height)]
            continue
        ch = data[pos]
        pos += 1
        if ch == "\n":
            row += 1
            col = 0
        elif ch == "\r":
            col = 0
        elif ch == "\x1b" or ord(ch) < 32:
            continue
        else:
            if 0 <= row < height and 0 <= col < width:
                grid[row][col] = [ch, fg, bg, bold]
            col += 1
    return grid


def hexc(c):
    return "#%02x%02x%02x" % c


def to_svg(grid, title):
    height, width = len(grid), len(grid[0])
    w, h = width * CELL_W, height * CELL_H
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0f}" height="{h:.0f}" '
        f'viewBox="0 0 {w:.1f} {h:.1f}" role="img" aria-label="{escape(title)}">',
        f"<title>{escape(title)}</title>",
        f'<rect width="100%" height="100%" fill="{hexc(DEFAULT_BG)}"/>',
        f'<g font-family="{escape(FONT)}" font-size="{FONT_SIZE}">',
    ]
    for y, cells in enumerate(grid):
        # backgrounds
        x = 0
        while x < width:
            bg = cells[x][2]
            end = x
            while end < width and cells[end][2] == bg:
                end += 1
            if bg is not None and bg != DEFAULT_BG:
                out.append(f'<rect x="{x * CELL_W:.1f}" y="{y * CELL_H}" '
                           f'width="{(end - x) * CELL_W:.1f}" height="{CELL_H}" fill="{hexc(bg)}"/>')
            x = end
        # text runs with the same colour and weight
        x = 0
        base = y * CELL_H + CELL_H * 0.78
        while x < width:
            key = (cells[x][1], cells[x][3])
            end = x
            while end < width and (cells[end][1], cells[end][3]) == key:
                end += 1
            fg = key[0] or DEFAULT_FG
            # vertical box lines as rectangles over the full cell height, so
            # borders stay closed whatever height the font gives the glyph
            for i in range(x, end):
                if cells[i][0] in VERTICAL:
                    lw = 2.5 if cells[i][0] in "┃║" else 1.5
                    cx = round((i + 0.5) * CELL_W)
                    out.append(f'<rect x="{cx - lw / 2:.2f}" y="{y * CELL_H}" '
                               f'width="{lw}" height="{CELL_H}" fill="{hexc(fg)}"/>')
            text = "".join(" " if c[0] in VERTICAL else c[0] for c in cells[x:end])
            weight = ' font-weight="bold"' if key[1] else ""
            # one element per word: renderers collapse runs of spaces inside a text
            for m in re.finditer(r"[^ ]+", text):
                body = m.group(0)
                out.append(f'<text x="{(x + m.start()) * CELL_W:.1f}" y="{base:.1f}" fill="{hexc(fg)}"{weight} '
                           f'textLength="{len(body) * CELL_W:.1f}" lengthAdjust="spacingAndGlyphs">'
                           f"{escape(body, quote=False)}</text>")
            x = end
    out.append("</g></svg>")
    return "\n".join(out) + "\n"


def main(argv):
    if len(argv) < 3:
        sys.exit("usage: ansi2svg.py FRAME.ansi OUT.svg [WIDTHxHEIGHT] [TITLE]")
    data = open(argv[1], encoding="utf-8").read()
    if len(argv) > 3:
        width, height = (int(v) for v in argv[3].split("x"))
    else:
        # the frame ends with a cursor move to its last row; widest row from the moves
        rows = [int(r) for r, _ in re.findall(r"\x1b\[(\d+);(\d+)f", data)]
        cols = [int(c) for _, c in re.findall(r"\x1b\[(\d+);(\d+)f", data)]
        width, height = max(cols) + 1, max(rows)
    title = argv[4] if len(argv) > 4 else "ltop"
    grid = render(data, width, height)
    with open(argv[2], "w", encoding="utf-8", newline="\n") as f:
        f.write(to_svg(grid, title))


if __name__ == "__main__":
    main(sys.argv)
