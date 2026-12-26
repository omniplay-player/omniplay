# qa：DEF-YT-SKIP-UNLISTED-MID（#1002，PR #1004）

- 日期：2026-12-26
- 版本：main bc35d8d1（release build）

## 1. 決定 222 播放檢查

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 | `dropped: unknown-video` |
|---|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1152 | 6（0.52%） | 0 |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1153 | 4（0.35%） | 0 |

判定：通過。

## 2. 帳號實測：片中廣告按略過

- 方法：已登入，`OMNIPLAY_YT_ADS=1`，`yt-play ykSHce1y3xQ 250`。腳本每 2 s 按 1 次 Enter（廣告中是略過，沒有廣告時不做事）。最多 3 次，有片中廣告就停。
- 已登入播放會改變帳號在這部影片的觀看位置。播放前沒有記下原本的位置。

| 次 | 片頭 | 113.566 s | 204.500 s | 結束碼 |
|---|---|---|---|---|
| mid-1 | 廣告 `via=ended` | `play_on` | `play_on` | 0 |
| mid-2 | 廣告 `via=ended` | `play_on` | `ads n=1`，按略過 | 0 |

mid-2 的片中廣告：

| log | 說明 |
|---|---|
| `midroll pos=204500: the video stops, ads=1` | 正片在 204.501 s 停下 |
| `media header: video ad2 ...` | 播片中廣告 |
| `ad stage over via=skip`（t=218.009） | 播了 5.88 s 後略過 |
| `midroll pos=204500: the video goes on at 204500 ms` | 正片從 204.5 s 接著播 |
| `frames: shown=1053 dropped=0 span=43.86s` | 接著播了 43.86 s，到播放時間結束 |

- 沒有 `ads stop`，沒有停止整部片。
- 這次略過後沒有收到清單外的分段（log 沒有 `dropped: unknown-video`）。所以「略過後丟掉清單外分段」的路徑沒有實際走到，由 PR 的單元測試確認。
- 判定：通過。
