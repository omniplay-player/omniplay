#!/usr/bin/env python3
"""Generate titles-ux-similar.json: test titles of the "類似影片" section (UX-DETAIL-SIMILAR,
REQ-UX-012, docs/design/UX-DETAIL-SIMILAR.md section 6).

All names and texts are made up (no trademark, no real title). Pictures: the posters of gen.py.
Run from anywhere: python3 -I tests/fixtures/browse/gen-ux-similar.py

- 89701 movie with 7 similar titles (89711 to 89717): shows and movies, with and without the
  quality mark.
- 89702 show (1 season, 3 episodes) with 3 similar titles.
- 89703 movie without similar titles: no section.
- 89711 to 89717: the similar titles. 89711 has 2 similar titles (89701, 89702) to open one
  details page over another and go back with Esc.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def title(tid, kind, name, poster, year, maturity, similars=(), runtime=None, kind_text=None, quality=None, reason=None, seasons=None):
    t = {
        "id": tid,
        "kind": kind,
        "title": name,
        "synopsis": f"虛構的{'影集' if kind == 'show' else '電影'}「{name}」的簡介，用來檢查類似影片卡片的簡介最多 4 行，超過的部分截斷。這一段文字故意寫得比較長，讓卡片的簡介可以排滿 4 行以上（UX-DETAIL-SIMILAR）。",
        "year": year,
        "maturity": maturity,
        "runtime_s": runtime,
        "poster": f"posters/p{poster:02d}.png",
        "backdrop": f"backdrops/b{poster % 2}.png",
    }
    if kind_text:
        t["kind_text"] = kind_text
    if quality:
        t["quality"] = quality
    if reason:
        t["maturity_reason"] = reason
    if seasons is not None:
        t["seasons"] = seasons
    if similars:
        t["similars"] = list(similars)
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
                "title": f"類似測試 {n}-{e}",
                "runtime_s": 2700,
                "still": f"posters/p{(n + e) % 12:02d}.png",
                "synopsis": f"虛構的第 {n} 季第 {e} 集簡介（UX-DETAIL-SIMILAR）。",
            }
            for e in range(1, count + 1)
        ],
    }


SIMILAR = [89711, 89712, 89713, 89714, 89715, 89716, 89717]

titles = [
    title(89701, "movie", "類似測試電影", 1, 2025, "13+", SIMILAR, runtime=6060, quality="高畫質"),
    title(89702, "show", "類似測試影集", 2, 2024, "16+", [89711, 89714, 89712], kind_text="迷你影集", seasons=[season(89702, 1, 3)]),
    title(89703, "movie", "類似測試無資料", 3, 2023, "普遍級", runtime=2700),
    title(89711, "show", "類似目標一", 4, 2024, "16+", [89701, 89702], kind_text="迷你影集", quality="高畫質", reason="暴力", seasons=[season(89711, 1, 2)]),
    title(89712, "movie", "類似目標二", 5, 2023, "13+", runtime=7620, quality="高畫質"),
    title(89713, "show", "類似目標三", 6, 2022, "18+", kind_text="共 16 集", seasons=[season(89713, 1, 2)]),
    title(89714, "movie", "類似目標四", 7, 2021, "普遍級", runtime=2700),
    title(89715, "show", "類似目標五", 8, 2020, "7+", kind_text="2 季", quality="高畫質", seasons=[season(89715, 1, 1), season(89715, 2, 1)]),
    title(89716, "movie", "類似目標六", 9, 2019, "16+", runtime=5400),
    title(89717, "show", "類似目標七", 10, 2026, "13+", kind_text="限定影集", seasons=[season(89717, 1, 2)]),
]

with open(os.path.join(HERE, "titles-ux-similar.json"), "w", encoding="utf-8") as f:
    json.dump({"titles": titles}, f, ensure_ascii=False, indent=1)
    f.write("\n")
