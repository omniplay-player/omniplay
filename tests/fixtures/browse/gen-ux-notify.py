#!/usr/bin/env python3
"""Generate notifications.json, notifications-9.json and notifications-read.json: the fake
notifications of the Netflix fake (UX-NOTIFY, REQ-UX-061, docs/design/UX-NOTIFY.md section 7).

All texts are made up. Pictures: the posters of gen.py. Run from anywhere:
python3 -I tests/fixtures/browse/gen-ux-notify.py

- notifications.json: 3 unread. Two have a title id (81000, 81001: titles of titles.json), one has
  none (it opens nothing). Used by default.
- notifications-9.json: 9 unread, to scroll the list (REQ-UX-061 (4)). The first has title id 81000.
- notifications-read.json: 3 notifications, `isRead` all true (no dot).
Another file: NFVIEW_FAKE_NOTIFICATIONS=<file name>.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))

TITLES = [81000, 81001, None]


def note(i, read, title_id):
    n = {
        "id": f"note-{i}",
        "isRead": read,
        "header": f"測試通知 {i}：這是第 {i} 則假的通知標題，字數多一點，用來檢查換行與刪節號",
        "body": f"虛構的內文 {i}。這段文字由產生器寫成，用來檢查通知清單的文字顯示、換行與兩行以內的刪節。",
        "image": f"posters/p{i % 10:02d}.png",
    }
    if title_id is not None:
        n["titleId"] = title_id
    return n


def write(name, items):
    with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
        json.dump({"notifications": items}, f, ensure_ascii=False, indent=1)
        f.write("\n")


write("notifications.json", [note(i + 1, False, t) for i, t in enumerate(TITLES)])
write("notifications-9.json", [note(i + 1, False, 81000 if i == 0 else None) for i in range(9)])
write("notifications-read.json", [note(i + 1, True, t) for i, t in enumerate(TITLES)])
