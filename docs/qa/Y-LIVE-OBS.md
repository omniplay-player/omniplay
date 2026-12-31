# Y-LIVE-OBS：YouTube 直播觀察（qa，只有觀察）

- issue：#1217。設計依據：`wt/lead-build/arch-yt-live.md` 第 7 節任務 1、`lead-yt-live.md`。
- 日期：2026-12-31。
- 環境：未登入。omniplay 用 `pc-5834f3d4`（主 tree `5834f3d4`，`--version` 印 `0.28.0 (unknown)`，git archive 建置的正常輸出）。`yt-play` 經 `tools/headless.sh`，暫時的 HOME 與 XDG 目錄，20 s。網頁觀察用 `cred_browser.py open anon`（9338），用完已 close。
- 不用租約（YouTube 不在播放租約內）。
- 只記名稱、數量、狀態與影片 id。不記網址、token、cookie、`visitorData`。

## 0. 更正（2026-12-31，lead 指示）

- 頻道 B（`@247_LiveStream`）的 6 部**不是直播**。重新核對（唯讀，只看欄位名稱與值）：`videoDetails` 沒有 `isLive` 欄位，`microformat.liveBroadcastDetails.isLiveNow` 是 `false`，而且有 `endTimestamp`。這 6 部是已結束的影片。
- 原文寫頻道 B 是「沒有廣告的直播」，這是錯的。第 1、2、3 節中，頻道 B 的紀錄改為「已結束的影片、沒有廣告」。
- 實播的 `BklbwvfmsvI` 在 log 中是 `video 620 fragments`、`duration 3722.600s`（約 1 小時 2 分），與已結束影片相符。`yt-play` log 的 `live true` 是 `read_response` 的變數，表示回應沒有因跳轉而作廢，不代表直播中。
- 因此，本文件中所有依 `live true` 或「沒有廣告的直播」推論的結論，都不成立。實際確認的直播只有頻道 A 的 5 部（`isLive` 為 `true`、`isLiveNow` 為 `true`、有廣告）。
- 停止條件的結論不變：這 5 部直播都停在廣告檢查（`ads stop: break has no index`）。直播可以播的樣本，這一輪沒有找到。

## 結論：部分完成，停止條件成立

- 6 部直播：2 個頻道，每個頻道取前幾部。
  - 頻道 A（`@Live247io`）：5 部，全部有廣告（`adPlacements` 1 或 2 個）。
  - 頻道 B（`@247_LiveStream`）：6 部，**已結束的影片，不是直播**（見第 0 節），全部沒有廣告（`adPlacements` 0）。取其中 1 部 `BklbwvfmsvI` 用 `yt-play` 實播，它是 620 段、3722.6 s 的已結束影片。
- 停止條件：一般公開直播有廣告，而 omniplay 目前不能播（見第 3 節）。依 issue，回報 lead，不開 Y-LIVE-ENGINE。
- (c) 快要結束的直播：這一輪沒有找到。直播的 `liveBroadcastDetails` 只有 `isLiveNow` 與 `startTimestamp`，沒有結束時間，無法判斷快要結束。
- 10 項觀察中，完成 4 項，部分完成 3 項，未做 3 項（第 5 節）。

## 1. 分類與來源

