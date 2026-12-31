# Y-LIVE-OBS2：直播的廣告與格式觀察（qa，部分完成）

- issue：#1224。方法：`wt/lead-build/arch-yt-live-tech.md` 第 3 節。
- 日期：2026-12-31。
- 環境：網頁版 YouTube，未登入，一時瀏覽器（`cred_browser.py open anon`，9338）。用完已 close。不用租約。
- 只記影片 id、布林值、數量與廣告枠的種類名稱。不記網址、token、cookie。
- 讀取方式：每部開啟觀看頁後，唯讀取 `ytInitialPlayerResponse` 的 `videoDetails.isLive`、`microformat.liveBroadcastDetails.isLiveNow`、`endTimestamp` 與 `adPlacements`。等待 7 秒後讀取。

## 第 1 輪（更正版）

### 結論

- 第 1 步（確認是直播）：完成。23 部都是直播。
- 第 2 步（分廣告）：完成。23 部都有 `adBreakServiceRenderer` 類的觸發枠（`CUE_POINT_TRIGGERED`）。21 部另有開始的預測枠（`START`）。2 部只有觸發枠。
- 第 3 步以後：未做。見第 2 輪的「未做的項目」。

### 1. 確認直播

- 來源：YouTube 搜尋 `live news`（Live 篩選）取得 18 部。另加前次 Y-LIVE-OBS 的頻道 A 直播 5 部。共 23 部。
- 結果：23 部都是 `isLive` true、`isLiveNow` true，沒有 `endTimestamp`。
- 影片 id（23 部）：
  - 搜尋 18 部：`oF-D-UUxBww`、`53SxFKpbKDE`、`eHl63Anh3uo`、`vprH2Aip4y4`、`C96oohpWBGw`、`Jg6GSLBi8t4`、`bJFbfl7jbzk`、`s7ALhSSBses`、`XE6D-2_jpJs`、`Hw4zmCMmZpE`、`gAGOtL56X0c`、`KQhNZQ_Uag8`、`AoKXJKUimdM`、`VzS75VuvLxs`、`_AAADLNyS3Y`、`0Vf-I9I2VKA`、`7sLs8wWtcNE`、`Gd66yq0Qy8Q`。
  - 前次頻道 A 5 部：`EpMxRikak6c`、`95gWo9Ef8x4`、`eR35E3Lyx4s`、`8PnUycrXsV0`、`fJcdQ9uYoas`。

### 2. 廣告枠

- 種類（取 `renderer` 內的名稱）：
  - 開始的預測枠：`clientForecastingAdRenderer`（`AD_PLACEMENT_KIND_START`）。
  - 觸發的廣告枠：`adBreakServiceRenderer` 與 `getAdBreakUrl`（`AD_PLACEMENT_KIND_CUE_POINT_TRIGGERED`）。
- 逐部讀取 23 部的 `kind`：
  - 只有 `CUE_POINT_TRIGGERED`：`53SxFKpbKDE`、`7sLs8wWtcNE`（2 部）。
  - `START` 加 `CUE_POINT_TRIGGERED`：其餘 21 部。
- 沒有 1 部是「沒有廣告枠」。
- 前次 Y-LIVE-OBS 的 log `ads forecast_only=1 real=0` 只數了預測枠。實際的觸發枠存在。

### 3. 更正

- 第 1 輪的前一版寫「20 部」「18 部」「23 部」三種數字，且只讀了 2 部的種類。本版以 23 部為準，種類已逐部讀取。

## 第 2 輪（第 1、2 步，新聞以外的種類）

### 分類方式

- 種類依搜尋詞分，不依頁面標題。所有搜尋都加 Live 篩選（`sp=EgJAAUgB`）。
- 搜尋詞對應：
  - 音樂：`live music`。
  - 學校：`live university lecture`。
  - 政府：`live city government meeting`。
  - 太空與自然鏡頭：`live earth camera`。
  - 個人：`live study with me`。
- 未核對每部的頁面標題，因此種類只是搜尋分組。

### 結果

- 直播（`isLive` 與 `isLiveNow` 都是 true）共 25 部。`lV6gBTH5xd4` 因沒有 `isLive` 欄位，不是直播，不列入。
- 廣告枠：
  - 沒有任何枠（`adPlacements` 為空）：8 部。
  - 只有 `CUE_POINT_TRIGGERED`：2 部。
  - `START` 加 `CUE_POINT_TRIGGERED`：15 部。

