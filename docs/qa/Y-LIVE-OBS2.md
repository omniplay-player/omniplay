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

## 未做的項目（第 2 輪）

- 第 3 步（10 分鐘播放、CDP `Network` 記錄、heartbeat 時間、CUEPOINT 逐列、SABR 解碼、格式 5 項）：未做。
- 延長規則（0 筆 CUEPOINT 或 0 次廣告時延長 1 次，每部 30 分鐘）：未用到，因為第 3 步未做。
- 前次 `docs/qa/Y-LIVE-OBS.md` 的 log 中，`BklbwvfmsvI` 等頻道 B 的 6 部是已結束的影片，不列入。

## 限制

- 瀏覽器是 Chrome（CDP）。omniplay 是 WebKitGTK，身分與廣告可能不同。
- 前次在這個瀏覽器播放時，約 30 至 50 秒後出現 「Something went wrong」。第 3 步的 10 分鐘播放需先排除這個問題。