| 分類 | 影片 id | 來源 | 結果 |
|---|---|---|---|
| (a') 已結束的影片，沒有廣告（非直播，見第 0 節） | `BklbwvfmsvI`、`vhI9E1rOWvE`、`3_dKwH92vYc`、`43gabj9ch_c`、`gfW7kt5jeyQ`、`KmGJ6hkghs8` | `ytInitialPlayerResponse`，`adPlacements` 0 | 用 `yt-play` 實播 20 s：結束碼 0，shown=580，dropped=0 |
| (b) 有廣告 | `EpMxRikak6c`、`95gWo9Ef8x4`、`eR35E3Lyx4s`、`8PnUycrXsV0`、`fJcdQ9uYoas` | 同上，`adPlacements` 1 或 2 | `yt-play`：結束碼 1，`ads stop: break has no index` |
| (c) 快要結束 | 無 | 直播沒有結束時間 | 未找到 |

## 2. 觀察（只記名稱、數量與狀態）

### 2.1 `streamingData` 欄位（arch 第 1 點）

- (a) 與 (b) 的 11 部都是：`expiresInSeconds`、`adaptiveFormats`、`serverAbrStreamingUrl`。
- 沒有 `hlsManifestUrl`、沒有 `dashManifestUrl`。只走 SABR。
- 格式的編解碼器（取前幾個名稱）：`avc1`、`vp9`、`av01`、`mp4a`。都有 `avc1`＋`mp4a.40.2`。
- 實播 (a) 的 `BklbwvfmsvI`：選到的影片是 `itag=134`、`avc1.4D401E`、640 高，聲音是 `itag=140`、`mp4a.40.2`。
- `drmFamilies`：11 部都沒有。
- `targetDurationSec`：這一輪沒有取到（未做）。

### 2.2 `CUEPOINT_LIST`（arch 第 2 點，部分）

- (b) 的播放器設定有 `playerAds`、`adPlacements`、`adSlots`（部分）、`adBreakHeartbeatParams`。`playerConfig.daiConfig` 的欄位：`allowUstreamerRequestAdconfig`、`sendSsdaiMissingAdBreakReasons`。
- 實播 (b) `EpMxRikak6c` 的 log：`ads forecast_only=1 real=0 breaks=1`，接著 `ads stop: break has no index`。也就是有 1 個廣告段，但沒有 index，所以程式停止。
- `CUEPOINT_LIST` 的 `type`、`event`、時間：這一輪沒有取到（未做）。

### 2.3 SABR（arch 第 3 點）

- (a) `BklbwvfmsvI` 的 log：
  - 第 1 個請求：播放位置 0，視訊 `itag 134`，聲音 `itag 140`。
  - 第 1 個回應：`parts` 有 `20, 21, 22, 35, 42, 47, 53, 58`。
  - 直播的回應：有 `live true`。沒有新分段時回 `backoff_ms Some(2000)`，`new 0`。
  - 第 13 個回應有 `media_header`、`media_end` 與 211704 bytes。
- 20 s 內共 15 次回應，`dropped=0`。
- 「到最新處時的回應」在這一輪只看到等待（backoff 2000 ms、0 段）與偶爾的新分段。

### 2.4 分段的 box（arch 第 4 點）

- 未做。這一輪沒有檢查 `ftyp`、`moov`、`sidx`。

### 2.5 直播結束（arch 第 5 點）

- 未做。沒有找到結束的直播。

### 2.6 統計請求參數（arch 第 6 點）

- 未做。

### 2.7 lead 的 3 項

1. 每個 `CUEPOINT_LIST` 前後 60 s 的廣告請求：未做。
2. 同一段時間的分段是否換 `itag`、長度或解析度：未做。
3. 網頁版用戶端狀態值與登入、廣告的關係：未做。

### 2.8 architect 第 4 項（每筆 CUEPOINT 配狀態值與 daiConfig）

- 未做。這一輪只在 `ytInitialPlayerResponse` 讀取到 `daiConfig` 的欄位名稱，沒有逐筆 CUEPOINT 的對應紀錄。

## 3. 停止條件

- (b) 的 5 部在 omniplay 停止：`ads stop: break has no index`，結束碼 1。
- 頻道 B 的 6 部是已結束的影片，沒有廣告，omniplay 可以播放（實播 1 部）。這不是直播的結果。
- 依 issue 的停止條件，「一般公開直播都有我們不能播的廣告」成立。這個結論只根據 5 部 (b) 的實播結果。需要 lead 判斷。
- 不開 Y-LIVE-ENGINE（issue 的停止條件）。

## 4. 注意

- 分類 (a)、(b) 只依 `ytInitialPlayerResponse` 的 `adPlacements` 數量。沒有看頁面上是否真的播出廣告。
- (a) 的 6 部都在同 1 個頻道，只實播 1 部。

## 5. 未做的項目

- `targetDurationSec`、`CUEPOINT_LIST` 的 `type` 與 `event`、(c) 的直播、分段的 box、直播結束的狀態、統計請求參數、lead 的 3 項、architect 第 4 項。
- 原因：沒有找到 (c)。網頁版的 CUEPOINT 與請求需要在一時瀏覽器內觀察，這一輪只做了形式的讀取。