| 種類 | 影片 id | 直播 | 廣告枠的種類 |
|---|---|---|---|
| 音樂 | `rOhRqSSqL8E` | 是 | 無 |
| 音樂 | `QjalS1AMSkU` | 是 | START、CUE |
| 音樂 | `skuoYOUOkxE` | 是 | START、CUE |
| 音樂 | `eiA8OTpZBXQ` | 是 | 只有 CUE |
| 學校 | `8vaOW_2EpLc` | 是 | 無 |
| 學校 | `AmIwjHLfxJM` | 是 | 無 |
| 學校 | `CxI4rdY3G6U` | 是 | START、CUE |
| 學校 | `XuB2bpA80sE` | 是 | START、CUE |
| 學校 | `IzqESLaHsdM` | 是 | START、CUE |
| 政府 | `g-VhekwNE9I` | 是 | 無 |
| 政府 | `Nw4Kjhe3bCY` | 是 | 無 |
| 政府 | `9u4QOxCOLyk` | 是 | START、CUE |
| 政府 | `ocw4t_lvDcU` | 是 | 無 |
| 太空與自然鏡頭 | `ZxCeWQ3Lcig` | 是 | START、CUE |
| 太空與自然鏡頭 | `IONwBYLZ15E` | 是 | START、CUE |
| 太空與自然鏡頭 | `fG1qW6z7hwU` | 是 | START、CUE |
| 太空與自然鏡頭 | `rvtygG4n6ew` | 是 | START、CUE |
| 太空與自然鏡頭 | `LAo1ww3zkkQ` | 是 | START、CUE |
| 個人 | `i-uQAptlrIU` | 是 | START、CUE |
| 個人 | `S1BISsNrckQ` | 是 | START、CUE |
| 個人 | `x3_2tIJ7TEY` | 是 | START、CUE |
| 個人 | `aTEfKIyqd34` | 是 | START、CUE |
| 個人 | `jeXQd98CAYk` | 是 | 無 |
| 個人 | `UwAHK2klkLU` | 是 | 無 |
| 個人 | `2gGGojVJ__o` | 是 | 只有 CUE |

- 每個種類都有 3 部以上的直播。
- 沒有廣告枠的 8 部：`rOhRqSSqL8E`、`8vaOW_2EpLc`、`AmIwjHLfxJM`、`g-VhekwNE9I`、`Nw4Kjhe3bCY`、`ocw4t_lvDcU`、`jeXQd98CAYk`、`UwAHK2klkLU`。
- 這些「無枠」只表示頁面載入時 `adPlacements` 為空。還沒有播放，不能判定這些直播播放時完全沒有廣告。

## 第 2 輪第 3 步（無廣告枠的 2 部）

- 依 #1224 最新留言（pm，依 lead 的指示）：改用 `g-VhekwNE9I`（政府）與 `8vaOW_2EpLc`（學校）。
- 開啟：`cred_browser.py open anon --task Y-LIVE-OBS2 --play --minutes 60`，連接埠 9338。播放只用頁面的 `video` 元素，靜音。
- 觀察程式只記請求的主機與路徑（不含查詢字串）、請求數、狀態碼與播放器狀態的變化。紀錄檔只放在 scratchpad，不進 repo。
- 讀取的項目：`ad-showing` 的 class、錯誤元素的有無、`video` 的 `paused`、`readyState`、`currentTime`。
- `Network` 記錄只包括 `Network.enable` 之後的請求。

### 結果

| 影片 id | 種類 | 計畫時間 | 實際播放 | 播放器狀態 |
|---|---|---|---|---|
| `g-VhekwNE9I` | 政府 | 600 秒 | 約 50 秒 | 約 50.4 秒出現錯誤，`paused` true，`readyState` 0，`currentTime` 0 |
| `8vaOW_2EpLc` | 學校 | 100 秒 | 約 51 秒 | 約 51.4 秒出現錯誤，`paused` true，`readyState` 0，`currentTime` 0 |

