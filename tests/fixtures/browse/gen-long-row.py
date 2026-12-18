#!/usr/bin/env python3
"""Add a long row to the fake home for the row prefetch tests (UX-ROW-PREFETCH, REQ-BRW-013).

All names and texts are made up (no trademark, no real title). Pictures: the posters of gen.py.
Run from anywhere, after gen.py: python3 -I tests/fixtures/browse/gen-long-row.py

- titles-long-row.json: 30 test movies, ids 83000-83029.
- home.json: the last row "長排測試" with 180 cards: the 150 titles of titles.json, then the
  30 titles above. The home gives the first 20; the next pages come 45 at a time.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
NAME = "長排測試"
COUNT = 30


def movie(n):
    tid = 83000 + n
    return {
        "id": tid,
        "kind": "movie",
        "title": f"長排測試 {n + 1:02d}",
        "synopsis": f"虛構的測試電影，用來檢查排的下一批提前載入（UX-ROW-PREFETCH）。第 {n + 1} 部。",
        "year": 2026,
        "maturity": "普遍級",
        "runtime_s": 5400,
        "poster": f"posters/p{n % 12:02d}.png",
        "backdrop": "backdrops/b2.png",
    }


def main():
    extra = [movie(n) for n in range(COUNT)]
    with open(os.path.join(HERE, "titles-long-row.json"), "w", encoding="utf-8") as f:
        f.write('{"titles": [\n' + ",\n".join(json.dumps(t, ensure_ascii=False) for t in extra) + "\n]}\n")
    with open(os.path.join(HERE, "titles.json"), encoding="utf-8") as f:
        ids = [t["id"] for t in json.load(f)["titles"]]
    path = os.path.join(HERE, "home.json")
    with open(path, encoding="utf-8") as f:
        home = json.load(f)
    rows = [r for r in home["rows"] if r["name"] != NAME]
    rows.append({"context": "genre", "name": NAME, "items": ids + [t["id"] for t in extra]})
    with open(path, "w", encoding="utf-8") as f:
        json.dump({"rows": rows}, f, ensure_ascii=False, indent=1)
        f.write("\n")
    print(f"{len(extra)} titles, row {NAME} with {len(rows[-1]['items'])} cards")


main()
