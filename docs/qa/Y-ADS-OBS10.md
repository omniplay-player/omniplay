# Y-ADS-OBS10：拆開廣告的 `playerVars`（#925，決定 229）

- 日期：2026-12-26
- 瀏覽器：lead 開的 9337（已登入）。少宣告與分頁焦點照 OBS8。用完已歸還 lead。
- 影片：`awUH8xkJlAw`、`xJZB4cPOQTw`、`hSf_sSSortI`、`ykSHce1y3xQ` 輪流載入，每次之間隔 90 秒。
- 做了 2 次：
  - 第 1 次（08:10～08:18）：5 次載入，2 次有片頭廣告。腳本的巢狀深度上限設成 8，太低，`playerVars` 沒有拆到。只用它的第 4 項與 `ad_break` 的鍵名。
  - 第 2 次（08:19～08:27）：深度上限改成 60。5 次載入，2 次有片頭廣告（第 3 次 `hSf_sSSortI`、第 5 次 `awUH8xkJlAw`）。下面的結果主要來自第 2 次。

## 結論

1. S2 的廣告 config 在 `playerVars` 的 `player_response` 參數裡。解碼步驟：
   1. 照查詢字串拆開 `playerVars`，取 `player_response`。
   2. URL 解碼，得到 JSON。
   3. 取 JSON 的 `playerConfig.mediaCommonConfig.mediaUstreamerRequestConfig.videoPlaybackUstreamerConfig`。
   4. 用標準的 base64 解碼。解出的位元組就是 S2 的欄位 5。
2. S2 的網址是同一個 JSON 的 `streamingData.serverAbrStreamingUrl`（去掉查詢字串後相同）。
3. `playerVars` 的 `video_id` 與 JSON 的 `videoDetails.videoId`，和廣告 media header 的影片 id 相同。
4. `ad_break` 的回應沒有長字串，沒有 S2 的 config 或網址。
5. 正片的 config 用 URL-safe 的 base64 才解得開。廣告的 config 用標準的 base64 解開。

## 問題 1：`playerVars` 的內容

`playerVars` 的完整路徑：

`ytInitialPlayerResponse.adSlots[].adSlotRenderer.fulfillmentContent.fulfilledLayout.playerBytesAdLayoutRenderer.renderingContent.playerBytesSequentialLayoutRenderer.sequentialLayouts[].playerBytesAdLayoutRenderer.renderingContent.instreamVideoAdRenderer.playerVars`

2 次有廣告的載入，參數都是 10 個：

| 參數 | 值的長度（第 3 次、第 5 次） |
|---|---|
| `suppress_creator_endscreen` | 1、1 |
| `is_trueview_action` | 1、1 |
| `length_seconds` | 2、3 |
| `noiba` | 1、1 |
| `video_id` | 11、11 |
| `encoded_ad_playback_context` | 140、152 |
| `ad_query_id` | 23、23 |
| `break_type` | 1、1 |
| `adformat` | 6、6 |
| `player_response` | 91225、76749（URL 解碼後是 JSON） |

`player_response` 的 JSON 裡，長度 ≥ 500 的字串：

| JSON 路徑 | 長度（第 3 次、第 5 次） | 和 S2 比對 |
|---|---|---|
| `playerConfig.mediaCommonConfig.mediaUstreamerRequestConfig.videoPlaybackUstreamerConfig` | 3028、1836 | 標準 base64 解碼後，和 S2 的 config 相同（`bb8393df`、`9e386deb`） |
| `streamingData.serverAbrStreamingUrl` | 1002、1005 | 去掉查詢字串後，和 S2 的網址相同 |
| `streamingData.formats[].url` | 1247（只有第 3 次） | 去掉查詢字串後，和 S2 的網址相同 |
| `streamingData.formats[].signatureCipher` | 1520（只有第 5 次） | 不是網址 |
| `playbackTracking.videostatsPlaybackUrl.baseUrl` | 527、520 | 不同 |
| `videoDetails.shortDescription` | 632（只有第 3 次） | 不同 |
| `cards...` 的 5 個記錄網址 | 1728～2397 | 不同 |

- 正片的 config 也確認了：S1 的 config 等於 `ytInitialPlayerResponse.playerConfig...videoPlaybackUstreamerConfig` 的 URL-safe base64 解碼。
- 第 3 次的正片與廣告用同 1 個主機，所以網址去掉查詢字串後，S1 也和廣告的網址相同。網址只能用主機與路徑比對，不能分出正片與廣告。config 可以分出。

## 問題 2：`/youtubei/v1/player/ad_break`