- 兩部都在約 50 秒時出現播放錯誤（與前次 Y-LIVE-OBS 的現象相同）。兩部的播放都沒有到 10 分鐘。依 #1224 的規則，不硬播。
- 兩部都在出現錯誤前沒有 `ad-showing`。
- 第 1 次計畫 600 秒的紀錄（`g-VhekwNE9I`）：請求計數為 `videoplayback` 20、heartbeat 5、其他廣告或統計 24、其他 273。`player/heartbeat` 在約 3.6、18.7、33.7、48.8 秒有 POST，狀態碼都是 200。
- 第 2 次 100 秒紀錄（`8vaOW_2EpLc`）：heartbeat 的 POST 有 5 次，狀態碼 200。
- 只有 `ad_or_stats` 的請求（`pagead`、`api/stats`、`ptracking`），沒有 `player/ad_break` 的請求。
- 沒有出現 `CUEPOINT_LIST`。這裡只記錄到錯誤發生前的約 50 秒，沒有 CUEPOINT 的紀錄。
- `currentTime` 在約 8 秒時是 46805 或 46796，這是直播的 DVR 位置，不是影片秒數。

### 未做

- 10 分鐘播放（兩部都在約 50 秒失敗）。
- CDP 的 `videoplayback` POST 內文與 SABR 解碼（需要 `src/youtube_sabr.rs` 的工具，本輪未執行）。
- 每筆 CUEPOINT 的逐列紀錄、格式 5 項，因為沒有播到 CUEPOINT。
- 延長規則（0 筆 CUEPOINT 或 0 次廣告時延長 1 次，每部 30 分鐘）：因為播放在約 50 秒失敗，無法判定 0 筆是否為真。依 pm 的指示，不寫結論。
- 錯誤的原因未找到。Chrome 的錯誤細節沒有記錄，只記了 `.ytp-error` 元素的有無。

## 第 2 輪第 3 步的重做（已登入）

- 依 `wt/lead-build/lead-obs2-50s.md` 第 2.1 節，用已登入的測試瀏覽器。已登入：是。開啟：`cred_browser.py open youtube --task Y-LIVE-OBS2 --play --minutes 60`，連接埠 9337。關閉：完成後用 `close 9337`。
- 不用租約（YouTube）。播放只用頁面的 `video` 元素，靜音。未改任何瀏覽器參數。
- 先重讀 `isLive`、`isLiveNow` 與 `adPlacements`。兩部都是 `isLive` true、`isLiveNow` true，`adPlacements` 為空，與未登入時相同。
- 依 pm 的 #1224 留言（triage 建議 1），每次狀態改變時記：`.ytp-error` 文字、`video.error.code`、`playabilityStatus` 的 status 與 reason，以及最後 5 個 `videoplayback` 的時間與狀態碼。只讀，不改參數。

### 結果

| 影片 id | 種類 | 計畫時間 | 實際播放 | 播放器狀態 |
|---|---|---|---|---|
| `g-VhekwNE9I` | 政府 | 600 秒 | 600.5 秒，完整播完 | 沒有錯誤（`err` false、`vErr` null）|
| `8vaOW_2EpLc` | 學校 | 600 秒 | 600.8 秒，完整播完 | 沒有錯誤（`err` false、`vErr` null）|

- 兩部都沒有 `ad-showing`，沒有 `player/ad_break` 請求。
- `playabilityStatus` 的 status 是 `OK`，reason 為空。
- 最後 5 個 `videoplayback` 的狀態碼都是 200。
- `g-VhekwNE9I`：`videoplayback` 132 次，heartbeat 41 次，統計與廣告請求（`ad_or_stats`）86 次。
- `8vaOW_2EpLc`：`videoplayback` 129 次，heartbeat 41 次，統計與廣告請求 87 次。
- heartbeat 的 POST 都回 200。請求時間約每 15 秒一次，從 1.2 秒開始，最後一次約 590.5 秒（`g-VhekwNE9I`）。
- 兩部的 `ad_or_stats` 請求都是 `pagead`、`api/stats` 與 `ptracking`，都回 204 或 200。

### 這次能判定與不能判定的事

- 已登入的瀏覽器在 600 秒內沒有失敗。前次在未登入、暫時設定檔的 anon 瀏覽器約 50 秒失敗。這次的結果與「未登入」有關，這一點由 triage 條件判斷，還不能確定是哪一個條件造成。依 pm 的規則，這一項的結論交 lead。
- 甲（無廣告枠的直播，3 分鐘內沒有 CUEPOINT）：本次只觀察到「沒有 `ad-showing`」與「沒有 `player/ad_break` 請求」。沒有解碼 `videoplayback` 的 POST 內文，因此沒有看到 `CUEPOINT_LIST`。這只是間接的證據，不能等同沒有 CUEPOINT。甲的結論交 lead。
- 因為沒有觀察到 CUEPOINT，延長規則（0 筆 CUEPOINT 或 0 次廣告時延長 1 次）不適用。
- CDP 的 `videoplayback` POST 內文與 SABR 解碼、每筆 CUEPOINT 的逐列紀錄、格式 5 項，都未做。

