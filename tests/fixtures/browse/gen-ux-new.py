#!/usr/bin/env python3
"""Generate latest.json: the rows of the 最新熱門 page of the Netflix fake (UX-NAV-NEW,
REQ-UX-060 (2), docs/design/UX-NAV-NEW.md). Run from anywhere:
python3 -I tests/fixtures/browse/gen-ux-new.py

Run gen.py first: the titles are those of titles.json (ids 81000..81149).

The file has the format of a page file (`rows`). The page file page-new.json (gen-pages.py) is the
page itself: without it the page is not shown. The fake gives the first 4 rows as the page cache
of `/latest` (one GET, no Falcor request) and the others, 2 here, with one request (the Falcor
`locos` request of the web page), when the page is scrolled to its end.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
NF = list(range(81000, 81150))


def row(name, ctx, items):
    return {"context": ctx, "name": name, "items": items}


def main():
    rows = [
        row("本週新上架", "newRelease", NF[120:150]),
        row("本週熱門", "topTen", NF[:10]),
        row("即將上線", "comingSoon", NF[60:80]),
        row("大家都在看", "popular", NF[30:50]),
        row("下週開播", "comingSoon", NF[90:104]),
        row("搶先預告", "comingSoon", NF[100:112]),
    ]
    with open(os.path.join(HERE, "latest.json"), "w", encoding="utf-8") as f:
        json.dump({"rows": rows}, f, ensure_ascii=False, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
