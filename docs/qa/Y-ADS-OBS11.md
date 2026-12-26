# Y-ADS-OBS11：網頁的 `ad_break` 請求（#932，決定 233）

- 日期：2026-12-26，10:08～10:29。
- 瀏覽器：9337（已登入，lead 開）。少宣告（webm、vp9、opus）與分頁焦點照 OBS8。
- 方法：CDP `Network.requestWillBeSent`、`requestWillBeSentExtraInfo`、`getRequestPostData`、`responseReceived`、`getResponseBody`。每次載入之間隔 90 s 以上。
- 載入：共 3 輪，10 次載入。7 次有 `ad_break` 請求，每次 1 個。
  - 第 1 輪：6 次載入，3 次有 `ad_break`。內文是 gzip，這輪沒有解開。
  - 第 2 輪：3 次載入，3 次都有 `ad_break`。內文已解開。
  - 第 3 輪：1 次載入。比對 `params` 與 `getAdBreakUrl`。

## 結論

1. 網頁不為片頭廣告送 `ad_break`。7 個請求都是 `breakIndex=1`，`breakPositionMs` 是片中的位置。片頭廣告的資料在頁面的 `playerVars`（OBS10）。omniplay 送 `breakIndex=0`、位置 0，這個請求網頁沒有送過。
2. 網頁的內文沒有 `videoId`。網頁有 `params`（長度 354），值和 `getAdBreakUrl` 的 `token` 參數相同（SHA-256 前 8 碼都是 `4e6eab0c`）。omniplay 沒有送 `params`。
3. `getAdBreakUrl` 是範本網址 `www.youtube.com/get_midroll_info`，不是 `ad_break` 的網址。網頁從裡面取 `token`、`index`、`m_pos_ms`，放進 `ad_break` 的內文。
4. 7 個請求都回 200。回應的最上層鍵是 `responseContext`、`playerAds`、`adThrottled`、`trackingParams`。

## 問題 1：網址

- 主機與路徑：`www.youtube.com/youtubei/v1/player/ad_break`，METHOD 是 POST。
- 查詢參數：只有 `prettyPrint`。和 omniplay 相同。
- 去掉查詢字串後的前 8 碼是 `b6c8e2e2`。`getAdBreakUrl` 去掉查詢字串後是 `4fa8f0f1`，2 個不同。

## 問題 2：內文 JSON 的鍵

內文用 gzip 壓縮（`Content-Encoding`）。壓縮後 3217～4206 B，解開後 5748～7693 B。第 2 輪 3 個請求的鍵如下表。

| 鍵 | 型別 | 長度或值 |
|---|---|---|
| `adBlock` | 數字 | 1 位數 |
| `params` | 字串 | 354 |
| `breakIndex` | 數字 | 值 1（3 次） |
| `breakPositionMs` | 字串 | 值 113566（ykSH）、845300（xJZB）、172867（hSf_） |
| `clientPlaybackNonce` | 字串 | 16 |
| `topLevelDomain` | 字串 | 15 |
| `isProxyAdTagRequest` | 布林 | - |
| `context` | 物件 | 5 個鍵：`client`（33 個鍵）、`user`（1）、`request`（3）、`clickTracking`（1）、`adSignalsInfo`（2） |
| `adSignalsInfoString` | 字串 | 312 |
| `overridePlaybackContext` | 物件 | 1 個鍵 |
| `overridePlaybackContext.contentPlaybackContext` | 物件 | 8 個鍵 |
| `...contentPlaybackContext.splay` | 布林 | - |
| `...contentPlaybackContext.lactMilliseconds` | 字串 | 3～5 |
| `...contentPlaybackContext.playerHeightPixels` | 數字 | 3 位數 |
| `...contentPlaybackContext.playerWidthPixels` | 數字 | 3～4 位數 |
| `...contentPlaybackContext.vis` | 數字 | 1 位數 |
| `...contentPlaybackContext.signatureTimestamp` | 數字 | 5 位數 |
| `...contentPlaybackContext.autonavState` | 字串 | 9 |
| `...contentPlaybackContext.autoCaptionsDefaultOn` | 布林 | - |
| `cueProcessedMs` | 字串 | 1 |
| `currentMediaTimeMs` | 數字 | 6 位數 |
| `getAdBreakContext` | 物件 | 1～2 個鍵 |
| `getAdBreakContext.isSabr` | 布林 | - |
| `getAdBreakContext.hostAudioFormat` | 數字 | 3 位數（xJZB、hSf_ 有，ykSH 沒有） |

### 和 `getAdBreakUrl` 的對應（第 3 輪，ykSH）

`getAdBreakUrl` 的查詢參數有 29 個：`ei`、`m_pos`、`token`、`index`、`cpn`、`lact`、`vis`、`ad_block`、`tsla`、`bid`、`dt`、`flash`、`frm`、`ca_type`、`u_tz`、`u_his`、`u_java`、`u_h`、`u_w`、`u_ah`、`u_aw`、`u_cd`、`u_nplug`、`u_nmime`、`p_w`、`p_h`、`c`、`cver`、`m_pos_ms`。

