#!/usr/bin/env python3
"""Generate titles-ux-links.json, person-<id>.json and genre-<id>.json: test titles with linked
names, and the person and genre pages they open (UX-DETAIL-LINKS, REQ-UX-087,
docs/design/UX-DETAIL-LINKS.md section 7).

All names are made up (no trademark, no real title or person). Pictures: the posters of gen.py.
Run from anywhere: python3 -I tests/fixtures/browse/gen-ux-links.py

- 90101 movie: 13 cast (person ids 7001 to 7013), 1 director (7101), 1 writer (7102), 3 genres
  (8001 to 8003), 2 traits (8101, 8102).
- 90102 show (1 season, 2 episodes): 5 cast (7001 to 7005), 2 genres (8001, 8002), 1 trait (8101).
- 90103 movie: 3 cast without ids and 1 genre without an id (a service without links: text).
- 90111 to 90118: the titles the pages list.
- person-7001: the first cast member, 8 titles. person-7101 (the director): 2 titles. person-7102
  (the writer): 1 title.
- genre-8001: 3 sections, then 2 more with the second request and 1 with the third (6 rows).
  genre-8101 (a trait): 2 sections, nothing more. genre-8002, genre-8003, genre-8102: 1 section.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))

CAST13 = ["林測試", "陳範例", "王假名", "張虛構", "李模擬", "黃樣本", "吳替代", "劉暫定", "蔡示範", "楊佔位", "許假設", "鄭草稿", "謝末位"]
PAGE_IDS = list(range(90111, 90119))


def linked(names, first):
    return [{"name": n, "id": first + i} for i, n in enumerate(names)]


def title(tid, kind, name, poster, year, maturity, runtime=None, kind_text=None, **extra):
    t = {
        "id": tid,
        "kind": kind,
        "title": name,
        "synopsis": f"虛構的{'影集' if kind == 'show' else '電影'}「{name}」的簡介，用來檢查詳細頁的連結（UX-DETAIL-LINKS）。",
        "year": year,
        "maturity": maturity,
        "runtime_s": runtime,
        "poster": f"posters/p{poster:02d}.png",
        "backdrop": f"backdrops/b{poster % 2}.png",
    }
    if kind_text:
        t["kind_text"] = kind_text
    t.update(extra)
    return t


def season(show, n, count):
    return {
        "id": show * 10 + n,
        "number": n,
        "short_name": f"第 {n} 季",
        "episodes": [
            {"id": show * 1000 + n * 100 + e, "number": e, "title": f"連結測試 {n}-{e}", "runtime_s": 1500, "still": f"posters/p{(n + e) % 12:02d}.png", "synopsis": f"虛構的第 {n} 季第 {e} 集簡介（UX-DETAIL-LINKS）。"}
            for e in range(1, count + 1)
        ],
    }


titles = [
    title(90101, "movie", "連結測試電影", 1, 2019, "13+", runtime=6000, quality="高畫質",
          cast=linked(CAST13, 7001), directors=linked(["導演測試"], 7101), writers=linked(["編劇測試"], 7102),
          genres=linked(["測試動作", "測試懸疑", "測試科幻"], 8001), traits=linked(["測試性質一", "測試性質二"], 8101)),
    title(90102, "show", "連結測試影集", 2, 2021, "16+", kind_text="共 2 集",
          cast=linked(CAST13[:5], 7001), genres=linked(["測試動作", "測試懸疑"], 8001), traits=linked(["測試性質一"], 8101),
          seasons=[season(90102, 1, 2)]),
    title(90103, "movie", "連結測試無編號", 3, 2015, "普遍級", runtime=5400, cast=CAST13[:3], genres=["測試動作"], traits=["測試性質一"]),
]
for i, tid in enumerate(PAGE_IDS):
    titles.append(title(tid, "movie" if i % 2 == 0 else "show", f"連結作品{'一二三四五六七八'[i]}", 4 + i, 2000 + i, "13+", runtime=5400 if i % 2 == 0 else None, kind_text=None if i % 2 == 0 else "2 季",
                        seasons=[season(tid, 1, 1)] if i % 2 else None))
for t in titles:
    if t.get("seasons") is None:
        t.pop("seasons", None)


def row(name, ids, context="genre"):
    return {"context": context, "name": name, "items": ids}


def write(name, obj):
    with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
        json.dump(obj, f, ensure_ascii=False, indent=1)


write("titles-ux-links.json", {"titles": titles})
write("person-7001.json", {"name": "林測試", "items": PAGE_IDS})
write("person-7101.json", {"name": "導演測試", "items": PAGE_IDS[:2]})
write("person-7102.json", {"name": "編劇測試", "items": PAGE_IDS[:1]})
write("genre-8001.json", {
    "rows": [row("測試類型的熱門", PAGE_IDS), row("測試類型的新作", PAGE_IDS[::-1]), row("測試類型的經典", PAGE_IDS[2:6])],
    "more": [
        {"rows": [row("更多一", PAGE_IDS[:5]), row("更多二", PAGE_IDS[3:])]},
        {"rows": [row("更多三", PAGE_IDS[1:4])]},
    ],
})
write("genre-8101.json", {"rows": [row("測試性質的作品", PAGE_IDS[:6]), row("測試性質的新作", PAGE_IDS[4:])]})
for gid in (8002, 8003, 8102):
    write(f"genre-{gid}.json", {"rows": [row("單排測試", PAGE_IDS[:4])]})
