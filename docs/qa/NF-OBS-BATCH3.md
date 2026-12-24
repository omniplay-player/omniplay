# qa 觀察：第 3 批（Q-VTT-TSMAP、第 75 項、第 76 項）

- **日期：** 2026-12-24 08:20～08:29
- **租約：** Q-VTT-TSMAP（Netflix），08:29 已歸還。
- **執行檔（第 69 項）：** main `09620026`，用 `git archive` 取出後 build（32989928 bytes）。包含 TD-VTT-TSMAP-LOG（`1fb6224a`）。
- **網頁（第 75、76 項）：** 9336 的 Chrome 開在 `tools/headless.sh` 裡，經 CDP 操作。做完回到 `about:blank`，用 `Browser.close` 關閉，沒有登出。
- **記錄規則：** 只記鍵名、型別、布林值、數量與語言代碼。不記片名、id 以外的帳號資料。不截圖。

## 結論

| 項目 | 結論 |
|---|---|
| 第 69 項：`X-TIMESTAMP-MAP` | 繁體中文與簡體中文的字幕檔都是 `[subs] tsmap none`，沒有這個表頭。字幕時間不需要偏移。和對話的時間差：量不到（見下方） |
| 第 75 項：提醒與片單 | 加入提醒會把片加入「我的片單」。取消提醒後，片還在片單裡。**還原沒有完成**：片單頁找不到這張卡片，片目前仍在「我的片單」 |
| 第 76 項：依語言瀏覽的選項 | 選項在原始 HTML 裡：內嵌的 `falcorCache.genres[<id>].subgenres[<n>]`，鍵 `id`、`name`、`languageCode`。打開選單時沒有送請求 |
| E123 | 第 69 項的播放沒有 E123，`license released` |

## 第 69 項：Q-VTT-TSMAP

- 片：影集 81205849 第 1 季第 16 集（81205866）。這集原本沒有進度：`[events] start position=0 ok`，從 0 秒開始。
- 指令：`tools/nflease.py run -- tools/headless.sh <main 執行檔> play 81205866`。字幕用預設的 `zh-Hant`。播 32 秒後按 `q`。
- 書籤：播前沒有進度。播後約 30 秒。
- 字幕選單：`關閉 zh-Hant zh-Hans en ja`。
- log：

| 字幕檔 | `tsmap` | 前 3 句的開始時間（ms） |
|---|---|---|
| `zh-Hant`（顯示中） | `[subs] tsmap none` | 74199、83166、84751 |
| `zh-Hans`（預先載入） | `[subs] tsmap none` | 74199、83166、84709 |

- 結束：`license released`，`[play] engine finished via=exit report_ms=0 release_ms=350`。沒有 E123。
- 這是 OBS-BATCH-1 網頁播放後第 1 次播放，沒有 E123。
- 和對話的時間差：量不到。
  - 第 1 句字幕在 74 秒，播放只有 32 秒。
  - qa 的播放是靜音（`OMNIPLAY_NO_AUDIO=1`，聲音送到 nfnull），聽不到對話。
- 字幕格式名稱（`webvtt-lssdh-ios8`）：log 沒有印，不確定。字幕檔是 WebVTT：TD-VTT-TSMAP-LOG 只在 WebVTT 印 `tsmap`。
- 判斷：沒有 `X-TIMESTAMP-MAP`，所以這個表頭不會造成偏移。字幕和對話是否同步，要另外用有聲音的方法確認。

## 第 75 項：提醒與「我的片單」

- 片：「最新」頁 falcor 中 `availability.isPlayable` 是 false、`inRemindMeList` 是 false、`queue.inQueue` 是 false 的第 1 部。`unplayableCause` 是 `NOT_AVAILABLE_FOR_ED`。
- 按之前：`DetailModal` 的 `isInPlaylist` 是 false，`isInRemindMeList` 是 false。按鈕 `add-to-remind-me`。

| 步驟 | 請求 | 回應的 `isInPlaylist` | 回應的 `isInRemindMeList` | 按鈕 |
|---|---|---|---|---|
| 1. 按鈴鐺 | `AddReminder`（200），接著 `UpdatePage` | true | true | `add-to-remind-me-added` |
| 2. 再按 1 次 | `RemoveReminder`（200），接著 `UpdatePage` | true | false | `add-to-remind-me` |
| 重新開詳細頁 | `DetailModal` | true | false | — |

- 結論：加入提醒會把片加入「我的片單」（`isInPlaylist` 從 false 變成 true）。取消提醒不會把片移出片單。
- 每次按完，falcor 的 `queue.inQueue` 讀不到（null）：詳細頁的狀態走 GraphQL，不更新 falcor。
- 提醒：已取消（`isInRemindMeList` 是 false）。
- **片單沒有還原：**
  - 詳細頁只有提醒鈕，沒有「我的片單」鈕。這部片還沒上線。
  - 「我的片單」頁有 6 排、29 張 `standard-card`。卡片的屬性沒有片子 id，用片名比對也找不到這張卡片。
  - 時間不夠，停止嘗試。這部片目前仍在「我的片單」。由 lead 決定還原的方法。

## 第 76 項：依語言瀏覽的選項

- 頁面：`/browse/original-audio`，原始 HTML 626263 字元，用 `Network.getResponseBody` 讀，沒有存檔。
- 畫面：2 個選單（`.dropdowns` 內 2 個 `.label`）。點開後有 69 個連結，網址的格式：`/browse/original-audio/<genreId>/<語言代碼>`，另有 `/browse/audio`、`/browse/subtitles`。語言代碼 26 種（例如 `yue`、`nan`、`zh`、`en`）。
- 點開選單時沒有送任何 GraphQL 或 Falcor 請求。
- 原始 HTML：
  - 沒有連結的網址字串（`/browse/original-audio/<數字>/<代碼>` 0 個）。
  - 26 種語言代碼都在 HTML 裡，位置是內嵌的 falcor 資料（`$type: atom`）。
- 位置：`window.netflix.falcorCache.genres`：

| genre | 子鍵 | `subgenres` 項數 | 每項的鍵與型別 |
|---|---|---|---|
| 81555714 | `subgenres` | 51 | `id`（atom，數字）、`name`（atom，字串）、`languageCode`（atom，字串） |
| 81586477 | `subgenres` | 51 | 同上 |
| 81586478 | `subgenres` | 51 | 同上 |
| 107548（目前的頁面） | `id`、`name`、`trackIds`、`requestId`、`listId`、`su` | — | 卡片清單（`su`），第 1 批第 72 項已記錄 |

- 3 個 genre 推測是「原音」「配音」「字幕」3 個選項，順序不確定 [不確定]。每個 `subgenres` 有幾項的 atom 沒有值（`undefined`），推測是 falcor 的長度或參照項 [不確定]。
- 選項的連結網址由用戶端用 `id` 或 `languageCode` 組成 [不確定]。
