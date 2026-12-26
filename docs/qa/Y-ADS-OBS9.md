# Y-ADS-OBS9：網頁廣告的 config 從哪裡來（#925，決定 228）

- 日期：2026-12-26
- 瀏覽器：lead 開的 9337（已登入）。用完已歸還 lead（06:51）。
- 少宣告與分頁焦點照 OBS8。
- 影片：`awUH8xkJlAw`，載入 8 次（上限）。

## 結論

8 次載入都沒有片頭廣告，問題 1～3 不能回答。

- OBS8 在 06:37～06:44 看到 2 次片頭廣告。這次 06:49～06:51 的 8 次都沒有。
- 沒有廣告時，S1 就用正片的 config，回應直接有正片的媒體（part 20 有 9 個）。沒有 part 57 與 part 67。
- 比對的做法已確認可用：正片的 config 和頁面資料的 1 個路徑相同（見第 2 節）。有廣告的載入可以用同一個腳本重做。

## 第 1 節：S1、S2 的 config 與網址

8 次都相同：

| 請求 | 時間 ms | 最上層欄位與長度 | 回應的 part（種類：個數） |
|---|---|---|---|
| S1 | 793～1115 | 1:170、5:1371～1373、19:51 | 20:9、21:43、22:9、35:1、42:2、47:1、52:1、53:1、58:1 |
| S2 | 6582～8810 | 1:171～172、2:28/14、3:42/28、5:1371～1373、19:212（1 次 220） | 20:3～4、21:4～5、22:3～4、35:1、47:1、52:1、53:1、58:1 |
| S3 | 6747～8963 | 和 S2 相同 | 35:1、47:1、52:1、53:1、58:1 |

- 同一次載入的 S1～S3，config 的前 8 碼都相同。每次載入的 config 都不同（例如第 1 次是 `7d74f602`，第 2 次是 `3e9e4db7`）。
- 每個請求的網址前 8 碼都不同。去掉查詢字串後的前 8 碼，8 次載入都是 `e9fc8a14`。

## 第 2 節：頁面資料的比對

在 S1 送出前取 `ytInitialPlayerResponse` 與 `ytInitialData`。長度 ≥ 500 的字串與 googlevideo 的網址共 9 個：

| JSON 路徑 | 長度 | 和 S1 比對 |
|---|---|---|
| `ytInitialPlayerResponse.playerConfig.mediaCommonConfig.mediaUstreamerRequestConfig.videoPlaybackUstreamerConfig` | 1828 | base64 解碼後的前 8 碼和 S1 的 config 相同（第 1 次 `7d74f602`） |
| `ytInitialPlayerResponse.streamingData.serverAbrStreamingUrl` | 984 | 去掉查詢字串後和 S1 的網址相同（`e9fc8a14`） |
| `ytInitialPlayerResponse.streamingData.formats[].url` | 1217 | 去掉查詢字串後和 S1 的網址相同（`e9fc8a14`） |
| `ytInitialPlayerResponse.adPlacements[].adPlacementRenderer.renderer.adBreakServiceRenderer.getAdBreakUrl`（4 個） | 771～776 | 不同（去掉查詢字串後是 `4fa8f0f1`） |
| `ytInitialPlayerResponse.videoDetails.shortDescription` | 3904 | 不同 |
| `ytInitialPlayerResponse.microformat.playerMicroformatRenderer.description.simpleText` | 3904 | 不同 |

`ytInitialData` 沒有長度 ≥ 500 的字串符合條件。

廣告的 config 沒有觀察到，所以不能比對 S2。`getAdBreakUrl` 是頁面裡唯一和廣告有關的網址。網頁在廣告時有沒有用它取得廣告的 config，這次不能確認。

## 第 3 節：S1 回應的 part 57 與 part 67

8 次的 S1 回應都沒有 part 57 與 part 67。不能記錄欄位結構。

## 第 4 節：PO token

| 請求 | 子欄位 2 的長度 | 前 8 碼 |
|---|---|---|
| S1 | 10（8 次都是） | 每次載入都不同（例如 `d43ce291`、`81a47f57`） |
| S2 以後 | 85（7 次）、93（1 次） | 每次載入都不同。同一次載入的 S2 以後都相同 |

長度 10 的值每次載入都不同，在頁面資料的長字串裡沒有找到。它的來源這次不能確認。

## 第 2 輪（9338，未登入）