| `getAdBreakUrl` 參數 | 長度 | 前 8 碼 | 對應的內文鍵 |
|---|---|---|---|
| `token` | 354 | `4e6eab0c` | `params`（`4e6eab0c`，相同） |
| `index` | 1 | `6b86b273`（= "1"） | `breakIndex`=1 |
| `m_pos_ms` | 6 | `844f2f59`（= "113566"） | `breakPositionMs`="113566" |
| `cpn` | 5 | `a5cf4c4f`（= "[CPN]"，範本） | `clientPlaybackNonce` 由頁面填入 |
| `lact` | 6 | `fab50d21`（= "[LACT]"，範本） | `lactMilliseconds` 由頁面填入 |

## 問題 3：header 的名稱

7 個請求的 header 名稱都相同。

- 頁面送的 header（25 個）：`Authorization`、`Content-Encoding`、`Content-Type`、`Referer`、`User-Agent`、`X-Goog-AuthUser`、`X-Goog-Visitor-Id`、`X-Origin`、`X-Youtube-Bootstrap-Logged-In`、`X-Youtube-Client-Name`、`X-Youtube-Client-Version`、`device-memory`、`sec-ch-dpr`、`sec-ch-ua`、`sec-ch-ua-arch`、`sec-ch-ua-bitness`、`sec-ch-ua-form-factors`、`sec-ch-ua-full-version`、`sec-ch-ua-full-version-list`、`sec-ch-ua-mobile`、`sec-ch-ua-model`、`sec-ch-ua-platform`、`sec-ch-ua-platform-version`、`sec-ch-ua-wow64`、`sec-ch-viewport-width`。
- 瀏覽器另外加的：`accept`、`accept-encoding`、`accept-language`、`content-length`、`cookie`、`origin`、`priority`、`sec-fetch-dest`、`sec-fetch-mode`、`sec-fetch-site`、`x-browser-channel`、`x-browser-copyright`、`x-browser-validation`、`x-browser-year`、`x-client-data`。

## 問題 4：送出時間與狀態碼

時間從 `Page.navigate` 算起，單位 ms。

| 輪 | 影片 | 片頭廣告開始 | 正片開始 | `ad_break` 送出 | 回應 | 狀態碼 |
|---|---|---|---|---|---|---|
| 1 | hSf_ | 1234 | 55095 | 無 | - | - |
| 1 | ykSH | 無 | 2176 | 1363 | 1488 | 200 |
| 1 | awUH | 2223 | 24311 | 無 | - | - |
| 1 | xJZB | 無 | 2206 | 1384 | 1519 | 200 |
| 1 | hSf_ | 1218 | 43938 | 無 | - | - |
| 1 | ykSH | 無 | 2275 | 1196 | 1339 | 200 |
| 2 | ykSH | 無 | 2240 | 1458 | 1680 | 200 |
| 2 | xJZB | 1215 | 45960 | 45830 | 45924 | 200 |
| 2 | hSf_ | 無 | 3920 | 28239 | 28327 | 200 |
| 3 | ykSH | 無 | 3107 | 1092 | 1348 | 200 |

- 沒有片頭廣告時，大多在正片開始前約 1 s 送出。hSf_ 那次在正片開始後約 24 s 送出。
- 有片頭廣告時，在廣告播放中不送。xJZB 那次在廣告結束、正片開始前 130 ms 送出。另外 3 次有片頭廣告的載入，觀察的 60 s 內沒有送出。
- 送出前，頁面的 `ytInitialPlayerResponse` 已經有 `getAdBreakUrl`（每部影片 4～56 個，去掉查詢字串後都是 `4fa8f0f1`）。

## 和 omniplay 的比較

| 項目 | 只有網頁有 | 只有 omniplay 有 | 兩邊都有 |
|---|---|---|---|
| 查詢參數 | - | - | `prettyPrint` |
| 內文的鍵 | `adBlock`、`params`、`topLevelDomain`、`isProxyAdTagRequest`、`adSignalsInfoString`、`overridePlaybackContext`、`cueProcessedMs`、`currentMediaTimeMs`、`getAdBreakContext` | `videoId` | `context`、`breakIndex`（數字）、`breakPositionMs`（字串）、`clientPlaybackNonce` |
| header | `Content-Encoding`、`Referer`、`X-Youtube-Bootstrap-Logged-In`、`device-memory`、`sec-ch-*`（14 個） | - | `Authorization`、`Content-Type`、`Cookie`、`Origin`、`User-Agent`、`X-Goog-AuthUser`、`X-Goog-Visitor-Id`、`X-Origin`、`X-Youtube-Client-Name`、`X-Youtube-Client-Version` |
| 時段 | `breakIndex=1`，片中位置 | `breakIndex=0`，位置 0 | - |

- omniplay 的 header 名稱來源：`src/youtube_play.rs` 的 `headers`、`src/youtube_catalog.rs` 的 `identity`。
- `context.client` 的鍵這次只記數量（33 個），沒有和 omniplay 比對。

## 記錄規則

- 照決定 204。只記主機、路徑、參數名稱、鍵名、型別、長度、數量、狀態碼、時間、影片 id、SHA-256 前 8 碼。
- 數字值只記 `breakIndex`、`breakPositionMs`、`index` 與 `m_pos_ms`。
- 沒有記 cookie、token、`visitorData`、header 的值。沒有截圖，沒有存影音資料。沒有跳過廣告。
- 頁面一直在 `www.youtube.com`。
