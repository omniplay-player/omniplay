#!/usr/bin/env python3
"""Generate the YouTube fake of `omniplay browse --fake tests/fixtures/browse` (Y-UI).

Output (next to this file): youtube-home.json, youtube-more-*.json, youtube-subscriptions.json,
youtube-playlists.json, youtube-playlist-*.json, youtube-search.json, youtube-chips.json, youtube-channel-*.json, youtube-watch-*.json
(not vid-090 to vid-092: these are the playlist of Y-AUTOPLAY-NEXT), youtube-comments-*.json. Thumbnails are the
16:9 backdrops of gen.py, avatars are its posters (no logo, no brand colour). Every name and text is made up.
Some cards have no views or age, some no summary (the answer has them only sometimes).
Run from anywhere: python3 -I tests/fixtures/browse/gen-youtube.py
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
CHANNELS = ["山城手作", "夜市料理研究室", "Harbor Notes", "週末單車隊", "小島日記", "Quiet Lab"]
TITLES = [
    "在山城用柴火煮一鍋湯", "三十分鐘做完的夜市小吃", "Harbor Notes 港邊的一天", "週末單車環島第 3 天",
    "小島日記：下雨的早晨", "Quiet Lab 安靜的實驗室導覽", "把舊書桌改成工作台的過程，從拆解到上漆全部記錄下來",
    "清晨的菜市場散步", "手沖咖啡的 5 個常見錯誤", "老屋翻新：地板篇", "夜間單車路線規畫", "海邊露營的簡單晚餐",
    "Quiet Lab 第 2 集", "傍晚的港口", "雨天的陶藝教室", "山路上的早餐店", "週末市集採買清單", "小島的燈塔",
    "一個人的火鍋", "鐵道旁的小路",
]


# The pictures of the channels: the posters.
AVATARS = [f"posters/p{i:02d}.png" for i in range(len(CHANNELS))]


def card(n, ch=None, views=True, summary=False, length=None):
    i = n % len(TITLES)
    c = {
        "id": f"vid-{n:03d}",
        "title": TITLES[i],
        "channel": CHANNELS[(ch if ch is not None else n) % len(CHANNELS)],
        "channel_id": f"UCfake{(ch if ch is not None else n) % len(CHANNELS)}",
        "length": length if length is not None else 95 + n * 137 % 3600,
        "thumbnail": f"backdrops/b{n % 3}.png",
    }
    if views and n % 4 != 3:
        c["views"] = f"{(n * 7919) % 90 + 1} 萬次觀看"
        c["published"] = f"{n % 11 + 1} 天前"
    if summary:
        c["summary"] = f"這是第 {n} 部假影片的說明摘要，只用來檢查搜尋結果的版面。說明有兩行以上時會在第 2 行的結尾截斷，後面的字不會顯示出來。"
    return c


def face(c):
    """`c` with the picture of its channel, as the video cards of the home have it (Y-HOME-STYLE)."""
    return {**c, "avatar": AVATARS[CHANNELS.index(c["channel"])]}


def put(name, data):
    with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=1)
        f.write("\n")


# Home: 2 pages (12 + 8 cards). One card has no thumbnail: it is dropped (REQ-YT-065 (5)).
# The last card of the first page has no channel picture: its text starts at the place of the picture.
home = [face(card(n)) for n in range(1, 12)] + [card(12)]
home.insert(5, {"id": "vid-bad", "title": "缺欄位的卡片", "channel": "-", "length": 60})
# Members-only cards (UX-MEMBERS-DIM): shown only with `yt_members_only` = "dim" in settings.json.
home.insert(2, {**face(card(700)), "id": "vid-m01", "members_only": True})
# The chip bar (Y-HOME-CHIPS): 20 chips, the first one is the whole home. The cards of a chip are in
# youtube-chips.json under its token; chip 2 has a next page, chip 20 has no cards (it fails).
CHIPS = ["全部", "料理", "單車", "港口散步", "手作木工", "Quiet Lab", "露營", "老屋翻新", "咖啡", "陶藝", "市集", "鐵道",
         "最近上傳", "雨天的長片單", "燈塔", "早餐店", "Harbor Notes", "火鍋", "看過的影片", "給你的新內容"]
chips = [{"text": t, "token": f"chip{i}"} for i, t in enumerate(CHIPS, 1)]
chips[0] = {"text": CHIPS[0], "selected": True}
put("youtube-home.json", {"chips": chips, "cards": home, "next": "home2"})
of_chip = {f"chip{i}": {"cards": [face(card(n)) for n in range(200 + i * 10, 206 + i * 10)]} for i in range(2, 20)}
of_chip["chip2"]["next"] = "chip2b"
# A title of more than 3 lines (Y-HOME-STYLE): the last card of 雨天的長片單.
of_chip["chip14"]["cards"].append({**face(card(346)), "title": "雨天在家慢慢看的長片單：" + "，".join(TITLES[7:14])})
put("youtube-chips.json", of_chip)
put("youtube-more-chip2b.json", {"cards": [card(n) for n in range(400, 404)]})
put("youtube-more-home2.json", {"cards": [face(card(n)) for n in range(13, 21)]})
put("youtube-subscriptions.json", {"cards": [card(n, ch=n % 3) for n in range(30, 40)]})
put("youtube-playlists.json", {"playlists": [
    {"id": "PLfake1", "title": "週末單車路線", "count": 8, "thumbnail": "backdrops/b0.png"},
    {"id": "PLfake2", "title": "夜市料理", "count": 5, "thumbnail": "backdrops/b1.png"},
    {"id": "PLfake3", "title": "稍後再看的長片單：從山城到海邊的所有記錄", "count": 24},
    {"id": "PLfake4", "title": "Quiet Lab", "count": 3, "thumbnail": "backdrops/b2.png"},
]})
# PLfake1 (Y-PLAYLIST-MEMBERS): the videos 051, 052 and 057 are for members, in the cards and in the panel of the
# watch pages of the others.
MEMBERS = (51, 52, 57)
route = [{**card(n, ch=3), **({"members_only": True} if n in MEMBERS else {})} for n in range(50, 58)]
put("youtube-playlist-PLfake1.json", {"cards": route})
panel = [{k: c[k] for k in ("id", "title", "members_only") if k in c} for c in route]
for i, c in enumerate(route):
    if "members_only" not in c:
        put(f"youtube-watch-{c['id']}.json", {"description": "", "chapters": [], "related": {"cards": []}, "playlist": {"index": i, "total": len(route), "items": panel}})
put("youtube-playlist-PLfake2.json", {"cards": [card(n, ch=1) for n in range(60, 65)]})
# PLfake3: more than 3 screens of cards, to scroll (REQ-YT-110).
put("youtube-playlist-PLfake3.json", {"cards": [card(n) for n in [*range(70, 82), *range(120, 132)]]})
put("youtube-playlist-PLfake4.json", {"cards": [card(n, ch=5) for n in range(90, 93)]})
found = [card(n, summary=n % 3 != 2) for n in range(100, 110)]
found.insert(1, {**card(701, summary=True), "id": "vid-m02", "members_only": True})
put("youtube-search.json", {"cards": found, "next": "search2"})
put("youtube-more-search2.json", {"cards": [card(n, summary=True) for n in range(110, 114)]})


# The channel pages (Y-CHANNEL): youtube-channel-<id>.json, youtube-<params>.json for the first page of a tab.
# UCfake1: videos (30 + 30 + 6) and playlists (30 + 2). UCfake2: playlists only. UCfake3: no tab. The others
# (-default) have videos only, no name (the one of the link stays), no picture and no number of videos.
def of_channel(first, n):
    cards = [card(k) for k in range(first, first + n)]
    for c in cards:  # the service gives no channel name here
        del c["channel"], c["channel_id"]
    return cards


def tab(kind, title, params):
    return {"kind": kind, "title": title, "params": params}


def lists(first, n):
    return [{"id": f"PLfake{k % 4 + 1}", "title": f"{TITLES[k % len(TITLES)]}（第 {k} 輯）", "count": k * 3 + 2, "thumbnail": f"backdrops/b{k % 3}.png"} for k in range(first, first + n)]


put("youtube-channel-UCfake1.json", {
    "name": "夜市料理研究室", "avatar": "posters/p01.png", "handle": "@nightmarket-lab", "facts": ["1.2萬位訂閱者", "66 部影片"], "subscribed": True,
    "tabs": [tab("videos", "影片", "channel-videos1"), tab("playlists", "播放清單", "channel-lists1")],
})
put("youtube-channel-UCfake2.json", {
    "name": "Harbor Notes", "avatar": "posters/p02.png", "handle": "@harbor-notes", "facts": ["105位訂閱者"],
    "tabs": [tab("playlists", "播放清單", "channel-lists2")],
})
put("youtube-channel-UCfake3.json", {"name": "週末單車隊", "avatar": "posters/p03.png", "handle": "@weekend-ride", "facts": ["3位訂閱者"], "tabs": []})
put("youtube-channel-default.json", {"handle": "@fake", "facts": ["881位訂閱者"], "tabs": [tab("videos", "影片", "channel-videos0")]})
first = of_channel(500, 30)
first[1]["progress"] = 25
put("youtube-channel-videos1.json", {"cards": first, "next": "channel1b"})
put("youtube-more-channel1b.json", {"cards": of_channel(530, 30), "next": "channel1c"})
put("youtube-more-channel1c.json", {"cards": of_channel(560, 6)})
few = of_channel(600, 4)
few.insert(1, {**of_channel(702, 1)[0], "id": "vid-m03", "members_only": True})
put("youtube-channel-videos0.json", {"cards": few})
put("youtube-channel-lists1.json", {"playlists": lists(1, 30), "next": "channellists1b"})
put("youtube-more-channellists1b.json", {"playlists": lists(31, 2)})
put("youtube-channel-lists2.json", {"playlists": lists(1, 3)})


# The watch pages (Y-UI-WATCH): youtube-watch-<id>.json, youtube-watch-default.json and
# youtube-comments-<token>.json. A video without its own file uses the default one.
# The fields of the web layout (TD-YT-FAKE-WATCH) are those in the comment of `FakeYt`.
def related(first, n=10):
    return {"cards": [card(k) for k in range(first, first + n)]}


def sorts(token):
    """The sort menu: the first page of `token`, and youtube-comments-<token>new.json."""
    return [{"title": "熱門", "token": token, "selected": True}, {"title": "最新", "token": f"{token}new"}]


def newest(comments):
    """The pinned comment, then the others from new to old."""
    return sorted(comments, key=lambda c: ("pinned" not in c, int(c["published"].split()[0])))


def comment(n, likes=True):
    c = {
        "author": f"@觀眾{n:02d}",
        "text": f"這是第 {n} 則假留言。" + "內容長一點的留言會換行，用來檢查版面的高度計算。" * (n % 3),
        "published": f"{n % 9 + 1} 天前",
    }
    if likes and n % 2 == 0:
        c["likes"] = str(n * 3)
    if n % 5 != 4:  # some have no avatar
        c["avatar"] = f"posters/p{n % 12:02d}.png"
    return c


# vid-001: a 10 row description, 4 chapters, 2 pages of comments, more than 3 screens in both
# columns (REQ-YT-110). The timestamps are below row 3: the closed description has none.
TIMES = {5: "00:39 洗菜與切菜。", 6: "02:24 起鍋前的調味。", 7: "1:02:03 比影片長，不是連結。"}
put("youtube-watch-vid-001.json", {
    "description": "\n".join(f"說明第 {i} 行：" + TIMES.get(i, "這是假影片的說明，只用來檢查版面。") for i in range(1, 11)),
    "views": "觀看次數：903,417次",
    "date": "2026年12月24日",
    "relative_date": "2 天前",
    "tags": ["#夜市小吃", "#家常料理", "#三十分鐘"],
    "avatar": "posters/p00.png",
    "subscribers": "1.2萬位訂閱者",
    "subscribed": True,
    "comment_count": "13",
    "comment_sorts": sorts("c1"),
    "chapters": [
        {"start": 0, "title": "開場", "thumbnail": "backdrops/b0.png"},
        {"start": 130, "title": "準備材料", "thumbnail": "backdrops/b1.png"},
        {"start": 420, "title": "開始動手", "thumbnail": "backdrops/b2.png"},
        {"start": 1260, "title": "完成與心得", "thumbnail": "backdrops/b0.png"},
    ],
    "related": related(20, 20),
    "comments": "c1",
})
# vid-002: a 2 row description, no chapters, no comment section (so no comment count and no sort menu).
put("youtube-watch-vid-002.json", {
    "description": "短說明的第 1 行，00:39 出港。\n短說明的第 2 行，02:24 回港。",
    "views": "觀看次數：891,206次",
    "date": "2026年12月23日",
    "relative_date": "3 天前",
    "tags": ["#港口"],
    "avatar": "posters/p02.png",
    "subscribers": "105位訂閱者",
    "subscribed": False,
    "chapters": [],
    "related": related(40, 6),
})
others = related(60, 8)
others["cards"].insert(1, {**card(703), "id": "vid-m04", "members_only": True})
# The others: a 4 row description, no chapters, a comment section of one page.
put("youtube-watch-default.json", {
    "description": "這支影片沒有專屬的假資料。\n說明有 4 行，00:39 是時間戳。\n連結只顯示文字：https://example.com/a\n第 4 行，02:24 也是時間戳。",
    "views": "觀看次數：1,397次",
    "date": "2026年12月20日",
    "relative_date": "6 天前",
    "tags": ["#假影片", "#測試"],
    "avatar": "posters/p03.png",
    "subscribers": "3,480位訂閱者",
    "subscribed": False,
    "comment_count": "4",
    "comment_sorts": sorts("c3"),
    "chapters": [],
    "related": others,
    "comments": "c3",
})
# The channel of vid-001 pinned a comment and wrote one.
first = [comment(n) for n in range(1, 14)]
first[0]["pinned"] = f"已由「@{CHANNELS[1]}」設為置頂"
first[1].update(author=f"@{CHANNELS[1]}", by_channel=True, avatar="posters/p00.png", text="謝謝收看，調味的比例寫在說明裡。")
put("youtube-comments-c1.json", {"comments": first[:8], "next": "c2"})
put("youtube-comments-c2.json", {"comments": first[8:]})
put("youtube-comments-c1new.json", {"comments": newest(first)})
third = [comment(n) for n in range(20, 24)]
put("youtube-comments-c3.json", {"comments": third})
put("youtube-comments-c3new.json", {"comments": newest(third)})
