# Y-ADS-OBS8：網頁在廣告階段怎麼處理重取（#925，決定 227）

- 日期：2026-12-26
- 瀏覽器：lead 開的 9337（已登入）。用完已歸還 lead。
- 少宣告照 OBS5 第 1 輪（決定 214），分頁焦點用 `Emulation.setFocusEmulationEnabled`（OBS6）。
- omniplay 的對照：main `8bc85294` 的 release build，`OMNIPLAY_YT_ADS=1`，`hSf_sSSortI` 60 秒（`docs/qa/Y-ADS-RELOAD.md` 的同一組 log）。

## 結論

1. 網頁在廣告階段沒有收到 part 46。2 次有片頭廣告的載入，廣告階段的 SABR 回應都沒有 part 46，網頁也沒有重取。
2. 網頁的第 1 個 SABR 請求用正片的 config。回應只有 part 35、57、67，沒有媒體。第 2 個請求換成廣告的 config 與網址，就收到廣告的 media header。
3. omniplay 的第 1 個請求就用廣告 `player` 回應的網址，回應是 part 46。
4. 網頁的廣告階段請求，第 1、2 個的 f16 是空的。omniplay 的 f16 有 1 個 140。
5. 網頁的第 1、2 個請求，`streamer_context` 只有子欄位 1 與 2，欄位 2 的長度是 10。omniplay 的 PO token 長度是 128。

## 載入次數

| 影片 | 載入 | 片頭廣告 |
|---|---|---|
| `hSf_sSSortI` | 5 | 0 |
| `awUH8xkJlAw` | 2（第 1 輪 1 次，第 2 輪 1 次） | 2 |
| `LXb3EKWsInQ` | 5 | 0 |

有廣告的 2 次都是 `awUH8xkJlAw`：

- 第 1 輪：廣告從 1143 ms 到 46247 ms。
- 第 2 輪：廣告從 1141 ms 到 38575 ms。

時間是頁面的 `performance.now()`，從載入開始算。

## 第 1 項：`/youtubei/v1/player` 請求

每次載入，頁面的 `fetch` 都有 5 次 `/youtubei/v1/player`，時間約 2900～3300 ms，在廣告開始之後：

| 順序 | `videoId` 的類別 | `playabilityStatus` | 格式數 | `adPlacements` |
|---|---|---|---|---|
| 1 | 不明（回應沒有 `videoDetails`） | 沒有 | 0 | 0 |
| 2 | 不明 | 沒有 | 0 | 0 |
| 3 | 其他（不是正片，也不是廣告） | 2 個字的值 | 22 | 17 |
| 4 | 不明 | 沒有 | 0 | 0 |
| 5 | 廣告 | `OK` | 22 | 10 |

- 請求的內文讀不到（`ArrayBuffer`，長度 0）。所以 `reloadPlaybackContext` 有沒有帶，不能確認。
- 另 1 次載入（沒有廣告）用 CDP 的 Network 看 12 秒：沒有 `/youtubei/v1/player` 的網路請求，只有 `videoplayback`、`att/log`、`log_event` 與廣告的追蹤請求。上面 5 次可能不是經網路送出。
- 第 2 輪的廣告 `player` 回應（類別「廣告」）的影片 id，和實際播放的廣告影片 id 不同。實際播放的廣告，在廣告開始前沒有它的 `player` 請求。

## 第 2 項：廣告階段的 SABR 回應

第 1 輪（`awUH8xkJlAw`）：

| 請求 | 時間 ms | 回應的 part（種類：個數） | media header |
|---|---|---|---|
| S1 | 1028 | 35:1、57:1、67:1 | 沒有 |
| S2 | 1071 | 20:7、21:14、22:7、35:1、42:2、47:1、52:1、53:1、57:1、58:1 | 廣告 397、140 |
| S3 | 5344 | 20:10、21:49、22:10、35:1、42:2、47:1、52:1、53:1、58:1 | 正片 398、140 |
| S4 | 23584 | 沒有回應的 part | 沒有 |
| S5 | 23792 | 20:5、21:33、22:5、35:1、47:1、52:1、53:1、58:1 | 廣告 140、397 |
| S6 | 52823 | 20:2、21:3、22:2、35:1、47:1、52:1、53:1、58:1 | 正片 398、140 |

