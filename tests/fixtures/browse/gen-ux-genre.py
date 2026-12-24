#!/usr/bin/env python3
"""Generate genre-83.json and genre-34399.json: the 節目 and 電影 pages of the Netflix fake
(UX-NAV-GENRE, REQ-UX-060 (1), docs/design/UX-NAV-GENRE.md section 6). Run from anywhere:
python3 -I tests/fixtures/browse/gen-ux-genre.py

Run gen.py and gen-pages.py first: the titles are those of titles.json (ids 81000..81149).

The format is that of the genre files of gen-ux-links.py (`rows`, then `more`: one entry for
each `FetchMoreSections`), with 2 more keys for a genre that is a top bar page:
- `billboard`: the id of the title of the billboard (the 主打區).
- `genres`: the menu 類型, `[{"id", "name"}]`. The ids are the genres that have a genre file
  (genre-8001.json to genre-8003.json, gen-ux-links.py).

The first sections of each page are the 3 rows of page-shows.json and page-movies.json;
2 more requests give 2 rows each (7 rows in all).
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
NF = list(range(81000, 81150))
SHOWS = [i for i in NF if (i - 81001) % 3 == 0]
MOVIES = [i for i in NF if (i - 81001) % 3 != 0]

GENRES = [{"id": 8001, "name": "動作冒險"}, {"id": 8002, "name": "喜劇"}, {"id": 8003, "name": "劇情"}]


def row(name, ctx, items):
    return {"context": ctx, "name": name, "items": items}


def page_rows(name):
    with open(os.path.join(HERE, name), encoding="utf-8") as f:
        return json.load(f)["rows"]


def doc(file, billboard, names, pool):
    rows = page_rows(file)
    more = [
        {"rows": [row(f"{names}一", "genre", pool[0:14]), row(f"{names}二", "genre", pool[10:30])]},
        {"rows": [row(f"{names}三", "genre", pool[30:44]), row(f"{names}四", "genre", pool[40:52])]},
    ]
    return {"billboard": billboard, "genres": GENRES, "rows": rows, "more": more}


def main():
    out = {
        "genre-83.json": doc("page-shows.json", 81004, "更多影集", SHOWS),
        "genre-34399.json": doc("page-movies.json", 81005, "更多電影", MOVIES),
    }
    for name, d in out.items():
        with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
            json.dump(d, f, ensure_ascii=False, indent=1)
            f.write("\n")


if __name__ == "__main__":
    main()
