# YT-FILL-OBS：REQ-YT-092～094 網頁版觀察（qa）

- 日期：2026-12-25
- 交接：sa `yt-fill-sa.md` 的 qa 段。lead 開的 2 個 Chrome 測試視窗：
  - CDP 9337：已登入免費帳號。
  - CDP 9338：新的空設定檔，未登入。
- 方法：用 CDP 的 `Runtime.evaluate` 讀頁面狀態、`ytInitialPlayerResponse` 與 `ytInitialData`。操作只有導覽、按數字鍵跳轉、開關分頁。
- 記錄規則照決定 204：
  - 只記欄位路徑、型別、數字、布林、片名與 id。
  - 不記 cookie、token、文字內容。
  - 不截圖。
- 帳號設定：自動播放開關（`.ytp-autonav-toggle-button`）在 9337 是關閉的（`aria-checked=false`）。qa 沒有改它。

## 1. REQ-YT-092：播放清單的下一部

清單：`PL847A99EBC7C96530`（6 部），從第 5 部開始播：

| 序 | id | 片名 | 長度 |
|---|---|---|---|
| 5 | `fCHMYMj-_ik` | Sintel Chapter 5 | 1:29 |
| 6 | `Kxo5I-i94oU` | Sintel Chapter 6 | 3:29 |

每部按 `9` 跳到 90%，之後讓它自己播到結尾。

結果：

1. 第 5 部播完後，第 6 部直接開始：
   - 播完的時間點：t=19.0 s。
   - 下一部的時間點：t=19.27 s。取樣間隔 250 ms，所以中間的間隔不到 0.3 s。
   - 沒有倒數，沒有「取消」或「立即播放」按鈕（`.ytp-autonav-endscreen-countdown-overlay` 沒有顯示）。
   - 自動播放開關是關閉的，清單照樣接下一部。所以清單的接續和這個開關無關。
2. 最後 1 部（第 6 部）播完後：
   - 播放器停在結尾（`ended-mode`，`paused=true`）。
   - 顯示 3 個建議影片的縮圖（`ytp-modern-videowall-still` ×3），也顯示自動播放開關。
   - 沒有倒數，沒有自動跳到清單外的影片。結尾後觀察 45 s 都一樣。
3. 對照組，不在清單中的單一影片：`hPF3V6xeqdU`（1:00）。
   - 播完後的畫面和最後 1 部相同：3 個建議縮圖，其中 2 個是合輯（`listlabel-mix`），沒有倒數，30 s 內沒有換片。
   - 這個帳號的自動播放開關是關閉的，所以這次看不到清單外的自動播放倒數。
   - 要看倒數時，要把開關打開。這是改帳號設定，qa 沒有做。
4. `next` 回應中和清單有關的欄位（`contents.twoColumnWatchNextResults.playlist.playlist`）：
   - `currentIndex` number：從 0 開始。第 5 部是 4。
   - `localCurrentIndex` number：4。
   - `totalVideos` number：6。
   - `isInfinite` boolean：false。
   - `playlistButtons.menuRenderer.topLevelButtons[].playlistLoopButtonRenderer`：有 3 個 `states[]`。
5. `next` 也有 `contents.twoColumnWatchNextResults.autoplay.autoplay.sets[].autoplayVideo`（4 個）。
6. `next` 沒有倒數秒數的欄位：鍵名含 `countdown` 或 `countDown` 的欄位都沒有。

## 2. REQ-YT-093：續播位置

影片：`ES_jsbC0JRc`（797 s，已在觀看紀錄中）。

步驟：
1. 播放。
2. 按 `5` 跳到 50%（400 s），再播 30 s（430 s）。
3. 開 1 個新分頁，關掉原分頁。
4. 等一段時間後再開同一部。

| 第 2 次怎麼開 | 等待 | 開始位置 |
|---|---|---|
| 直接開 `watch?v=ES_jsbC0JRc`（沒有 `t`） | 5 s | 0.1 s |
| 直接開 `watch?v=ES_jsbC0JRc`（沒有 `t`） | 60 s | 0.1 s |
| 觀看紀錄項目的連結（`watch?v=…&t=430s`） | 30 s | 431.5 s |