第 2 輪（`awUH8xkJlAw`）：

| 請求 | 時間 ms | 回應的 part（種類：個數） | media header |
|---|---|---|---|
| S1 | 1014 | 35:1、57:1、67:1 | 沒有 |
| S2 | 1053 | 20:9、21:52、22:9、35:1、42:2、47:1、52:1、53:1、57:1、58:1 | 廣告 140、397 |
| S3 | 1398 | 35:1、47:1、52:1、53:1、58:1 | 沒有 |
| S4 | 4604 | 20:2、21:4、22:2、35:1、47:1、52:1、53:1、58:1 | 廣告 397 |
| S5 | 5287 | 20:10、21:49、22:10、35:1、42:2、47:1、52:1、53:1、58:1 | 正片 140、398 |
| S6 | 13228 | 20:1、21:1、22:1、35:1、47:1、52:1、53:1、58:1 | 廣告 140 |
| S7 | 45011 | 20:2、21:3、22:2、35:1、47:1、52:1、53:1、58:1 | 正片 140、398 |

2 輪都沒有 part 46。2 輪的 S1 都有 part 67，其他請求沒有。

## 第 3 項：廣告階段的 SABR 請求

「長度」是位元組數。同一個欄位出現多次時，依序列出。

第 1 輪：

| 請求 | 最上層欄位與長度 | `streamer_context` 子欄位與長度 | `sabr_contexts` type | config 前 8 碼 | 網址前 8 碼 |
|---|---|---|---|---|---|
| S1 | 1:170、5:1411、19:51 | 1:35、2:10 | 沒有 | `f8072f22`（和正片的 S3 相同） | `fdba6a44` |
| S2 | 1:165、5:1266、19:51 | 1:35、2:10 | 沒有 | `720bde2c`（不同） | `6650b450` |
| S4 | 1:169、5:2300、16:77/63/75/65、19:216 | 1:35、2:85、5:86 | 5 | `7105c4e3`（不同） | `53031345` |
| S5 | 1:168、2:77/14、5:2300、16:77/63/75/65、19:351 | 1:35、2:85、3:132、5:86 | 5 | `7105c4e3`（相同） | `b7390efc` |

第 2 輪：

| 請求 | 最上層欄位與長度 | `streamer_context` 子欄位與長度 | `sabr_contexts` type | config 前 8 碼 | 網址前 8 碼 |
|---|---|---|---|---|---|
| S1 | 1:171、5:1411、19:51 | 1:35、2:10 | 沒有 | `629ca815`（和正片的 S5 相同） | `6fb161cc` |
| S2 | 1:167、5:1378、19:51 | 1:35、2:10 | 沒有 | `e838b233`（不同） | `7083a811` |
| S3 | 1:167、2:14/28、3:42/28/28、5:1378、19:316 | 1:35、2:10、3:84、5:86/85 | 5、5 | `e838b233`（相同） | `662591c4` |
| S4 | 1:168、2:14/28、3:42/28、5:1378、19:391 | 1:35、2:85、3:84、5:86/85 | 5、5 | `e838b233`（相同） | `f7e514ed` |
| S6 | 1:167、2:14/28、3:42/28、5:1378、19:391 | 1:35、2:85、3:84、5:86/85 | 5、5 | `e838b233` | `7db3ce83` |

- 網頁的最上層欄位只有 1、2、3、5、16、19。`unsent_sabr_contexts`（子欄位 6）在 2 輪都沒有。
- 每個請求的網址前 8 碼都不同。
- 第 1、2 個請求：
  - 子欄位 2（PO token）的長度是 10，到後面的請求才變成 85。
  - 沒有子欄位 3（`playbackCookie`），也沒有 `sabr_contexts`。
- f16：第 1 輪 S4、S5 有 4 個項目。其他廣告階段的請求都沒有 f16。

omniplay 的對照（`hSf_sSSortI`）：

