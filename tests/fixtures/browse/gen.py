#!/usr/bin/env python3
"""Generate the fake catalog for `nfview browse --fake tests/fixtures/browse` (B3).

All names, texts and images are made up by this script (no trademark, no real title).
Run from anywhere: python3 -I tests/fixtures/browse/gen.py
Output (next to this file): titles.json, home.json, config.json, posters/p*.png, backdrops/b*.png.
"""
import colorsys
import json
import os
import random
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
rng = random.Random(20261214)


def png(path, w, h, hue, stripes):
    """Horizontal gradient of one hue, with darker diagonal stripes. Sub filter, so it compresses well."""
    raw = bytearray()
    for y in range(h):
        raw.append(1)  # filter: Sub
        prev = (0, 0, 0)
        for x in range(w):
            light = 0.25 + 0.45 * x / w + 0.15 * y / h
            if stripes and ((x + y) // 48) % 2 == 0:
                light *= 0.8
            r, g, b = (int(c * 255) for c in colorsys.hls_to_rgb(hue, light, 0.55))
            raw += bytes(((r - prev[0]) & 255, (g - prev[1]) & 255, (b - prev[2]) & 255))
            prev = (r, g, b)
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    data += chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(data)


# Hues from orange through green, blue and purple (no red).
HUES = [0.08 + 0.75 * i / 11 for i in range(12)]
os.makedirs(os.path.join(HERE, "posters"), exist_ok=True)
os.makedirs(os.path.join(HERE, "backdrops"), exist_ok=True)
for i, hue in enumerate(HUES):
    png(os.path.join(HERE, "posters", f"p{i:02}.png"), 665, 375, hue, i % 2 == 0)
for i, hue in enumerate(HUES[::4]):
    png(os.path.join(HERE, "backdrops", f"b{i}.png"), 960, 540, hue, False)

WORDS_ZH = ["山城", "海風", "夜行", "星河", "迷霧", "晨光", "鐵道", "雨季", "邊境", "孤島", "長街", "紙鳶", "回聲", "燈塔", "暗流"]
NOUNS_ZH = ["故事", "之旅", "日記", "密碼", "少年", "往事", "計畫", "來信", "迷宮", "列車"]
WORDS_EN = ["River", "Echo", "Northern", "Paper", "Silent", "Copper", "Glass", "Hidden", "Last", "Blue"]
NOUNS_EN = ["Harbor", "Signal", "Garden", "Orbit", "Season", "Letters", "Road", "Tide", "Archive", "Bridge"]
RATINGS = ["普遍級", "保護級", "輔12級", "輔15級", "限制級"]

titles = []
for n in range(150):
    tid = 81000 + n
    show = n % 3 == 1
    if n % 2 == 0:
        name = f"{rng.choice(WORDS_ZH)}{rng.choice(NOUNS_ZH)}"
    else:
        name = f"{rng.choice(WORDS_EN)} {rng.choice(NOUNS_EN)}"
    name = f"{name} {n + 1}"
    t = {
        "id": tid,
        "kind": "show" if show else "movie",
        "title": name,
        "synopsis": f"虛構的測試{'影集' if show else '電影'}「{name}」。這段簡介由產生器寫成，用來檢查詳細頁的文字換行與中文顯示。",
        "year": 1995 + n % 30,
        "maturity": RATINGS[n % len(RATINGS)],
        "runtime_s": None if show else 4800 + 60 * (n % 50),
        "poster": f"posters/p{n % 12:02}.png",
        "backdrop": f"backdrops/b{n % 3}.png",
    }
    if show:
        seasons = []
        for s in range(2 + n % 3):
            sid = 91000 + n * 10 + s
            eps = [
                {"id": 95000000 + n * 1000 + s * 100 + e, "number": e + 1, "title": f"第 {e + 1} 集：{rng.choice(WORDS_ZH)}", "runtime_s": 2400 + 30 * ((n + e) % 40)}
                for e in range(6 + (n + s) % 7)
            ]
            seasons.append({"id": sid, "number": s + 1, "short_name": f"第 {s + 1} 季", "episodes": eps})
        t["seasons"] = seasons
    titles.append(t)

ids = [t["id"] for t in titles]
by_id = {t["id"]: t for t in titles}

# Start positions (B4-WIRE, REQ-BRW-023), within the Sintel test content (888 s):
# 81014 starts at its bookmark (60 s); 81023's bookmark is after the end credits (starts at 0);
# 81034 season 1 (B4-FIX N5, watched rule of B0 api.md 2.6):
# - episode 1 (runtime 3420, credits 3300: watched at 3243) starts at its bookmark (60 s);
# - episode 2 (runtime 3450, credits 3330: watched at 3272.5), bookmark 3300: starts at 0;
# - episode 3 (runtime 3480, no credits: watched at 90 % = 3132), bookmark 3200: starts at 0;
# - episode 4 (runtime 3510, no credits: watched at 3159), bookmark 600: starts at 600 s.
by_id[81014].update(bookmark_s=60, credits_offset_s=5400)
by_id[81023].update(bookmark_s=5500, credits_offset_s=5400)
eps34 = by_id[81034]["seasons"][0]["episodes"]
eps34[0].update(bookmark_s=60, credits_offset_s=3300)
eps34[1].update(bookmark_s=3300, credits_offset_s=3330)
eps34[2].update(bookmark_s=3200)
eps34[3].update(bookmark_s=600)


def pick(k, seed):
    r = random.Random(seed)
    return r.sample(ids, k)


cw_ids = pick(24, 1)
bookmarks = {}
for i, tid in enumerate(cw_ids):
    t = by_id[tid]
    total = t["runtime_s"] or 2400
    # [bookmark_s, runtime_s]. Fixed fractions so tests can check the progress bar: 5 %, 10 %, ... 95 %, then again.
    bookmarks[str(tid)] = [total * (5 + (i * 5) % 95) // 100, total]

rows = [
    # The last 2 items are shows of titles-ux-card.json (gen-ux-card.py) without home progress:
    # their progress comes from their current episode (UX-CARD, REQ-UX-006).
    {"context": "continueWatching", "name": "繼續觀看", "items": cw_ids + [89302, 89305], "progress": bookmarks},
    {"context": "trendingNow", "name": "熱門話題", "items": pick(90, 2)},
    {"context": "newRelease", "name": "新上架", "items": pick(60, 3)},
    {"context": "genre", "name": "動作與冒險", "items": pick(48, 4)},
    {"context": "genre", "name": "紀錄片", "items": pick(30, 5)},
    {"context": "genre", "name": "喜劇", "items": pick(40, 6)},
    {"context": "genre", "name": "影集精選", "items": [t["id"] for t in titles if t["kind"] == "show"][:40]},
    {"context": "queue", "name": "我的片單", "items": pick(26, 7)},
]


def dump(name, obj):
    with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
        json.dump(obj, f, ensure_ascii=False, indent=1)
        f.write("\n")


with open(os.path.join(HERE, "titles.json"), "w", encoding="utf-8") as f:
    # One title per line: smaller than indented JSON, still readable in a diff.
    f.write('{"titles": [\n' + ",\n".join(json.dumps(t, ensure_ascii=False) for t in titles) + "\n]}\n")
dump("home.json", {"rows": rows})
dump("config.json", {"delay_ms": 500, "fail": []})
print(f"{len(titles)} titles, {len(rows)} rows")
