#!/usr/bin/env python3
"""Generate titles-ux-hero.json and logos/l0.png, l1.png: test titles of the picture area of the
details page (UX-DETAIL-HERO, REQ-STY-011, REQ-UX-084, docs/design/UX-DETAIL-HERO.md section 6).

All names and texts are made up (no trademark, no real title). The title logos are drawn here:
white block letters on a clear background, 600x160 (`FAKE_LOGO_W`, `FAKE_LOGO_H` in browse.rs).
Backdrops and posters: the pictures of gen.py.
Run from anywhere: python3 -I tests/fixtures/browse/gen-ux-hero.py

- 89901 movie with a title logo, no progress.
- 89902 show (2 seasons of 3 episodes) with a title logo; the current episode is season 2
  episode 1, 15 of 45 minutes.
- 89903 movie without a title logo, 30 of 90 minutes.
"""
import json
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
W, H = 600, 160

# 5x7 block letters.
GLYPHS = {
    "H": ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
    "E": ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
    "R": ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
    "O": ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
    "A": ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
    "B": ["11110", "10001", "10001", "11110", "10001", "10001", "11110"],
    " ": ["00000"] * 7,
}


def logo(path, text):
    """`text` in white 16 px cells, left aligned, a bar under it; clear elsewhere (RGBA)."""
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
            raw += bytes((255, 255, 255, 255)) if lit else bytes((0, 0, 0, 0))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0))
    data += chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(data)


def season(show, n, count, bookmark=None):
    return {
        "id": show * 10 + n,
        "number": n,
        "short_name": f"第 {n} 季",
        "episodes": [
            {
                "id": show * 1000 + n * 100 + e,
                "number": e,
                "title": f"大圖測試 {n}-{e}",
                "runtime_s": 2700,
                "still": f"posters/p{(n + e) % 12:02d}.png",
                "synopsis": f"虛構的第 {n} 季第 {e} 集簡介（UX-DETAIL-HERO）。",
                **({"bookmark_s": bookmark} if bookmark and e == 1 else {}),
            }
            for e in range(1, count + 1)
        ],
    }


def title(tid, kind, name, poster, backdrop, logo_file=None, **more):
    t = {
        "id": tid,
        "kind": kind,
        "title": name,
        "synopsis": f"虛構的{'影集' if kind == 'show' else '電影'}「{name}」，用來檢查詳細頁上方的圖片區、片名圖與關閉鍵（UX-DETAIL-HERO）。",
        "year": 2026,
        "maturity": "保護級",
        "poster": f"posters/p{poster:02d}.png",
        "backdrop": f"backdrops/b{backdrop}.png",
    }
    if logo_file:
        t["logo"] = f"logos/{logo_file}"
    t.update(more)
    return t


os.makedirs(os.path.join(HERE, "logos"), exist_ok=True)
logo(os.path.join(HERE, "logos", "l0.png"), "HERO A")
logo(os.path.join(HERE, "logos", "l1.png"), "HERO B")

titles = [
    title(89901, "movie", "上方大圖測試電影 片名圖", 3, 0, "l0.png", runtime_s=5400),
    title(89902, "show", "上方大圖測試影集 片名圖", 5, 1, "l1.png", runtime_s=None, seasons=[season(89902, 1, 3), season(89902, 2, 3, bookmark=900)], current_episode=89902201, kind_text="2 季"),
    title(89903, "movie", "上方大圖測試電影 文字片名", 7, 2, runtime_s=5400, bookmark_s=1800),
]

with open(os.path.join(HERE, "titles-ux-hero.json"), "w", encoding="utf-8") as f:
    json.dump({"titles": titles}, f, ensure_ascii=False, indent=1)
    f.write("\n")
