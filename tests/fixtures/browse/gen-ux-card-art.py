#!/usr/bin/env python3
"""Make logos/l2.png and put card title logos in the fake titles (UX-CARD-ART, REQ-UX-063, 064,
docs/design/UX-CARD-ART.md section 5).

l2.png is the "with a service badge" version: the letters of l0.png and a white square in the
top right corner (a made-up mark, not a real badge). Run: python3 -I tests/fixtures/browse/gen-ux-card-art.py

Disney+ fake (`title_logo` has no badge, `title_logo_badged` has one):
- ...0001 `title_logo` only.
- ...0002 both versions: the card uses `title_logo`.
- ...0003 `title_logo_badged` only: the card uses it as it is.
- ...0004 neither: the card shows the title as text.
Netflix fake: 81000 has `title_logo`, which the Netflix card ignores (its picture has the title).
"""
import os
import re
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
W, H = 600, 160
GLYPHS = {
    "H": ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
    "E": ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
    "R": ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
    "O": ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
    "A": ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
    " ": ["00000"] * 7,
}


def logo(path, text, badge):
    cell, x0, y0 = 16, 8, 8
    on = set()
    for i, ch in enumerate(text):
        for row, bits in enumerate(GLYPHS[ch]):
            for col, b in enumerate(bits):
                if b == "1":
                    on.add((i * 6 + col, row))
    bar_y = y0 + 8 * cell
    bar_w = (len(text) * 6 - 1) * cell
    raw = bytearray()
    for y in range(H):
        raw.append(0)
        for x in range(W):
            c = ((x - x0) // cell, (y - y0) // cell)
            lit = x >= x0 and y >= y0 and c in on
            lit = lit or (bar_y <= y < bar_y + 8 and x0 <= x < x0 + bar_w)
            lit = lit or (badge and x >= W - 56 and y < 56)
            raw += bytes((255, 255, 255, 255)) if lit else bytes((0, 0, 0, 0))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0))
    data += chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(data)


def patch(name, ids_to_keys):
    """Add the logo keys after the `poster` key of each listed title, as text, so the rest of the
    file stays as it is. Keys put by an earlier run are removed first."""
    path = os.path.join(HERE, name)
    with open(path, encoding="utf-8") as f:
        text = f.read()
    text = re.sub(r',?\n? *"title_logo(_badged)?": "[^"]*"', "", text)
    out, current = [], None
    for line in text.split("\n"):
        m = re.search(r'"id": "?([^",]+)"?,', line)
        if m and ('"title"' in line or line.strip().startswith('"id"')):
            current = m.group(1)
        m = re.search(r'("poster": "[^"]*")', line)
        if m and current in ids_to_keys:
            keys = ids_to_keys[current]
            if line.strip().startswith('"poster"'):
                ind = line[: len(line) - len(line.lstrip())]
                line = line.rstrip().rstrip(",") + "," + "".join(f'\n{ind}"{k}": "{v}",' for k, v in keys.items())
            else:
                line = line.replace(m.group(1), m.group(1) + "".join(f', "{k}": "{v}"' for k, v in keys.items()), 1)
            current = None
        out.append(line)
    with open(path, "w", encoding="utf-8") as f:
        f.write("\n".join(out))


os.makedirs(os.path.join(HERE, "logos"), exist_ok=True)
logo(os.path.join(HERE, "logos", "l2.png"), "HERO A", True)
D = "entity-00000000-0000-4000-8000-00000000000"
patch("disney-titles.json", {
    D + "1": {"title_logo": "logos/l0.png"},
    D + "2": {"title_logo": "logos/l1.png", "title_logo_badged": "logos/l2.png"},
    D + "3": {"title_logo_badged": "logos/l2.png"},
})
patch("titles.json", {"81000": {"title_logo": "logos/l0.png"}})