- 瀏覽器：lead 開的 9338（全新設定檔，未登入），06:53～06:57。用完已歸還 lead。
- 影片：`awUH8xkJlAw`、`hSf_sSSortI`、`ykSHce1y3xQ`、`xJZB4cPOQTw` 輪流載入，合計 20 次（上限）。
- 20 次都沒有片頭廣告。問題 1～3 仍不能回答。

### 第 1～4 項

- 20 次的 S1 都用正片的 config。S1 的 config 等於 `videoPlaybackUstreamerConfig` 的 base64 解碼，20 次都相同。
- S1 回應的 part 種類：19 次是 20、21、22、35、42、47、52、53、58（有正片的媒體），1 次沒有 part。20 次都沒有 part 57 與 part 67。
- 20 次的頁面資料都沒有 `getAdBreakUrl`。第 1 輪（已登入）有 4 個。
- PO token：S1 的子欄位 2 長度 20 次都是 10。

### 載入開始到 S2 送出之間的請求

S1 在 524～763 ms 送出。S2 在 779～7473 ms 送出。

| 種類 | 路徑 | 出現的載入次數 |
|---|---|---|
| fetch | `www.youtube.com/api/stats/qoe` | 20 |
| fetch | `*.googlevideo.com/videoplayback` | 20 |
| fetch | `www.youtube.com/youtubei/v1/player` | 13 |
| XHR | `googleads.g.doubleclick.net/pagead/id` | 9 |
| XHR | `www.youtube.com/youtubei/v1/log_event` | 9 |
| fetch | `www.youtube.com/youtubei/v1/att/log` | 9 |
| fetch | `www.youtube.com/ptracking` | 9 |
| XHR | `www.youtube.com/api/stats/playback` | 9 |
| XHR | `www.youtube.com/api/stats/atr` | 9 |
| XHR | `www.youtube.com/api/stats/watchtime` | 3 |
| fetch | `www.gstatic.com` 與 `fonts.gstatic.com` 的圖示與動畫檔 | 1～5 |

- 去掉查詢字串後前 8 碼是 `4fa8f0f1`（`getAdBreakUrl`）的請求：0 次。
- S2 在 5 秒以後才送出的 9 次載入（`awUH8xkJlAw` 5 次、`hSf_sSSortI` 4 次），請求數是 20～23。S2 在 2 秒以內送出的 11 次，請求數是 3～13。

## 第 3 輪（9337，已登入）

- 瀏覽器：lead 開的 9337（已登入），08:00～08:06。用完已歸還 lead。
- 影片輪流載入，每次之間隔 90 秒。第 4 次載入時有 2 次片頭廣告，結束。

| 次 | 時間 | 影片 | `getAdBreakUrl` 個數 | 片頭廣告 |
|---|---|---|---|---|
| 1 | 08:00 | `awUH8xkJlAw` | 4 | 有（1245 ms 開始） |
| 2 | 08:02 | `hSf_sSSortI` | 8 | 沒有 |
| 3 | 08:04 | `ykSHce1y3xQ` | 56 | 沒有 |
| 4 | 08:05 | `xJZB4cPOQTw` | 7 | 有（1652 ms 開始） |

### 片頭廣告的位置

- `ytInitialPlayerResponse.adSlots[]` 裡有廣告的資料：
  - 有廣告的第 1、4 次有。
  - 第 3 次也有（2 則），但頁面沒有顯示廣告。
  - 第 2 次沒有。
- 廣告的資料在這個路徑：`ytInitialPlayerResponse.adSlots[].adSlotRenderer.fulfillmentContent.fulfilledLayout.playerBytesAdLayoutRenderer.renderingContent.playerBytesSequentialLayoutRenderer.sequentialLayouts[].playerBytesAdLayoutRenderer.renderingContent.instreamVideoAdRenderer`
- 這個路徑下的長字串：
  - `playerVars`：60276～115509 個字元，每則廣告 1 個（第 1 次 1 個，第 3、4 次各 2 個）。
  - `legacyInfoCardVastExtension`：20120～23284 個字元。
  - `sodarExtensionData.bgp`：14307～14503 個字元。
- omniplay 的 `ad2 ... no video id` 也列出 `adSlotRenderer`。這可能就是同一個項目。

### 第 1 項：S1、S2 的 config 與網址

第 1 次（`awUH8xkJlAw`）：

