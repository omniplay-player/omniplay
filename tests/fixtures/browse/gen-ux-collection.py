#!/usr/bin/env python3
"""Generate titles-ux-collection.json: test titles of the "《系列名》選集" section, the 更多 link and
the "關於" section (UX-DETAIL-COLLECTION, REQ-UX-080, 081, docs/design/UX-DETAIL-COLLECTION.md
section 7.2).

All names, series names and cast names are made up (no trademark, no real title or person).
Pictures: the posters of gen.py. Run from anywhere: python3 -I tests/fixtures/browse/gen-ux-collection.py

- 89801 movie: 13 cast, in the series "選集測試系列" (7 titles: 89811 to 89817, shows and movies),
  3 similar titles.
- 89802 movie: 3 cast, in no series.
- 89803 show (1 season, 2 episodes): series data (7 titles), but a show has no 選集 section.
- 89811 to 89817: the titles of the series. All play (the fake plays public test content).
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))

CAST13 = ["林測試", "陳範例", "王假名", "張虛構", "李模擬", "黃樣本", "吳替代", "劉暫定", "蔡示範", "楊佔位", "許假設", "鄭草稿", "謝末位"]
SERIES = [89811, 89812, 89813, 89814, 89815, 89816, 89817]


def title(tid, kind, name, poster, year, maturity, runtime=None, kind_text=None, quality=None, cast=None, collection=None, similars=None, seasons=None):
    t = {
        "id": tid,
        "kind": kind,
        "title": name,
        "synopsis": f"虛構的{'影集' if kind == 'show' else '電影'}「{name}」的簡介，用來檢查選集卡片的簡介最多 4 行，超過的部分截斷。這一段文字故意寫得比較長，讓卡片的簡介可以排滿 4 行以上（UX-DETAIL-COLLECTION）。",
        "year": year,
        "maturity": maturity,
        "runtime_s": runtime,
        "poster": f"posters/p{poster:02d}.png",
        "backdrop": f"backdrops/b{poster % 2}.png",
    }
    for k, v in [("kind_text", kind_text), ("quality", quality), ("cast", cast), ("similars", similars), ("seasons", seasons)]:
        if v is not None:
            t[k] = v
    if collection:
        t["collection"] = {"name": "選集測試系列", "members": collection}
    if kind == "movie":
        t["genres"] = ["測試動畫", "範例電影"]
        t["traits"] = ["想像力測試"]
    return t


def season(show, n, count):
    return {
        "id": show * 10 + n,
        "number": n,
        "short_name": f"第 {n} 季",
        "episodes": [
            {
                "id": show * 1000 + n * 100 + e,
                "number": e,
                "title": f"選集測試 {n}-{e}",
                "runtime_s": 1500,
                "still": f"posters/p{(n + e) % 12:02d}.png",
                "synopsis": f"虛構的第 {n} 季第 {e} 集簡介（UX-DETAIL-COLLECTION）。",
            }
            for e in range(1, count + 1)
        ],
    }


titles = [
    title(89801, "movie", "選集測試電影", 1, 2007, "13+", runtime=6060, quality="高畫質", cast=CAST13, collection=SERIES, similars=[89812, 89814, 89816]),
    title(89802, "movie", "選集測試三人", 2, 2012, "普遍級", runtime=5400, cast=CAST13[:3]),
    title(89803, "show", "選集測試影集", 3, 2021, "16+", kind_text="共 2 集", cast=CAST13[:5], collection=SERIES, seasons=[season(89803, 1, 2)]),
    title(89811, "show", "選集作品一", 4, 1995, "13+", kind_text="共 26 集", quality="高畫質", seasons=[season(89811, 1, 2)]),
    title(89812, "movie", "選集作品二", 5, 1997, "16+", runtime=5220, quality="高畫質"),
    title(89813, "movie", "選集作品三", 6, 1998, "16+", runtime=4140),
    title(89814, "show", "選集作品四", 7, 2009, "13+", kind_text="2 季", seasons=[season(89814, 1, 1), season(89814, 2, 1)]),
    title(89815, "movie", "選集作品五", 8, 2009, "13+", runtime=6480, quality="高畫質"),
    title(89816, "show", "選集作品六", 9, 2012, "7+", kind_text="共 12 集", seasons=[season(89816, 1, 2)]),
    title(89817, "movie", "選集作品七", 10, 2021, "13+", runtime=9300),
]

with open(os.path.join(HERE, "titles-ux-collection.json"), "w", encoding="utf-8") as f:
    json.dump({"titles": titles}, f, ensure_ascii=False, indent=1)
    f.write("\n")
