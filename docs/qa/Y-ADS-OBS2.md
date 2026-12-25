# Y-ADS-OBS2：網頁用戶端在片頭廣告時送的 SABR 請求（qa）

- 日期：2026-12-25。
- 交接：lead `y-ads-obs2.md` 任務 2。
- 瀏覽器：CDP 9337，已登入的測試視窗。開始前右上角有頭像。
- 工具：
  - 請求 body 交給 main 的 `tools/sabr_req_fields.py`（#808，`68ea5bb3`）。輸出只有欄位編號、wire type、長度、itag、`player_time_ms`。
  - 回應 body 交給 qa 的 `sabrinfo`（只在 scratchpad，不在 repo）。輸出只有 media header 的 `video_id` 與 itag。
- 方法：
  - 用 CDP 的 `Network.requestWillBeSent` 取得 `videoplayback` POST 的 `postDataEntries`，直接交給工具，不存原始內容。
  - 同時每 300 ms 讀 1 次播放器是不是有 `ad-showing`。
- 記錄規則照決定 204：
  - 只記欄位編號、型別、長度、itag、影片 id、網址的路徑與參數名稱。
  - 不記 cookie、token、bytes 的內容。
  - 不截圖。

## 1. 載入次數

| 檔 | 影片 | 廣告 | 請求數 |
|---|---|---|---|
| h1 | `hSf_sSSortI` | 沒有 | 1 |
| a1 | `awUH8xkJlAw` | 2 則（`_rU8J24xOKw`、`tULTq0t-JR0`） | 5 |
| h2 | `hSf_sSSortI` | 1 則（`pejmxb_sykI`） | 4 |
| a3 | `awUH8xkJlAw` | 2 則（`_rU8J24xOKw`、`0eBCXWsks4s`） | 4 |
| h4 | `hSf_sSSortI` | 1 則（`lkXduQ_UIxU`） | 4 |

- 廣告的 id 來自回應的 media header。
- 有廣告的 4 次，請求的順序相同，見第 2 節。只有 a3 沒有帶 f2 的請求：最後 1 個請求在 21.1 s，正片在 32.1 s 開始。

## 2. 請求的順序（h4 為例）

「ad」是請求送出時播放器有沒有 `ad-showing`。

| # | 時間 | ad | 頂層欄位 | 請求的 itag | 回應的 media header |
|---|---|---|---|---|---|
| 1 | 1.5 s | 否 | f1、f5、f19 | 沒有 | 沒有（105 bytes） |
| 2 | 1.5 s | 否 | f1、f5、f16 ×20、f19 | f16：251 ×10、250 ×10 | 廣告 `lkXduQ_UIxU` 的 251、397（648289 bytes） |
| 3 | 7.0 s | 是 | f1、f5、f19 | 沒有 | 正片 `hSf_sSSortI` 的 251、398（8065030 bytes） |
| 4 | 20.0 s | 是 | f1、f2 ×2、f3 ×2、f5、f19 | f2：251、398；f3：251 等 | 沒有（143 bytes） |

- 播放器的狀態變化：
  - 1.6 s：開始播廣告。
  - 12.1 s：廣告暫停。
  - 20.0 s：開始播正片。
- 第 4 個請求在正片開始前約 30 ms 送出。下一次讀狀態時，播放器已經切到正片。
- 2 則廣告的 a1：
  - 第 2 個請求帶回第 1 則廣告。
  - 第 3 個請求帶回正片。
  - 第 4 個請求（有 f16 ×20）帶回第 2 則廣告 `tULTq0t-JR0` 的 251、397。
  - 第 5 個請求有 f2、f3，回應 143 bytes。

## 3. 4 個問題

1. **廣告播放中，請求選哪個格式的 itag：廣告或正片？**
   - 廣告播放中的請求，大多沒有 f2（選的格式），也沒有 f3（已緩衝的範圍）。
   - 有 f16 的請求只列音訊 itag 251 與 250（20 個），沒有影片 itag，也沒有 f17。
   - 回應的格式由服務決定：廣告用 251 加 397 或 396，正片用 251 加 398。
   - 帶 f2 的請求只在廣告結束、切到正片前出現 1 次（a3 沒有），f2 是正片的 251 與 398。
   - 第 1 則廣告的分段，是在播放器顯示廣告前的第 2 個請求帶回來的。
   - 廣告播放中的請求會帶回正片的分段：h4 有 8065030 bytes，a1 有 1262488 bytes。
2. **欄位 21、24 有沒有出現？**
   - 18 個請求都沒有 f21，也沒有 f24。
3. **廣告播放中的 `player_time_ms` 是多少？**
   - 18 個請求的 f1.f28（`player_time_ms`）都是 0，包含廣告播放中與切到正片時的請求。
4. **廣告和正片用同一個網址嗎？**
   - 是同一個網址。18 個請求都是 `<edge>.googlevideo.com` 的 `/videoplayback`，參數有 40～42 個。
   - 參數名稱的差別只有 `ctier` 與 `pcm2cms` 會出現或不出現。它和廣告或正片無關，第 2 個請求也有。

## 4. 其他觀察

- f19（`StreamerContext`）的子欄位：
  - 第 1、2 個請求：f1（35 bytes）與 f2（10 bytes）。
  - 第 3 個請求起：f2 變成 92 bytes，多了 f5（86 bytes，子欄位 f1 varint 與 f2 82 bytes）。
  - f3 第 3 個請求是 0 bytes。第 4、5 個請求是 84 bytes。
  - f5 的長度和 #759 中 omniplay 收到的 context 更新相同（type 5，value 82 bytes）。
- 限制：
  - 播放器顯示「正片播放中」之後，qa 讀到的 `video.currentTime` 一直是 0。所以正片開始後有沒有繼續送請求，這次不能判斷。
  - 正片開始後到觀察結束（110～130 s）都沒有新的請求，正片的分段在廣告期間就已經收到。
  - 第 2 節的「正片開始後第 1 個請求」，用的是切到正片前約 30 ms 送出的請求。