## 第 3 步：CUEPOINT 解碼與 heartbeat（已登入，pm #1224 最新留言）

- 同 2 部、已登入的瀏覽器（9337），每部 600 秒。兩部都沒有廣告枠（`adPlacements` 為空）。
- 解碼方法：`videoplayback` 的 POST 內文與回應內文，由 CDP 取得後，經 stdin 傳給 scratch 解碼程式。解碼程式呼叫 `src/youtube_sabr.rs` 的 `ResponseReader`（回應）。請求內文用 `src/youtube_sabr.rs` 的 protobuf 欄位掃描（請求）。內文只在記憶體中，沒有寫入任何檔案。解碼程式在 repo 外，不進 repo。
- 解碼程式只印出下列項目：
  - part 種類與數量。
  - `CUEPOINT_LIST` 的 cue 數與逐列（時間、type、event、total_duration_sec、daiType）。
  - 請求的頂層欄位號碼。
  - `client_abr_state` 內的欄位 21 與 24 的值。
- 不印出 cookie、token、playbackCookie 或 PO token。

### 結果

| 影片 id | 種類 | 播放（秒） | 請求（組） | 回應（組，解碼成功） | `CUEPOINT_LIST` | `ad_break` | `ad-showing` | heartbeat |
|---|---|---|---|---|---|---|---|---|
| `g-VhekwNE9I` | 政府 | 603.1 | 124 | 124 | 0 | 0 | 0 | 41 次，約每 15.0 至 15.1 秒，第一次 1.5 秒 |
| `8vaOW_2EpLc` | 學校 | 603.2 | 122 | 122 | 0 | 0 | 0 | 41 次，約每 15.0 至 15.1 秒，第一次 1.8 秒 |

- 兩部都沒有解碼錯誤（`DEC_FAIL`、`NO_BODY`、`NO_POST` 都是 0）。
- 回應內的 part 種類：`STREAM_PROTECTION_STATUS`、`FORMAT_INIT_METADATA`、`NEXT_REQUEST_POLICY`、`MEDIA_HEADER`、`MEDIA`、`MEDIA_END`，另有未解碼的 part 種類 31、45、47、52、53。沒有種類 69（`CUEPOINT_LIST`）。
- 作廢（見第 4 步）：本節的請求欄位結果（頂層只有欄位 1、約 2312 bytes、沒有欄位 21 與 24）是用 CDP 的 `postData` 字串取得的。這個字串已損壞，欄位 1 的長度超過整個內文。不可以用。

### 判定的範圍

- 甲（3 分鐘內沒有 CUEPOINT）：兩部各 10 分鐘內都沒有 `CUEPOINT_LIST`（有解碼），也沒有 `ad_break` 請求與 `ad-showing`。結論交 lead。
- 延長規則不適用：這兩部沒有廣告枠，規則只對有廣告段的直播。
- 第 1 次（修正前）的解碼紀錄也是 0 筆 `CUEPOINT_LIST`，但那次的解碼器在 0 筆的清單時不印出任何行。第 2 次（修正後）的紀錄才能確認 0 筆。
- 格式 5 項與逐列 CUEPOINT 的時間（沒有 CUEPOINT 可以列）不適用。

## 第 4 步：開工前確認（lead 第 7.2 節，5 項）

- 瀏覽器：已登入，`cred_browser.py open youtube --task Y-LIVE-OBS2`，連接埠 9337。用完關閉。
- omniplay：main `c2fecb00` 建置，輸出在 `/var/tmp/omniplay-build/qa/main-c2fecb00/release/`。執行方式：`tools/headless.sh <omniplay> yt-play <id> 20`。

### 確認結果（5 項）

| 條件 | `g-VhekwNE9I` | `8vaOW_2EpLc` |
|---|---|---|
| 1. 播放前網頁的 `isLive` 與 `isLiveNow` 都是 true | 通過 | 通過 |
| 2. log 有 `mode=login` | 通過 | 通過 |
| 3. log 有 `[youtube_play] selected video itag=` | 通過 | 通過 |
| 4. log 沒有 `ads stop` | 通過 | 通過 |
| 5. log 沒有 `ads` 行，或只有 `real=0 breaks=0 unknown=0` | 通過（沒有 `ads` 行） | 通過（沒有 `ads` 行） |

