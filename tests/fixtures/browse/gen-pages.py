#!/usr/bin/env python3
"""Fake top bar pages (UX-NAV-BAR, REQ-UX-060): one file per page and service. Run from this
directory: python3 gen-pages.py

- Netflix fake: page-<name>.json for the 5 pages (shows, movies, new, my, languages), with
  titles of titles.json (ids 81000..81149; ids 81001 + 3k are shows). page-my.json is the
  `queue` row of home.json, as the real catalog gives 我的清單 (UX-NAV-MY): run gen.py first.
- Disney+ fake: disney-page-shows.json, disney-page-movies.json and disney-page-my.json (the
  watchlist, opened by 我的清單, UX-NAV-BAR2) only. The other pages are not supported by the
  Disney+ fake: a page with one service has one section.
- The format is the format of home.json: {"rows": [{"context", "name", "items"}]}.
- Without a file, the fake does not support the page (`Source::pages`). Remove a file to test
  a page that no service supports: its top bar item is not shown.
"""
import json

NF = list(range(81000, 81150))
SHOWS = [i for i in NF if (i - 81001) % 3 == 0]
MOVIES = [i for i in NF if (i - 81001) % 3 != 0]


def disney(n):
    return f"entity-00000000-0000-4000-8000-{n:012d}"


def home_queue():
    """The items of the `queue` row of home.json, in its order."""
    with open("home.json", encoding="utf-8") as f:
        rows = json.load(f)["rows"]
    return next(r["items"] for r in rows if r["context"] == "queue")


PAGES = {
    "page-shows.json": [
        ("熱門影集", "genre", SHOWS[:30]),
        ("新上架影集", "newRelease", SHOWS[30:]),
        ("影集精選", "genre", SHOWS[5:17]),
    ],
    "page-movies.json": [
        ("熱門電影", "genre", MOVIES[:40]),
        ("新上架電影", "newRelease", MOVIES[40:70]),
        ("電影精選", "genre", MOVIES[70:84]),
    ],
    "page-new.json": [
        ("本週新上架", "newRelease", NF[120:150]),
        ("本週熱門", "topTen", NF[:10]),
    ],
    "page-my.json": [
        ("我的清單", "queue", home_queue()),
    ],
    "page-languages.json": [
        ("日語", "genre", NF[90:112]),
        ("韓語", "genre", NF[112:130]),
    ],
    "disney-page-shows.json": [
        ("影集", "genre", [disney(n) for n in (3, 7, 11)]),
    ],
    "disney-page-movies.json": [
        ("電影", "genre", [disney(n) for n in (1, 2, 4, 5, 6, 8, 9, 10, 12)]),
    ],
    "disney-page-my.json": [
        ("片單", "watchlist", [disney(n) for n in (2, 7, 9)]),
    ],
}


def main():
    for name, rows in PAGES.items():
        doc = {"rows": [{"context": c, "name": n, "items": items} for n, c, items in rows]}
        with open(name, "w", encoding="utf-8") as f:
            json.dump(doc, f, ensure_ascii=False, indent=1)
            f.write("\n")


if __name__ == "__main__":
    main()
