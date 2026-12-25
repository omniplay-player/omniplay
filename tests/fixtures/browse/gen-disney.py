#!/usr/bin/env python3
"""Generate the Disney+ fake catalog of `omniplay browse --fake tests/fixtures/browse` (M1).

Output (next to this file): disney-titles.json, disney-home.json. Ids are strings
(`entity-<uuid>`), as the Disney+ catalog gives them. Images are the posters and backdrops of
gen.py (no logo, no brand colour). All names and texts are made up, no real title.
"Shared title": title SHARED has the same name as Netflix fake title 81000, so each home section
has one (REQ-MSV-003: not merged). Row ranks have gaps (1, 2, 5), as the service gives them.
Run from anywhere: python3 -I tests/fixtures/browse/gen-disney.py, then gen-ux-card-art.py (it adds the title logos to disney-titles.json).
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
SHARED = "海風少年 1"


def eid(n):
    return f"entity-00000000-0000-4000-8000-{n:012d}"


names = [SHARED, "Harbor Lights", "山城夜話", "Silver Comet", "月台記事", "Lantern Bay",
         "竹林小徑", "Quiet Meadow", "雲端旅人", "Amber Valley", "海灣來信", "Paper Moon",
         # UX-MERGED-LIST: 3 more titles with 「海」, so a search for it has several results in
         # both services (Netflix 17, Disney+ 5 with SHARED and 海灣來信).
         "海岸燈塔", "深海旅程", "海邊的信"]
titles = []
for i, name in enumerate(names):
    show = i % 4 == 2
    t = {
        "id": eid(i + 1),
        "kind": "show" if show else "movie",
        "title": name,
        "synopsis": f"虛構的測試{'影集' if show else '電影'}「{name}」，第 2 個來源的假資料。",
        "year": 2001 + i,
        "maturity": "普遍級",
        "poster": f"posters/p{(i + 5) % 12:02d}.png",
        "backdrop": f"backdrops/b{i % 3}.png",
    }
    if show:
        t["seasons"] = [
            {
                "id": f"season-fake-{i + 1:02d}-{s}",
                "number": s,
                "short_name": f"第 {s} 季",
                "episodes": [
                    {"id": eid(1000 + 100 * (i + 1) + 10 * s + e), "number": e, "title": f"第 {e} 集", "runtime_s": 1500}
                    for e in range(1, 4 + s)
                ],
            }
            for s in (1, 2)
        ]
    else:
        t["runtime_s"] = 5400 + 60 * i
    titles.append(t)

# "繼續觀看" (UX-MERGED-HOME): 4 movies with a bookmark; progress is [bookmark_s, runtime_s].
cw = (2, 5, 4, 8)
progress = {eid(n): [bm, 5400 + 60 * (n - 1)] for n, bm in zip(cw, (1200, 2400, 600, 3000))}

home = {
    "rows": [
        {"rank": 0, "context": "continueWatching", "name": "繼續觀看", "items": [eid(n) for n in cw], "progress": progress},
        {"rank": 1, "context": "featured", "name": "精選推薦", "items": [eid(n) for n in (1, 2, 3, 4, 5, 6, 7)]},
        {"rank": 2, "context": "newMovies", "name": "新上架電影", "items": [eid(n) for n in (2, 4, 6, 8, 10, 12, 1)]},
        {"rank": 5, "context": "series", "name": "影集", "items": [eid(n) for n in (3, 7, 11)]},
    ]
}

# UX-DETAIL-DSN (REQ-UX-092, 094): the details page fields. Movie 1 and show 3 have all of them,
# movie 2 has only 2 credit names (no 更多), movie 4 has no year.
by_id = {t["id"]: t for t in titles}
for n in (1, 3):
    by_id[eid(n)].update({
        "credits": [
            {"heading": "主演：", "names": ["林測試", "陳範例", "王假名", "李虛構", "張樣本"]},
            {"heading": "導演：", "names": ["趙示意"]},
        ],
        "genres": ["測試類型一", "測試類型二"],
        "maturity_reason": "虛構的分級原因",
        "similars": [eid(k) for k in (5, 6, 7, 8, 9, 10)],
    })
by_id[eid(3)]["kind_text"] = "2 季"
# A trailer too, so the order of 類似影片 and the trailer section shows.
by_id[eid(3)]["trailer"] = {"id": "fake-trailer-resource-0003", "content": "encrypted", "title": "預告"}
by_id[eid(2)]["credits"] = [{"heading": "主演：", "names": ["林測試", "陳範例"]}]
del by_id[eid(4)]["year"]

for name, data in (("disney-titles.json", {"titles": titles}), ("disney-home.json", home)):
    with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=1)
        f.write("\n")
