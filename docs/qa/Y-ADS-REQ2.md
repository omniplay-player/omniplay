# qa 報告：Y-ADS-REQ2

- **Issue：** #846（PR #849，合併 `525751ca`）
- **執行檔：** main `61c52c21`（含 #849），用 `git archive` 取出後 release build（`omniplay` 與 `omniplay-ytbg`）。
- **日期：** 2026-12-25
- **判定：** FAIL。3 部的請求都沒有 f18、f19。服務仍然送正片的 VP9，沒有送廣告的分段，3 部的結束碼都是 1。

## 方式

- `OMNIPLAY_YT_ADS=1`，用 `yt-play` 播 90 s。視窗用主 tree 的 `tools/headless.sh`。
- log 寫檔前先過濾查詢字串與長字串。

## 結果

| 影片 | 請求數 | `abr fields=` | 服務送的影片格式 | 廣告的 media header | 結束碼 | 畫面 |
|---|---|---|---|---|---|---|
| `hSf_sSSortI` | 7 | 請求 1、2：`28,34,35,40`。請求 3～7：`23,28,34,35,40` | 278（VP9 144p），7 次 `dropped: unknown-format` | 沒有 | 1 | 廣告與正片都沒有 |
| `awUH8xkJlAw` | 7 | 同上 | 278，7 次 `dropped: unknown-format` | 沒有 | 1 | 廣告與正片都沒有 |
| `LXb3EKWsInQ` | 7 | 同上 | 330（VP9 HDR），6 次 `dropped: unknown-format` | 沒有 | 1 | 廣告與正片都沒有 |

- 3 部的 `ads forecast` 都有 `real=2`。7 個請求都是 `phase ad1`。
- 所有 media header 都是正片（`video main`）：
  - 音訊 140 有 init（`track audio`），之後是 `buffered-ahead`。
  - 影片是 278 或 330。
- 3 部最後都是：
  - `request failed: the server sent no data the tracks need`。
  - 訊息「無法開始下載影片。請檢查網路後重新播放。」
- 結束不是因為廣告音訊 251。這次沒有收到廣告的分段。

## f18、f19

- 3 部的 21 個請求，`abr fields=` 都沒有 18、19。
- `src/youtube_open.rs` 的 `quality_hook` 會呼叫 `set_viewport`。可是 `yt-play` 在 `youtube_play::open` 的時候就送出這些請求，這時候還沒有建立 hook。
- 推測 `yt-play` 開播前的請求拿不到畫面大小。這是推論，程式沒有實測。

## `player_time_ms`

- 3 部的 21 個請求都是 `player_time_ms 0`、`engine 0 ms`。
- 沒有收到廣告的 init，所以照決定 213 第 4 點，沒有廣告的位置可以填。
- 還沒有收到廣告分段的情況，不能確認「廣告中從 0 遞增」。