| 次 | 載入 | 時間 ms | 片頭廣告 | 回應的最上層鍵名 | 長度 ≥ 500 的字串 |
|---|---|---|---|---|---|
| 第 1 次 | `xJZB4cPOQTw` | 980（S2 之前） | 有 | `responseContext`、`adThrottled`、`trackingParams`、`adSlots` | 深度上限太低，沒有拆到 |
| 第 2 次 | `xJZB4cPOQTw` | 1012 | 沒有 | `responseContext`、`playerAds`、`adThrottled`、`trackingParams` | 0 個 |
| 第 2 次 | `hSf_sSSortI` | 23568（廣告結束時） | 有 | 同上 | 0 個 |
| 第 2 次 | `ykSHce1y3xQ` | 1051 | 沒有 | 同上 | 0 個 |

- 第 2 次的 3 個 `ad_break` 回應，都沒有 S2 的 config 或網址。
- 第 1 次在 S2 前收到的回應有 `adSlots` 鍵。裡面有沒有 config，這次不能確認。第 2 次有廣告的 2 次載入，S2 前都沒有 `ad_break` 請求，config 都來自頁面的 `playerVars`。

## 問題 3：廣告的影片 id

| 來源 | 和 media header 比對（第 3 次、第 5 次） |
|---|---|
| `playerVars` 的 `video_id` | 相同（廣告 1）、相同（廣告 1） |
| `player_response` 的 `videoDetails.videoId` | 相同（廣告 1）、相同（廣告 1） |
| `ytInitialPlayerResponse.videoDetails.videoId` | 正片 |

## 問題 4：請求的交替

「config」欄：正片是 `ytInitialPlayerResponse` 的 config，廣告 1 是 `playerVars` 的 config。

第 3 次（`hSf_sSSortI`，廣告 1212～23570 ms）：

| 請求 | 時間 ms | config | f16 的 itag | 回應的 media header |
|---|---|---|---|---|
| S1 | 1093 | 正片 | 沒有 | 沒有 |
| S2 | 1136 | 廣告 1 | 140、140、140、140 | 廣告 1 的 140、397 |
| S3 | 5235 | 正片 | 沒有 | 正片的 140、398 |
| S4 | 23630 | 正片 | 沒有 | 沒有 |

第 5 次（`awUH8xkJlAw`，廣告從 1014 ms 開始，到記錄結束時還在播）：

| 請求 | 時間 ms | config | f16 的 itag | 回應的 media header |
|---|---|---|---|---|
| S1 | 897 | 正片 | 沒有 | 沒有 |
| S2 | 942 | 廣告 1 | 沒有 | 廣告 1 的 140、397 |
| S3 | 1200 | 廣告 1 | 沒有 | 沒有 |
| S4 | 4364 | 廣告 1 | 沒有 | 廣告 1 的 397 |
| S5 | 4410 | 廣告 1 | 沒有 | 沒有 |
| S6 | 5036 | 正片 | 沒有 | 正片的 140、398 |
| S7 | 10811 | 廣告 1 | 沒有 | 廣告 1 的 140、397 |
| S8 | 10891 | 廣告 1 | 沒有 | 沒有 |
| S9 | 16123 | 廣告 1 | 沒有 | 廣告 1 的 140、397 |
| S10 | 16187 | 廣告 1 | 沒有 | 沒有 |
| S11 | 24623 | 廣告 1 | 沒有 | 廣告 1 的 140、397 |
| S12 | 24667 | 廣告 1 | 沒有 | 沒有 |

第 1 次的 2 次廣告載入（`xJZB4cPOQTw`、`awUH8xkJlAw`）也是同樣的順序：S1 正片、S2 廣告、S3 正片（先緩衝正片），之後回到廣告。

整理：

- S1 一定用正片的 config，回應沒有媒體。
- S2 換成廣告的 config，收到廣告的媒體。
- 廣告播放中，網頁送 1 次正片的請求，先緩衝正片。
- 第 5 次的 S7 以後，廣告的請求每 2 個一組：第 1 個收到媒體，第 2 個沒有媒體。
- f16 大多是空的。只有第 3 次的 S2 有 4 個 140。

## 對 omniplay 的意思（只列事實）

- omniplay 送廣告的 `player` 請求取得廣告的 config。網頁沒有送，直接用頁面 `adSlots[]` 裡 `playerVars` 的 `player_response`。
- omniplay 判定 `ad2 ... no video id` 的項目列出了 `adSlotRenderer`。網頁從這個項目取廣告影片 id：`playerVars` 裡的 `video_id`。
- 網頁的 S1 先用正片的 config。omniplay 的第 1 個請求就用廣告的網址。

## 記錄規則

依決定 204：

- 只記參數名稱、鍵名、JSON 路徑、長度、SHA-256 前 8 碼與類別。
- 不記參數的值、config、token、網址參數的值與影片 id。
- 沒有截圖，沒有存影音資料，沒有跳過廣告。