| 項目 | omniplay | 網頁 |
|---|---|---|
| 第 1 個請求的 config | 廣告 `player` 回應的網址與 config | 正片的 config |
| 第 1 個請求的回應 | part 46、context update（type 5，80 bytes） | part 35、57、67，沒有媒體 |
| f16 | 1 個（140） | 第 1、2 個請求沒有 |
| f17 | 沒有 | 沒有 |
| PO token 長度 | 128（`po_tokens lens=[128]`） | 第 1、2 個請求是 10，之後是 85 |
| `ClientAbrState` 的欄位 | 28、34、35、40 | 沒有逐一解開，不能比較 |

omniplay 的下列項目，log 沒有記，不能比較：

- 最上層欄位的清單與長度。程式碼的定義有 1、2、3、5、16、17、19，log 沒有記哪些有送出。
- `streamer_context` 的子欄位與長度（`playbackCookie`、`sabr_contexts` 的 type、`unsent_sabr_contexts`）。
- `videoPlaybackUstreamerConfig` 的前 8 碼。
- 網址的前 8 碼。

只有網頁有的最上層欄位：沒有。網頁的欄位都在 omniplay 的定義裡，但 omniplay 實際送了哪些欄位不能確認。

## 第 4 項：重取前後的差別

網頁沒有重取，不能比較。

網頁從 S1 換到 S2 時：

- config 換成廣告的 config（前 8 碼不同），網址不同。
- 最上層欄位一樣是 1、5、19。欄位 1 少 4～5 個位元組，欄位 5 的長度改變（第 1 輪 1411 變 1266，第 2 輪 1411 變 1378）。
- `streamer_context` 不變（1:35、2:10）。

omniplay 重取前後的比較，見 `docs/qa/Y-ADS-RELOAD.md`：網址改變（`url_changed=yes`），f16 一樣是 1 個 140，`abr fields` 不變。其他欄位的 log 沒有記，不能比較。

## 第 5 項：廣告則數

- 第 1 輪：廣告的 config 有 2 個（`720bde2c`、`7105c4e3`），各有廣告的 media header（397、140）。廣告 2 則。這一輪沒有分開記廣告影片 id 的序號。
- 第 2 輪：廣告的 media header 都是同 1 個廣告影片 id（140、397），廣告 1 則。
- 正片的 `ytInitialPlayerResponse` 的 `adPlacements` 有 4 個項目（2 輪都是）。
- 另 1 次載入（沒有廣告）讀 `adPlacements` 的種類，有 5 個項目：
  - 第 1 個是 `AD_PLACEMENT_KIND_START` 加 `clientForecastingAdRenderer`。
  - 其他是 `AD_PLACEMENT_KIND_MILLISECONDS` 或 `AD_PLACEMENT_KIND_END` 加 `adBreakServiceRenderer`。
  - 這些項目都沒有 `externalVideoId`、`videoId`、`playerVars` 或 `streamingData`。

## 第 6 項：沒有影片 id 的廣告項目

omniplay 的 `ad2 ... no video id`，項目裡有 9 種 renderer：`aboutThisAdRenderer`、`adBadgeRenderer`、`adDurationRemainingRenderer`、`adHoverTextButtonRenderer`、`adInfoRenderer`、`adSlotRenderer`、`buttonRenderer`、`inPlayerAdLayoutRenderer`、`playerOverlayLayoutRenderer`。

網頁的觀察：

- 片頭廣告的位置是 `clientForecastingAdRenderer`（只有預告），沒有影片 id。
- 實際播放的廣告，在廣告開始前沒有 `player` 請求。網頁的 S1 回應有 part 67，下一個請求就用廣告的 config。廣告的 config 可能來自 SABR 的回應（part 57 或 67）。這一點沒有解開 part 的內容，不能確認。

## 記錄規則

依決定 204：

- 只記欄位號碼、長度、part 種類與個數、itag、時間、SHA-256 前 8 碼與影片 id 的類別。
- 不記 cookie、token、網址的參數值與 config 的內容。
- 沒有截圖，沒有存影音資料，沒有跳過廣告。