結論：

- 直接開網址時，網頁版不續播。
- 這時 `player` 與 `next` 的回應都沒有續播位置。
  - 鍵名含 `resume`、`startTime`、`progress`、`percent`、`position`、`watched` 的欄位都找過。
  - 只有章節的 `watchEndpoint.startTimeSeconds`（46、133、344、571、702、747）。
  - 另外只有片尾畫面的 `endscreen.endscreenRenderer.startMs`（字串 782700）。
- 續播位置在觀看紀錄的 `browse` 回應（`/feed/history`）的影片項目中：

| 欄位（`lockupViewModel` 底下） | 型別 | 值 |
|---|---|---|
| `rendererContext.commandContext.onTap.innertubeCommand.watchEndpoint.startTimeSeconds` | number | 430（關閉時是 430.1 s） |
| `contentImage.thumbnailViewModel.overlays[].thumbnailBottomOverlayViewModel.progressBar.thumbnailOverlayProgressBarViewModel.startPercent` | number | 53（430／797＝54%） |

- 另外 2 次的值：
  - 關閉時 32.7 s：`startTimeSeconds` 是 32，`startPercent` 是 10。
  - 第 2 次直接開網址、只播幾秒就關：`startTimeSeconds` 是 4，`startPercent` 是 10。
- `startPercent` 在小的位置看到的都是 10，可能是最小值。
- 項目的連結（`a[href]`）帶 `t` 參數，值和 `startTimeSeconds` 相同（`430s`、`32s`）。
- 每次開啟都會改寫位置：只播幾秒就關，`startTimeSeconds` 會變成新的小值。
- 首頁與訂閱的項目有沒有同樣的欄位，這次沒有看。

## 3. REQ-YT-094（選做）：未登入時不同的欄位

同一部 `ES_jsbC0JRc`：9337（已登入）與 9338（未登入）各載入 1 次。比對 `ytInitialPlayerResponse`、`ytInitialData` 4～5 層內的欄位路徑。陣列只比第 1 個元素。

| 欄位 | 已登入 | 未登入 |
|---|---|---|
| `responseContext.mainAppWebResponseContext.loggedOut`（`player`、`next`、`browse` 都有） | `false` | `true` |
| `responseContext.mainAppWebResponseContext.datasyncId` | 有 | 沒有 |
| `responseContext.webResponseContextExtensionData.ytConfigData.sessionIndex`（`next`、`browse`） | 有 | 沒有 |
| `player` 的 `playabilityStatus.offlineability` | 有 | 沒有 |
| `player` 的 `streamingData.formats` | 有 | 沒有 |
| `player` 的 `messages[].mealbarPromoRenderer` | 沒有 | 有 |
| `player` 的 `streamingData.serverAbrStreamingUrl` | 有 | 有 |
| `player` 的 `adaptiveFormats` 數量 | 30 | 30 |
| `playabilityStatus.status` | `OK` | `OK` |
| 訂閱頁 `contents` 的 renderer | `richGridRenderer`、`lockupViewModel` ×100 | `backgroundPromoRenderer` ×1，0 部影片 |
| 觀看紀錄頁 `contents` 的 renderer | `lockupViewModel` ×104 | `messageRenderer` ×1，0 部影片 |
| 首頁的影片數 | 22～31 | 23～29（`adSlotRenderer` 3 個） |

- 判斷未登入最直接的欄位是 `loggedOut`，3 種回應都有。
- 未登入時，首頁不是空的。訂閱與觀看紀錄是空的，各有 1 個提示用的 renderer。
- `endscreen` 這次只在已登入一側看到。可能和載入時間有關，不列為差異。

## 4. DEF-YT-HOME-EMPTY（#784）的帳號狀態

結果已留言在 #784，摘要如下：

- 9337 已登入（`loggedOut=false`）。
- 首頁 31 部影片，訂閱 107 部影片。
- 觀看紀錄開著（104 個項目）。
- 網頁版的項目都是 `richItemRenderer` 包 `lockupViewModel`，沒有 `videoRenderer`。

## 5. 歸還

- 2 個視窗最後都停在首頁。
- 已通知 lead「CRED 歸還 YouTube REQ-YT-092～094」。
