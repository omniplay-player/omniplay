#!/usr/bin/env python3
"""Generate titles-ux-keynav.json: test titles of the keyboard on the details page cards and the
season list (UX-DETAIL-KEYNAV, REQ-UX-085, docs/design/UX-DETAIL-KEYNAV.md section 8).

All names and texts are made up (no trademark, no real title or person). Pictures: the posters of
gen.py. The similar and collection titles are those of gen-ux-similar.py and
gen-ux-collection.py. Search for 鍵盤測試 to find them.
Run from anywhere: python3 -I tests/fixtures/browse/gen-ux-keynav.py

- 89851 show: 2 seasons of 3 episodes, 5 cast (更多), 2 trailer items, 7 similar titles
  (89711 to 89717). Tab: play, 更多, season, 2 trailer items, similar.
- 89852 show: 1 season of 2 episodes, 1 trailer item, 3 similar titles. No season list.
- 89853 movie: 1 trailer item, in the series of gen-ux-collection.py (7 titles: 89811 to
  89817), 7 similar titles. Tab: play, trailer, collection, similar.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))

CAST5 = ["林鍵盤", "陳方向", "王跳格", "張焦點", "李換季"]
SIMILAR = [89711, 89712, 89713, 89714, 89715, 89716, 89717]
SERIES = [89811, 89812, 89813, 89814, 89815, 89816, 89817]


def season(show, n, count):
    return {
        "id": show * 10 + n,
        "number": n,
        "short_name": f"第 {n} 季",
        "episodes": [
            {
                "id": show * 1000 + n * 100 + e,
                "number": e,
                "title": f"鍵盤測試 {n}-{e}",
                "runtime_s": 1500,
                "still": f"posters/p{(n + e) % 12:02d}.png",
                "synopsis": f"虛構的第 {n} 季第 {e} 集簡介（UX-DETAIL-KEYNAV）。",
            }
            for e in range(1, count + 1)
        ],
    }


def trailer(tid, n):
    return {"id": tid, "content": "clear", "title": f"鍵盤測試預告 {n}", "runtime_s": 60 + n, "image": f"posters/p{n + 2:02d}.png"}


def title(tid, kind, name, poster, **kw):
    t = {
        "id": tid,
        "kind": kind,
        "title": name,
        "synopsis": f"虛構的{'影集' if kind == 'show' else '電影'}「{name}」的簡介，用來檢查詳細頁的卡片與季選單可以只用鍵盤操作（UX-DETAIL-KEYNAV）。",
        "year": 2026,
        "maturity": "13+",
        "runtime_s": kw.pop("runtime", None),
        "poster": f"posters/p{poster:02d}.png",
        "backdrop": f"backdrops/b{poster % 2}.png",
    }
    t.update({k: v for k, v in kw.items() if v is not None})
    return t


titles = [
    title(89851, "show", "鍵盤測試影集", 3, kind_text="2 季", cast=CAST5, seasons=[season(89851, 1, 3), season(89851, 2, 3)], trailers=[trailer(90089851, 1), trailer(90089852, 2)], similars=SIMILAR),
    title(89852, "show", "鍵盤測試一季", 4, kind_text="共 2 集", seasons=[season(89852, 1, 2)], trailers=[trailer(90089853, 3)], similars=SIMILAR[:3]),
    title(89853, "movie", "鍵盤測試電影", 5, runtime=5400, trailers=[trailer(90089854, 4)], collection={"name": "選集測試系列", "members": SERIES}, similars=SIMILAR),
]

with open(os.path.join(HERE, "titles-ux-keynav.json"), "w", encoding="utf-8") as f:
    json.dump({"titles": titles}, f, ensure_ascii=False, indent=1)
    f.write("\n")
