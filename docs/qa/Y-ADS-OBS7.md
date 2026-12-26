# Y-ADS-OBS7：網頁怎麼知道廣告的格式（qa，決定 219，#759）

- 日期：2026-12-25 22:50～23:05（台北）。
- 瀏覽器：lead 開的 9337（`yt-test/chrome`，已登入）。少宣告照 OBS5 第 1 輪：`video/webm`、`vp9`、`vp09`、`opus` 回答不支援（決定 214）。
- 分頁用 `Emulation.setFocusEmulationEnabled` 保持可見。每次載入看到片頭廣告結束，或 25 s 內沒有廣告就換下一次。
- 記錄方式：
  - 在頁面內掛 `fetch`，原樣轉送。
  - `/youtubei/v1/player` 的回應只記類別、有沒有格式、itag。
  - SABR 請求在頁面內解碼，只記欄位編號、f16 的 itag 與 `lmt`、media header 的類別與 itag、網址 SHA-256 的前 8 碼。
  - 影片 id 與網址只留在頁面記憶體裡，不寫檔。
  - 廣告開始的時間：播放器加上 `ad-showing` 的時間。
- 影片 id 的類別：
  - main：網址的 `v`。
  - ad：出現在任何 `youtubei` 回應或 `ytInitialPlayerResponse` 的 `externalVideoId`。
  - other：其他。

## 結果：3 部各 5 次，共 15 次，都沒有片頭廣告

| 影片 | 載入次數 | 片頭廣告 | 正片 `adPlacements` 數 | SABR 請求數 |
|---|---|---|---|---|
| hSf_sSSortI | 5 | 0 | 9 | 7～9 |
| awUH8xkJlAw | 5 | 0 | 5 | 6～7 |
| LXb3EKWsInQ | 5 | 0 | 2 | 6～9 |

- 15 次都沒有 `ad-showing`，所以問題 2（廣告階段的 f16）與廣告階段的網址、media header 都沒有資料。
- OBS6 在同一個瀏覽器看到片頭廣告的影片是 awUH8xkJlAw、ykSHce1y3xQ、xJZB4cPOQTw。這次 awUH8xkJlAw 5 次都沒有。
- hSf_sSSortI 從帳號的觀看紀錄接著播（開始位置約 163～168 s）。另外 2 部從 0 開始。

## 1. `/youtubei/v1/player` 請求

每次載入都有 5 個，都在載入後 1.8～2.3 s 送出。15 次的內容都相同：

| 順序 | 回應的影片類別 | `playabilityStatus` | `adaptiveFormats` | `serverAbrStreamingUrl` | `adPlacements` |
|---|---|---|---|---|---|
| 1、2、4 | 無法解析 | — | 沒有 | 沒有 | 0 |
| 3 | other | 不是 OK | 有，22 個 | 沒有 | 17 |
| 5 | ad | OK | 有，22 個 | 沒有 | 10 |

- 請求的內容讀不到：請求的 body 在頁面內是空的，CDP 的 Network 也看不到這 5 個請求。所以類別用回應的 `videoDetails.videoId` 判斷。
- 第 5 個的影片 id 和 `externalVideoId` 相同。它有 22 個格式，itag：137、248、399、136、247、398、135、244、397、134、243、396、133、242、395、160、278、394、140、249、250、251。
  - 這組格式有 VP9 與 Opus。少宣告不影響 `/player` 回應的格式清單。
  - 沒有 `serverAbrStreamingUrl`。
  - 這個請求在沒有片頭廣告的載入也會送，時間在正片第 1 個 SABR 請求（0.8～1.2 s）之後。
- 正片本身的 `/player` 回應在網頁原始碼裡（`ytInitialPlayerResponse`），不是另外的請求。有 `serverAbrStreamingUrl`，格式 34 個。
- 15 次的 `externalVideoId` 都是 4 個。

## 2. 廣告階段的 f16

沒有資料。正片階段的 SABR 請求都沒有 f16：
- 第 1 個請求的欄位是 1、5、19。
- 之後的請求是 1、2、3、5、19。

## 3. SABR 請求的網址

- 主機和正片的 `serverAbrStreamingUrl` 相同。
- 參數名稱和 `serverAbrStreamingUrl` 比較：
  - 網頁多加 4 個：`cpn`、`cver`、`rn`、`alr`。
  - 原有的參數只有 `n` 的值不同，其他值都相同。
- 所以前 8 碼分類都是「不同」。只拿原有參數算時，前 8 碼在同一次載入內都相同，例如 hSf_sSSortI 第 1 次是 `760c6fa9`。正片網址是 `ac7d47dd`，差在 `n`。
- 廣告階段的網址沒有資料。

## 4. media header

只有 main 的影片 id。正片格式是 398（AV1 720p）與 140，沒有 ad 與 other 的 media header。

## 5. 廣告開始前，正片的分段有沒有送來

沒有片頭廣告，無法判斷。

## 結論

- 這次沒有答到問題 2 與 3 的廣告部分。
- 有 1 個新的觀察：網頁每次載入都送 1 個 `/player` 請求，影片 id 是 `externalVideoId`，回應有 22 個格式，沒有 `serverAbrStreamingUrl`。
- 要回答問題 2，要等到出現片頭廣告的載入。lead 判斷要不要換片或換時間再做。
