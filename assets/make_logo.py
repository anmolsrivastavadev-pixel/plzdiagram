"""Generate the pixel-art 'plz diagram' logos as crisp SVGs.

Usage: python3 assets/make_logo.py assets/
Writes logo.svg (wide) and logo-square.svg into the given folder.
"""
import os
import sys

# 9-row glyphs: rows 0-1 ascender, 2-6 x-height, 7-8 descender
G = {
    "p": ["", "", "####.", "#...#", "#...#", "#...#", "####.", "#....", "#...."],
    "l": ["##.", ".#.", ".#.", ".#.", ".#.", ".#.", "###"],
    "z": ["", "", "#####", "...#.", "..#..", ".#...", "#####"],
    "d": ["....#", "....#", ".####", "#...#", "#...#", "#...#", ".####"],
    "i": [".#.", "...", "##.", ".#.", ".#.", ".#.", "###"],
    "a": ["", "", ".###.", "....#", ".####", "#...#", ".####"],
    "g": ["", "", ".####", "#...#", "#...#", "#...#", ".####", "....#", "####."],
    "r": ["", "", "#.##.", "##..#", "#....", "#....", "#...."],
    "m": ["", "", "##.#.", "#.#.#", "#.#.#", "#.#.#", "#...#"],
    " ": ["..."],
}
# one color per font row, so every line gets the full fade whatever its size
FILL = ["#fff3b0", "#ffd23f", "#ffa62b", "#ff7b54", "#ff4f79",
        "#e83f9a", "#c13bc4", "#9d3fe0", "#7c4dff"]
INK, SHADOW, BG = "#0d0221", "#2b1257", "#1a0b3b"


def line(text, s):
    """Fill pixels of one text line at scale s, as {(x, y): font_row}."""
    px, x = {}, 0
    for ch in text:
        rows = G[ch]
        for fy, row in enumerate(rows):
            for fx, c in enumerate(row):
                if c == "#":
                    for dx in range(s):
                        for dy in range(s):
                            px[((x + fx) * s + dx, fy * s + dy)] = fy
        x += max(len(r) for r in rows) + 1
    return px


def compose(lines, gap, square=False, pad=4):
    """Stack (text, scale) lines, each centered, and center the block in the canvas."""
    width = lambda p: max(x for x, _ in p) + 1
    rows = [line(t, s) for t, s in lines]
    block_w = max(width(r) for r in rows)
    fill, y = {}, 0
    for r in rows:
        ox = (block_w - width(r)) // 2
        fill.update({(x + ox, yy + y): fy for (x, yy), fy in r.items()})
        y += max(yy for _, yy in r) + 1 + gap
    outline = {(x + dx, y + dy) for x, y in fill for dx in (-1, 0, 1) for dy in (-1, 0, 1)} - fill.keys()
    shadow = {(x + 2, y + 2) for x, y in fill.keys() | outline} - fill.keys() - outline
    # center the letters (fill + outline); the shadow hangs into the padding
    x0, x1 = min(x for x, _ in outline), max(x for x, _ in outline)
    y0, y1 = min(y for _, y in outline), max(y for _, y in outline)
    w, h = x1 - x0 + 1 + 2 * pad, y1 - y0 + 1 + 2 * pad
    if square:
        w = h = max(w, h)
    ox, oy = (w - (x1 - x0 + 1)) // 2 - x0, (h - (y1 - y0 + 1)) // 2 - y0
    assert max(x for x, _ in shadow) + ox < w and max(y for _, y in shadow) + oy < h, "shadow clipped"
    mv = lambda pts: {(x + ox, y + oy) for x, y in pts}
    colored = {(x + ox, y + oy): FILL[fy] for (x, y), fy in fill.items()}
    return w, h, [(mv(shadow), SHADOW), (mv(outline), INK)] + [
        ({p for p, c in colored.items() if c == col}, col) for col in FILL]


def svg(w, h, layers, scale=8):
    out = []
    for pixels, color in layers:
        d = []  # each horizontal run of pixels becomes one subpath
        for y in sorted({y for _, y in pixels}):
            xs = sorted(x for x, yy in pixels if yy == y)
            start = prev = xs[0]
            for x in xs[1:] + [None]:
                if x != prev + 1:
                    d.append(f"M{start} {y}h{prev - start + 1}v1H{start}z")
                    start = x
                prev = x
        if d:
            out.append(f'<path fill="{color}" d="{"".join(d)}"/>')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w * scale}" '
            f'height="{h * scale}" shape-rendering="crispEdges"><title>plz diagram</title>'
            f'<rect width="{w}" height="{h}" fill="{BG}"/>{"".join(out)}</svg>\n')


if __name__ == "__main__":
    folder = sys.argv[1]
    for name, args in {
        "logo.svg": dict(lines=[("plz diagram", 2)], gap=0),
        "logo-square.svg": dict(lines=[("plz", 4), ("diagram", 2)], gap=4, square=True, pad=10),
    }.items():
        w, h, layers = compose(**args)
        open(os.path.join(folder, name), "w").write(svg(w, h, layers, scale=8))
        print(f"{name}: {w}x{h} pixels")
