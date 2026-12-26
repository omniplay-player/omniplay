# Y-ADS-RELOAD（#925）驗收

- 日期：2026-12-26
- 執行檔：main `8bc85294` 的 release build（#927 合併後）
- 驗收 1～4 由 CI 與審查確認。qa 做驗收 5、6、7。

## 驗收 5：決定 222 播放檢查 PASS

沒有設定 `OMNIPLAY_YT_ADS`，`yt-play aqz-KE-bpKQ 20`：

| 帳號 | 結束碼 | frames | media bytes | part 46 |
|---|---|---|---|---|
| 登入 | 0 | `shown=1150 dropped=5 (0.43%)` | 19574637 | 0 |
| 未登入 | 0 | `shown=1156 dropped=1 (0.09%)` | 24481034 | 0 |

## 驗收 6：記錄

- 設定：`OMNIPLAY_YT_ADS=1`，沒有設定 `OMNIPLAY_YT_ABR`，`yt-play <id> 60`。
- 影片：`hSf_sSSortI`、`awUH8xkJlAw`、`LXb3EKWsInQ`、`ykSHce1y3xQ`、`xJZB4cPOQTw`。
- 每部影片登入與未登入各 10 次，合計 100 次。每次都沒有廣告的 media header，所以每部都跑滿 10 次。

100 次的結果都相同：

1. 預告：`ads forecast_only=0 real=2 unknown=<N>`。
2. `ad2 player request not sent: the item has no video id`。第 2 則廣告的項目沒有影片 id，只送 `ad1` 的 `player` 請求，`playabilityStatus=OK`。
3. 廣告階段的請求：`phase ad1`，f16 是 1 個 140，沒有 f17。
4. 收到 part 46：
   - 30 次在回應 #1。
   - 70 次在回應 #2。這 70 次的回應 #1 只有 `context_update`、`next_request_policy`、`skipped`，`backoff_ms` 是 `Some(4800)`（62 次）或 `Some(4000)`（8 次）。
5. 重取 1 次：
   - `reload n=1 token_len=132`（50 次）或 `token_len=144`（50 次）。
   - `reload n=1 playabilityStatus=OK adPlacements=<N>`。
   - `reload n=1 url_changed=yes`。
6. 重取後的第 1 個請求，回應是 `SABR error type=sabr.media_serving_enforcement_id_error code=2`。重取後沒有再收到 part 46。
7. `ad stage error: 服務回報串流錯誤，已停止播放。`，畫面訊息是 `ADS_MSG`（「這部影片有廣告，播放器還不支援廣告」），結束碼 1。

| 項目 | 結果 |
|---|---|
| `reload` 的次數 | 每次 1 次 |
| 重取後還有沒有 part 46 | 沒有。重取後的第 1 個請求就收到 `media_serving_enforcement_id_error`（code 2） |
| 廣告的 media header 與 bytes | 100 次都沒有，廣告 0 bytes |
| 廣告的 `player` 請求數 | `ad1` 1 個。64 次在重取後再送 1 次 `ad1`，合計 2 個。`ad2` 都是「not sent」（項目沒有影片 id） |
| 廣告播完後正片有沒有開始 | 沒有。100 次都沒有正片的 media header |
| 結束碼 | 100 次都是 1 |
| 逾時 | 0 次 |

各影片的 `adPlacements`（重取後）：`hSf_sSSortI` 8、`awUH8xkJlAw` 4（1 次是 3）、`LXb3EKWsInQ` 1、`ykSHce1y3xQ` 56（1 次 15、1 次 78）、`xJZB4cPOQTw` 7。

## 驗收 7

重取後沒有「每個回應都是 part 46」的情形。重取後的回應是另一種錯誤：`sabr.media_serving_enforcement_id_error`（code 2）。廣告仍然沒有媒體資料。

和 #874 的差別：

- #874：每個回應都是 part 46，第 5 或第 6 個請求後 `request failed`，畫面顯示網路問題的提示。
- #925：重取 1 次後收到 SABR 錯誤，畫面顯示 `ADS_MSG`。

## 記錄規則

log 在寫檔前過濾網址參數與長字串。只記 id、欄位名稱、數量、長度與狀態。
