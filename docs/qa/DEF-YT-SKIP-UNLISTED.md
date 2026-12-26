# qa：DEF-YT-SKIP-UNLISTED（#1000，PR #1001）

- 日期：2026-12-26
- 版本：main 5f048318（release build）
- 項目：決定 222 播放檢查

## 結果

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 | media_bytes | `dropped: unknown-video` |
|---|---|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1156 | 0（0.00%） | 19574637 | 0 |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1156 | 1（0.09%） | 19574637 | 0 |

- 2 次都沒有廣告（log 沒有 `ad_break` 與 `ad stage`），所以沒有走到丟掉清單外分段的路徑。
- 2 次的 log 都沒有 `dropped: unknown-video`。

## 判定

決定 222 播放檢查通過。
