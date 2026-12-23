#!/usr/bin/env python3
"""Generate titles-ux-card.json: test titles of the cards (UX-CARD, REQ-UX-004, 006).

All names and texts are made up (no trademark, no real title). Pictures: the posters of gen.py.
Run from anywhere: python3 -I tests/fixtures/browse/gen-ux-card.py

- 89301 movie with progress (bookmark in the row "progress" of home-ux.json).
- 89302 show in the "continue watching" row of home.json without home progress: the progress
  comes from its current episode (`current_episode`, S2E4, 19 of 59 minutes).
- 89303 show not in "continue watching", with a current episode (S1E3, 27 of 64 minutes).
- 89304 movie without progress.
- 89305 show in "continue watching" without home progress and without a current episode.

Card line (DEF-HOVERCARD-META): 89302 has a rating, 2 seasons and 2 genres; 89303 has 4 genres
(the card shows 3); 89304 has 1 genre; 89305 has no rating.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def ep(show, season, n, runtime, bookmark=None):
    e = {
        "id": show * 1000 + season * 100 + n,
        "number": n,
        "title": f"卡片測試 {season}-{n}",
        "runtime_s": runtime,
        "still": f"posters/p{(season + n) % 12:02d}.png",
        "synopsis": f"虛構的第 {season} 季第 {n} 集簡介（UX-CARD）。",
    }
    if bookmark is not None:
        e["bookmark_s"] = bookmark
    return e


def show(tid, title, poster, seasons, current, genres=(), maturity="普遍級"):
    t = {
        "id": tid,
        "kind": "show",
        "title": title,
        "synopsis": f"虛構的測試影集「{title}」，用來檢查展開卡片的集名與進度（UX-CARD）。",
        "year": 2026,
        "maturity": maturity,
        "runtime_s": None,
        "poster": poster,
        "backdrop": "backdrops/b1.png",
        "current_episode": current,
        "seasons": seasons,
    }
    return extras(t, genres)


def extras(t, genres):
    """`genres` when there are any; no `maturity` when it is None."""
    if genres:
        t["genres"] = list(genres)
    if t["maturity"] is None:
        del t["maturity"]
    return t


def movie(tid, title, poster, runtime, genres=()):
    t = {
        "id": tid,
        "kind": "movie",
        "title": title,
        "synopsis": f"虛構的測試電影「{title}」（UX-CARD）。",
        "year": 2026,
        "maturity": "普遍級",
        "runtime_s": runtime,
        "poster": poster,
        "backdrop": "backdrops/b0.png",
    }
    return extras(t, genres)


titles = [
    movie(89301, "卡片測試電影 有進度", "posters/p03.png", 5400),
    show(89302, "卡片測試影集 繼續觀看", "posters/p04.png", [
        {"id": 89451, "number": 1, "short_name": "第 1 季", "episodes": [ep(89302, 1, n, 3540, 3500) for n in (1, 2)]},
        {"id": 89452, "number": 2, "short_name": "第 2 季", "episodes": [ep(89302, 2, 1, 3540, 3500), ep(89302, 2, 2, 3540, 3500), ep(89302, 2, 3, 3540, 3500), ep(89302, 2, 4, 3540, 1140)]},
    ], 89302204, genres=("測試冒險", "測試劇情")),
    show(89303, "卡片測試影集 目前這一集", "posters/p05.png", [
        {"id": 89453, "number": 1, "short_name": "第 1 季", "episodes": [ep(89303, 1, 1, 3840, 3800), ep(89303, 1, 2, 3840, 3800), ep(89303, 1, 3, 3840, 1620)]},
    ], 89303103, genres=("測試動作", "測試懸疑", "測試科幻", "測試家庭")),
    movie(89304, "卡片測試電影 沒有進度", "posters/p06.png", 6000, genres=("測試喜劇",)),
    show(89305, "卡片測試影集 沒有目前這一集", "posters/p07.png", [
        {"id": 89454, "number": 1, "short_name": "第 1 季", "episodes": [ep(89305, 1, 1, 2700)]},
    ], None, maturity=None),
]

with open(os.path.join(HERE, "titles-ux-card.json"), "w", encoding="utf-8") as f:
    json.dump({"titles": titles}, f, ensure_ascii=False, indent=1)
    f.write("\n")
