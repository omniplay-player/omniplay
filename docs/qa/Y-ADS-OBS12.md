# Y-ADS-OBS12：網頁怎麼播片中廣告（#864，決定 238）

- 日期：2026-12-26，12:13～12:28。
- 瀏覽器：9337（已登入，lead 開）。少宣告（webm、vp9、opus）與分頁焦點照 OBS8。
- 影片：`ykSHce1y3xQ`。片中位置 113566（breakIndex 1）與 204500（breakIndex 2）。
- 方法：CDP `Network` 記錄 `ad_break`、`/youtubei/v1/player` 與 SABR（`videoplayback`、`sabr=1`、POST）的請求與回應。頁面記錄 `<video>` 的 `playing` 事件與 `ad-showing` 的變化。
- 載入：2 輪，共 4 次。每次之間隔 90 s 以上。沒有跳過廣告，沒有按廣告的按鈕。
  - 第 1 輪不指定開始位置。頁面從帳號的觀看位置開始：第 1 次 115 s，第 2 次 210 s。第 2 次已過 2 個位置，所以停止第 1 輪。
  - 第 2 輪用 `&t=95s` 開始。第 2 次在播放中遇到片中廣告，觀察完成。
- 注意：這 4 次播放會改變帳號的觀看位置與紀錄。

## 結論

1. 片中廣告的資料在 `ad_break` 的回應裡。結構和片頭廣告（OBS10 的 `ytInitialPlayerResponse.adSlots`）相同：`adSlots` → `instreamVideoAdRenderer` → `playerVars` → `player_response`。廣告的 config 與網址都在 `player_response` 裡。
2. 廣告階段的 SABR 請求改用廣告 config 與廣告網址，`playerTimeMs` 從 0 開始。廣告播放中，頁面還送 1 個正片的請求（正片的 config，`playerTimeMs` 113385），先取片中位置以後的正片。
3. 廣告播完後，第 1 個正片請求用原本的正片 config 與網址。`playerTimeMs` 是 113584，比片中位置多 18 ms。沒有重取 `player`。
4. 4 次載入都沒有 `/youtubei/v1/player` 請求。
5. 沒有實際廣告時，回應的最上層鍵有 `playerAds`，沒有 `adSlots`。有實際廣告時有 `adSlots`，沒有 `playerAds`。

## 載入一覽

時間從 `Page.navigate` 算起，單位 ms。「位置」是 `<video>` 的 `currentTime`。

| 輪 | 次 | 開始位置 | `ad_break`（index、送出、回應、狀態碼、最上層鍵） | 廣告 |
|---|---|---|---|---|
| 1 | 1 | 115008 | 1：1259、1657、200、有 `adSlots`；2：109440、109521、200、有 `playerAds` | 1746～29727 播 1 則。之後從 115024 繼續播正片 |
| 1 | 2 | 210007 | 2：1526、1680、200、有 `playerAds` | 無 |
| 2 | 1 | 95008 | 1：70630、70714、200、有 `playerAds`；2：161534、161615、200、有 `playerAds` | 片頭 1104～61784，2 則。沒有 `ad_break`（同 OBS11）。片中沒有廣告 |
| 2 | 2 | 95009 | 1：10252、10603、200、有 `adSlots` | 片中 20308～129524，1 則。之後從 113591 繼續播正片 |

## 問題 1：有實際廣告時的回應結構

- 最上層的鍵：`responseContext`、`adThrottled`、`trackingParams`、`adSlots`。
- 到 `instreamVideoAdRenderer` 的路徑：`adSlots[0].adSlotRenderer.fulfillmentContent.fulfilledLayout.playerBytesAdLayoutRenderer.renderingContent.playerBytesSequentialLayoutRenderer.sequentialLayouts[0].playerBytesAdLayoutRenderer.renderingContent.instreamVideoAdRenderer`。
- 這段路徑和 OBS10 片頭廣告在 `ytInitialPlayerResponse` 裡的路徑相同。
- `instreamVideoAdRenderer` 的鍵：`skipOffsetMilliseconds`、`pings`、`clickthroughEndpoint`、`csiParameters`、`playerVars`、`elementId`、`trackingParams`、`legacyInfoCardVastExtension`、`sodarExtensionData`、`externalVideoId`、`adLayoutLoggingData`、`layoutId`。
- `playerVars` 是查詢字串。參數名稱：`suppress_creator_endscreen`、`is_trueview_action`、`length_seconds`、`video_id`、`encoded_ad_playback_context`、`ad_query_id`、`break_type`、`adformat`、`player_response`。名稱和 OBS10 的片頭廣告相同。

| 項目 | 第 1 輪第 1 次 | 第 2 輪第 2 次 |
|---|---|---|
| `playerVars` 長度 | 59830 | 77419 |
| 廣告的 `video_id` | `ol9qfnDPXkI` | `CZJz2Xlt2EM` |
| `player_response` 的最上層鍵 | `responseContext`、`playabilityStatus`、`streamingData`、`playbackTracking`、`videoDetails`、`playerConfig`、`microformat`、`cards`、`trackingParams`、`adBreakHeartbeatParams` | 同左，多 `captions` |
| `videoPlaybackUstreamerConfig` | 長度 1648，解碼後 `8b9c022b` | 長度 1796，解碼後 `14ff6f9e` |
| `serverAbrStreamingUrl` | 長度 1035，去掉查詢字串後 `0db5dd06` | 長度 1004，去掉查詢字串後 `c2bfe135` |