| 請求 | 時間 ms | 最上層欄位與長度 | config 前 8 碼 | 網址（去掉查詢字串） | 回應的 part |
|---|---|---|---|---|---|
| S1 | 1118 | 1:170、5:1411、19:51 | `e6e05715`（正片） | `e9fc8a14`（正片） | 35:1、57:1、67:1 |
| S2 | 1162 | 1:165、5:3749、16 有 10 個、19:51 | `b4071630` | `f9984951` | 20:10、21:32、22:10、35:1、42:2、47:1、52:1、53:1、57:1、58:1 |
| S3 | 5353 | 1:173、5:1411、19:218 | `e6e05715`（正片） | `e9fc8a14` | 有正片的媒體 |
| S4 | 11063 | 1:166、2:14/74、3:88/28、5:3749、16 有 10 個、19:437 | `b4071630` | `f9984951` | 20:2、21:2、22:2 |

第 4 次（`xJZB4cPOQTw`）：

| 請求 | 時間 ms | 最上層欄位與長度 | config 前 8 碼 | 網址（去掉查詢字串） | 回應的 part |
|---|---|---|---|---|---|
| S1 | 1078 | 1:172、5:1467、19:51 | `e07abf6c`（正片） | `837421fb`（正片） | 有正片的媒體與 part 57 |
| S2 | 1638 | 1:167、5:1235、19:140 | `e04489de` | `0db5dd06` | 20:9、21:29、22:9 |
| S3 | 6031 | 1:176、2:14/28、5:1467、19:301 | `e07abf6c`（正片） | `837421fb` | 有正片的媒體 |

### 第 2 項：頁面資料的比對（問題 1）

- S1 與 S3 的 config：等於 `videoPlaybackUstreamerConfig` 的 base64 解碼（2 次都相同）。
- S1 與 S3 的網址：等於 `serverAbrStreamingUrl` 與 `formats[].url`（去掉查詢字串）。
- S2 的 config（`b4071630`、`e04489de`）與網址（`f9984951`、`0db5dd06`）：在頁面的長字串裡沒有找到相同的值。
- `playerVars` 是查詢字串的格式。這次只算整個字串的前 8 碼，沒有拆開裡面的參數。S2 的 config 與網址可能在 `playerVars` 裡面。

### 第 3 項：S1 回應的 part 57 與 part 67（問題 2、3）

- part 57（91～92 位元組）與 part 67（2 位元組）都比 S2 的 config（1235～3749 位元組）小很多，也沒有網址。所以 S2 的 config 與網址不在這 2 個 part 裡。
- part 67（只有第 1 次有）：`f1`（varint）= 1。
- part 57（2 次的結構相同）：

```
f1 varint = 5
f2 varint = 4
f3 bytes 81～82
  f1 bytes 38～39
    f1 varint（大的數字）
    f2 varint（第 1 次 4000，第 4 次 0）
    f3 bytes 27
  f2 bytes 37
  f5 varint = 2
f4 varint = 1
f5 varint = 2
```

### 第 4 項：PO token（問題 4）

- S1 與 S2 的子欄位 2 長度都是 10。同一次載入的 S1 與 S2，前 8 碼也不同（第 1 次是 `1bafce54` 與 `b7843237`）。
- S3 以後的長度是 85。
- 長度 10 的值不在頁面的長字串裡。每個請求都不同。

### 第 5 項：S2 送出前的請求

- 第 1 次：S1 與 S2 之間只有 44 ms，沒有其他的 `fetch` 或 XHR。所以 S2 的 config 在 S1 送出前就已經在頁面裡。
- 第 4 次：S1 與 S2 之間有 6 個請求。其中 1 個是 `www.youtube.com/youtubei/v1/player/ad_break`（1202 ms），去掉查詢字串後是 `b6c8e2e2`，和 `getAdBreakUrl` 的 `4fa8f0f1` 不同。
- 沒有廣告的第 2、3 次也有 `youtubei/v1/player/ad_break` 的請求。

### 下一步的建議

S2 的 config 很可能在 `instreamVideoAdRenderer.playerVars` 裡。下一輪要做 2 件事：

1. 拆開 `playerVars` 的參數。
2. 記參數名稱與長度，並把每個參數值（含 base64 解碼）的前 8 碼和 S2 的 config 比對。

## 建議

廣告的出現可能和帳號最近看過的廣告次數有關。重做時：

- 隔一段時間再做。
- 或增加載入次數上限。

腳本可以直接重跑，不用修改。

## 記錄規則

依決定 204：

- 只記欄位號碼、長度、SHA-256 前 8 碼、JSON 路徑與 part 種類。
- 不記 config、token、網址參數的值。
- 沒有截圖，沒有存影音資料。
