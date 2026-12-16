#!/usr/bin/env python3
"""Fake profiles of the Netflix fake (P2): profiles.json, titles-profiles.json and one home file
per profile. Run from this directory: python3 gen-profiles.py

- 4 profiles: the first one is the profile of the fake session at start and keeps home.json
  (the home of every earlier test). One has a PIN, one is a kids profile.
- The other profiles have homes with titles of their own (ids 82000 and up, not in home.json),
  so a switch shows no title of the profile before it.
- The PIN is fake test data. It is only in this file and in profiles.json.
"""
import json

PROFILES = [
    {"id": "FAKEPRF-A1", "name": "小明", "kids": False, "pin": None, "home": "home.json", "search": "all"},
    {"id": "FAKEPRF-B2", "name": "家庭", "kids": False, "pin": None, "home": "home-profile-family.json"},
    {"id": "FAKEPRF-K3", "name": "兒童", "kids": True, "pin": None, "home": "home-profile-kids.json"},
    {"id": "FAKEPRF-P4", "name": "上鎖", "kids": False, "pin": "7395", "home": "home-profile-locked.json"},
]

GROUPS = {
    "home-profile-family.json": ("家庭", 82000, [("家庭推薦", "genre"), ("家庭片單", "queue")]),
    "home-profile-kids.json": ("兒童", 82100, [("兒童熱門", "trendingNow"), ("卡通", "genre")]),
    "home-profile-locked.json": ("上鎖", 82200, [("上鎖精選", "genre"), ("上鎖片單", "queue")]),
}
PER_ROW = 12


def main():
    titles = []
    for home, (tag, base, rows) in GROUPS.items():
        out_rows = []
        for r, (name, context) in enumerate(rows):
            items = []
            for i in range(PER_ROW):
                tid = base + r * PER_ROW + i
                titles.append({
                    "id": tid,
                    "kind": "movie",
                    "title": f"{tag}片 {r + 1}-{i + 1}",
                    "synopsis": f"虛構的測試電影，只在「{tag}」設定檔的首頁。",
                    "year": 2001 + i,
                    "maturity": "普遍級",
                    "runtime_s": 3600,
                    "poster": f"posters/p{(i + r) % 12:02d}.png",
                    "backdrop": f"backdrops/b{i % 3}.png",
                })
                items.append(tid)
            out_rows.append({"rank": r, "context": context, "name": name, "items": items})
        with open(home, "w", encoding="utf-8") as f:
            json.dump({"rows": out_rows}, f, ensure_ascii=False, indent=1)
            f.write("\n")
    with open("titles-profiles.json", "w", encoding="utf-8") as f:
        json.dump({"titles": titles}, f, ensure_ascii=False, indent=1)
        f.write("\n")
    with open("profiles.json", "w", encoding="utf-8") as f:
        json.dump({"profiles": PROFILES}, f, ensure_ascii=False, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