- 回應的其他位置沒有 `videoPlaybackUstreamerConfig`。config 只在 `player_response` 裡。

## 問題 2：片中廣告前後的 SABR 請求（第 2 輪第 2 次）

- 正片的 config 是 `1f978d72`，網址去掉查詢字串後是 `837421fb`。2 個都和頁面 `ytInitialPlayerResponse` 的相同。
- 廣告的 config 是 `14ff6f9e`，網址是 `c2bfe135`。2 個都和 `ad_break` 回應裡 `player_response` 的相同。
- media header：M 是正片，A 是廣告，後面是 itag。

| 送出 | 回應 | config | `playerTimeMs` | 回應的 part（編號:數量） | media header |
|---|---|---|---|---|---|
| 1200 | 1206 | 正片 | 95000 | 20:10、21:72、22:10、35:1、42:2、47:1、52:1、53:1、58:1 | M140、M398 |
| 1646 | 1647 | 正片 | 95000 | 35、47、52、53、58 各 1 | 無 |
| 6113 | 6129 | 正片 | 99307 | 20:3、21:7、22:3、35、47、52、53、58 | M398、M140 |
| 12158 | 12177 | 正片 | 105416 | 20:3、21:5、22:3、35、47、52、53、58 | M398、M140 |
| 12353 | 12412 | 正片 | 105682 | 35、47、52、53、58 | 無 |
| 15733 | 15749 | 正片 | 108869 | 20:3、21:5、22:3、35、47、52、53、58 | M398、M140 |
| 15921 | 15979 | 正片 | 109135 | 35、47、52、53、58 | 無 |
| 20293 | 20374 | 廣告 | 0 | 20:9、21:60、22:9、35:1、42:2、47、52、53、58 | A397、A140 |
| 25161 | 25172 | 正片 | 113385 | 20:8、21:73、22:8、35、47、52、53、58 | M140、M398 |
| 26008 | 26025 | 廣告 | 5248 | 20:3、21:4、22:3、35、47、52、53、58 | A397、A140 |
| 30160～61074 | - | 廣告 | 9498～40309 | 8 個請求，7 個有 media | A397、A140 |
| 129432 | 129480 | 正片 | 113584 | 35、47、52、53、58 | 無 |
| 136973 | 136988 | 正片 | 119939 | 20:4、21:6、22:4、35、47、52、53、58 | M398、M140 |
| 143475 | 143502 | 正片 | 126345 | 20:4、21:7、22:4、35、47、52、53、58 | M398、M140 |

- 廣告第 1 個請求的回應有 part 42（2 個），和正片第 1 個請求相同。
- 61074 到 129432 之間沒有 SABR 請求。廣告在這段時間用已收到的資料播放。
- 第 1 輪第 1 次的順序相同：正片 2 個（115000）、廣告 1 個（0，`8b9c022b`）、正片 1 個（115000）。廣告播完後的第 1 個正片請求是 115019，用原本的正片 config `5461ee88`。

## 問題 3：廣告播完後的第 1 個正片請求

- 送出 129432，廣告結束（`ad-showing` 消失）是 129524，正片的 `playing` 是 130392，位置 113591。
- config 是原本的正片 config `1f978d72`，網址也相同。
- `playerTimeMs` 113584，比片中位置 113566 多 18 ms。
- 回應沒有 media（只有 35、47、52、53、58）。正片位置 113385 以後的資料，已在廣告播放中（25161）取好。下一個有 media 的請求是 136973（119939）。
- 沒有 `/youtubei/v1/player` 請求。

## 問題 4：時間（第 2 輪第 2 次）

| 事件 | 時間 | 位置 |
|---|---|---|
| 正片開始（`playing`） | 1617 | 95009 |
| `ad_break` 送出 | 10252 | 約 103640（片中位置前約 9.9 s） |
| `ad_break` 回應 | 10603 | - |
| 最後 1 個正片請求（廣告前） | 15921 | `playerTimeMs` 109135 |
| 廣告的第 1 個 SABR 請求 | 20293 | `playerTimeMs` 0 |
| 廣告開始（`ad-showing`） | 20308 | 約 113700 |
| 廣告的 `playing` | 20516 | 2 |
| 廣告結束（`ad-showing` 消失） | 129524 | - |
| 正片繼續（`playing`） | 130392 | 113591 |

- 位置欄有「約」的值，用正片開始時的時間與位置推算。
- 廣告播了約 109 s。
- 第 2 輪第 1 次的 2 個 `ad_break` 也在位置前約 10 s 送出。

## 記錄規則

- 照決定 204。只記鍵名、型別、長度、數量、狀態碼、時間、影片 id、SHA-256 前 8 碼。
- 數字值只記 `breakIndex`、`breakPositionMs`、`playerTimeMs`、part 編號、itag 與 `currentTime`。
- 沒有記 cookie、token、`visitorData`、header 的值。沒有截圖，沒有存影音資料。沒有跳過廣告。
- 頁面一直在 `www.youtube.com`。