- 5 項都通過，兩部都是。
- 播放本身失敗：兩部在第 5 個 `sabr request` 之後都回報「the server sent no data the tracks need」，之後顯示「無法開始下載影片」，`yt-play` 結束碼 1。依 lead 的規則，這不影響確認。這是另一項觀察，交 lead 與 triage。

### 請求內文重取（作廢前一版的欄位結論）

- 方式：`Network.requestWillBeSent` 的 `postDataEntries` 的 `bytes`（base64），各段接成一個 Buffer，只在記憶體中解碼。不用 `postData` 字串。
- 2 分鐘播放，`g-VhekwNE9I`。收到完成的請求 28 組，全部解碼成功（`ok=true`）。請求的編號到 34，第 6 至 11 個沒有紀錄。收到的分段編號連續，格式的結論不受影響。
- 欄位 1 的長度 152 至 156 bytes，比整個內文（約 1245 至 1330 bytes）短，結構一致。
- 頂層欄位號碼：`1`、`3`（有 2 個）、`5`、`19`，依請求不同。沒有頂層欄位 21 與 24。lead 第 7 節寫的「欄位 21 與 24 在最外層」在這些內文中不成立。
- `client_abr_state`（欄位 1）內的欄位 21 在 28 組中都是 0。欄位 24 都不存在。
- 欄位 2（`initialization_format_ids`）：28 組都沒有。
- 第 1 個請求的 `player_time_ms`（`client_abr_state` 欄位 28）：`9007199254740991`。這個值看起來像哨兵值（2^53 − 1），不是播放位置。第 2 個請求的 `player_time_ms` 是 `14502878440`，約為正常值的 2 倍。第 3 個請求起是 `7274839172`，也就是第 1 段的開始時間。

### 格式的 5 項（2 分鐘播放，`g-VhekwNE9I`）

1. 第 1 個請求的 `player_time_ms` 與 `initialization_format_ids`：見上面。`initialization_format_ids` 沒有送。
2. 前 2 段的 box 順序（影像 itag 135、聲音 itag 140）：每段都是 `ftyp, moov, emsg, moof, mdat`。沒有 `sidx`。影像與聲音都一樣。
3. 每段的秒數：從同 itag 的 `tfdt` 相差算出，約 5.0 秒（影像 5.005 秒，聲音 4.992 秒）。`backoff_time_ms`：`NEXT_REQUEST_POLICY` 的 29 個 part 都沒有這個欄位。第 2 個請求的回應是空的（175 bytes，沒有分段，沒有 `backoff_time_ms`）。
4. `LIVE_METADATA`（part 種類 31）的欄位號碼：`3, 4, 5, 12, 13, 14, 15`（41 bytes 的版本），另有 `10`（43 bytes 的版本）。`FORMAT_INITIALIZATION_METADATA` 的 `end_segment_num`：55 個 part 都沒有這個欄位。
5. 第 1 段的 `tfdt` 換算成秒，減去 `start_ms`（換算成秒）：每段都約 0.000 至 0.001 秒，即差 1 毫秒以內。

### 未做或限制

- `LIVE_METADATA` 的欄位值沒有記錄，只記欄位號碼。
- 第 2 個請求的空回應已記錄（見格式的第 3 項）。沒有觀察到它的 `backoff_time_ms` 的值，也沒有觀察到連續的空回應。
- 欄位 24 只重取了 `g-VhekwNE9I` 一部。`8vaOW_2EpLc` 沒有重取。
- 格式的 5 項只用 `g-VhekwNE9I` 一部，`8vaOW_2EpLc` 沒有做。
- 解碼程式在 repo 外（`scratchpad/sabrdec`，編譯輸出在 `/var/tmp/omniplay-build/qa/sabrdec`）。

## 限制

- 未登入的 anon 瀏覽器兩次約 50 秒失敗，沒有播到 10 分鐘。已登入的瀏覽器兩部都播完 600 秒。
- `#1224` 的甲（無廣告枠的直播，3 分鐘內沒有 CUEPOINT）：只有間接證據（沒有 `ad-showing`，沒有 `player/ad_break` 請求），沒有解碼 CUEPOINT。紀錄照實寫，結論交 lead。
- 前次 `docs/qa/Y-LIVE-OBS.md` 的頻道 B 6 部是已結束的影片，不列入。
- 瀏覽器是 Chrome（CDP）。omniplay 是 WebKitGTK，身分與廣告可能不同。
- 本輪在這個瀏覽器兩次播放都在約 50 秒失敗。在排除這個問題之前，10 分鐘播放無法完成。
