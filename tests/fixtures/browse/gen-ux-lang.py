#!/usr/bin/env python3
"""Generate languages.json: the 按照語言瀏覽 page of the Netflix fake (UX-NAV-LANG, REQ-UX-060 (3),
docs/design/UX-NAV-LANG.md). Run from anywhere: python3 -I tests/fixtures/browse/gen-ux-lang.py

Run gen.py first: the titles are those of titles.json (ids 81000..81149).

The file is what the `falcorCache` of /browse/original-audio and the Falcor request of the web page
give: `current` is the genre of the first list, `kinds` are the 3 genres that have the languages as
`subgenres` (原音, 配音, 字幕, the smallest id first), `lists` are the cards of a genre (`su`). A
language without a `name` is not listed. The page file page-languages.json (gen-pages.py) is the
page itself: without it the page is not shown.

The first list has 60 cards (49 come with the page, 11 with one request when the page is scrolled);
the subtitle kind has 130 (49, 48, 33). Genres that have no list are empty lists.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
NF = list(range(81000, 81150))

CURRENT = 107548
ORIGINAL, DUBBED, SUBTITLES = 81555714, 81586477, 81586478


def langs(base, names):
    # Every 5th language has no name: its atom has no value, so the menu does not list it.
    out = []
    for i, n in enumerate(names):
        out.append({"id": base + i, "name": n, "languageCode": f"l{i:02d}"})
        if i % 5 == 4:
            out.append({"id": base + 50 + i})
    return out


def main():
    names = ["日語", "韓語", "法語", "西班牙語", "德語", "義大利語", "泰語", "粵語", "國語", "印地語", "土耳其語", "葡萄牙語"]
    kinds = [
        {"id": ORIGINAL, "languages": langs(90000100, names)},
        {"id": DUBBED, "languages": langs(90000200, ["英語", "法語", "西班牙語", "德語", "義大利語", "日語"])},
        {"id": SUBTITLES, "languages": langs(90000300, ["繁體中文", "英語", "日語", "韓語", "法語", "德語", "葡萄牙語"])},
    ]
    lists = {
        CURRENT: NF[:60],
        ORIGINAL: NF[10:50],
        DUBBED: NF[50:70],
        SUBTITLES: NF[10:140],
        # 原音：日語 22 張、韓語 18 張（同 page-languages.json）、法語 3 張。
        90000100: list(range(81090, 81112)),
        90000101: list(range(81112, 81130)),
        90000102: NF[20:23],
        # 配音：英語 5 張。
        90000200: NF[100:105],
        # 字幕：繁體中文 15 張。
        90000300: NF[40:55],
    }
    with open(os.path.join(HERE, "languages.json"), "w", encoding="utf-8") as f:
        json.dump({"current": CURRENT, "kinds": kinds, "lists": {str(k): v for k, v in lists.items()}}, f, ensure_ascii=False, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
