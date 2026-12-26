# Y-ADS-REQ3B 驗收（issue #884，PR #886）

- **執行檔：** main `f10a126b` 的 release build。這個版本含 #886 的合併 `68f3c018`。
- **日期：** 2026-12-26
- **判定：** PASS。驗收 4、5 都照條件跑完，結果記在下面。驗收 4 只要求記錄，不要求每種設定都能播。

## 驗收 5：決定 222 播放檢查

方式：沒有設定 `OMNIPLAY_YT_ABR`，也沒有設定 `OMNIPLAY_YT_ADS`。`yt-play aqz-KE-bpKQ 20` 跑 2 次，用主 tree 的 `tools/headless.sh`。

| 模式 | 結束碼 | 畫面 | 媒體位元組 | part 46 |
|---|---|---|---|---|
| 登入 | 0 | `frames: shown=1139 dropped=7 (0.61%) span=19.61s` | 19574637 | 0 |
| 未登入 | 0 | `frames: shown=997 dropped=102 (9.28%) span=19.57s` | 19574637 | 0 |

- 2 次都是結束碼 0，也都有畫面，所以 PASS。
- 這時本機負載約 40。依決定 207 補充 2，丟幀率不當判定依據。

## 驗收 4：5 種 `OMNIPLAY_YT_ABR` 設定

方式：用真的登入資料，播沒有廣告的 `aqz-KE-bpKQ`（`yt-play aqz-KE-bpKQ 20`）。每種設定跑 1 次。`f38` 的第 1 次在送出 SABR 請求前，helper 就逾時了，所以多跑 1 次。

| 設定 | 結束碼 | 媒體位元組 | 請求的 abr 欄位 | part 46 | part 46 的子欄位 |
|---|---|---|---|---|---|
| 沒有設定 | 0 | 19574637 | `28,34,35,40` | 0 | － |
| `viewport` | 0 | 19574637 | `18,19,28,34,35,40` | 0 | － |
| `f38` | 1 | 0 | `28,34,35,38,40` | 5（每個回應都有） | `fields=1,1.1 detail=1:bytes:135,1.1:bytes:132` |
| `f72` | 0 | 19574637 | `28,34,35,40,72` | 0 | － |
| `viewport,f38,f72` | 1 | 0 | `18,19,28,34,35,38,40,72` | 5（每個回應都有） | `fields=1,1.1 detail=1:bytes:135,1.1:bytes:132` |

- 每種設定只加它對應的欄位：
  - `viewport` 加 18、19。
  - `f38` 加 38。
  - `f72` 加 72。
- 設定以後，log 有 `OMNIPLAY_YT_ABR: <名稱> on`。沒有設定時，沒有這一行。
- 有 `f38` 的 2 種設定，5 個回應都是：
  - `parts {"next_request_policy": 1, "protection_status": 1, "reload_player_response": 1, "skipped": 1}, media 0 bytes`
  - 第 5 個回應之後，log 是 `request failed: the server sent no data the tracks need`，結束碼 1。
- 沒有 `f38` 的 3 種設定都正常播放，沒有 part 46。
- 結論：part 46 只在請求有欄位 38 時出現。欄位 18、19、72 不會讓伺服器送 part 46。
- part 46 的內容是 1 個訊息：欄位 1 是 135 bytes，欄位 1 裡面的欄位 1 是 132 bytes。log 只有欄位編號、型別與長度，沒有內容。

### 畫面

| 設定 | 畫面 |
|---|---|
| 沒有設定 | `frames: shown=1109 dropped=47 (4.07%)` |
| `viewport` | `frames: shown=1067 dropped=65 (5.74%)` |
| `f72` | `frames: shown=944 dropped=117 (11.03%)` |

這時負載約 40，丟幀率不當判定依據。

### `f38` 的第 1 次

- log 是 `[ytbg] error: timeout`，接著是 `YouTube 元件失敗：omniplay-ytbg error: timeout`，結束碼 1。
- 這次沒有送出 SABR 請求，所以和欄位 38 無關。
- 第 2 次照同樣的設定重跑，結果是上表的 `f38` 那一列。

## 記錄範圍

log 在寫檔前就過濾。報告只記欄位編號、型別、長度、數量、狀態與影片 id，不記 cookie、token 與 part 46 的內容。
