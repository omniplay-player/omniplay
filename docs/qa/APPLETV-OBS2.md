# APPLETV-OBS2：Apple TV 網頁版正片觀察（已登入）

- 日期：2026-12-26，22:13～22:24。
- 瀏覽器：lead 開的測試瀏覽器（CDP 9339，無頭、`--mute-audio`）。使用者自己登入，agent 沒有看登入的畫面與輸入。
- 租約：`tools/nflease.py grant --self APPLETV-OBS2 --minutes 30 --service appletv`。每次播放用 `nflease.py run --service appletv -- node obs2.mjs ...`。22:24 歸還。
- 片子：Slow Horses 第 1 季第 1 集（正片）。只用這 1 部，試了 2 次。第 2 次是為了記 license 回應的欄位，2 次之間照租約規則等 300 s。
- 方法：
  - 節目頁按第 1 個播放鈕（CDP 的滑鼠事件）。
  - 記 Network 事件：方法、主機、路徑、查詢參數與 header 的名稱、狀態碼、大小。
  - 包一層 EME 的函式，只記函式名稱、類型與位元組數。
  - license 的請求與回應只記欄位路徑、數字，以及字串的長度。
- 沒有截圖。沒有記 cookie、token、header 的值、challenge 與 license 的內容、帳號與設定檔的名稱。

## 1. 結論

| 項目 | 結果 |
|---|---|
| 正片能不能播 | 不能。按播放約 5 s 後出現「An Error Occurred / Please try again.」，`<video>` 沒有畫面 |
| 原因 | license 伺服器拒絕。回應的每個 key 都是 `status=-1002`，沒有發 license |
| 正片的加密 | 有。子清單有 `EXT-X-KEY`，`METHOD=SAMPLE-AES`，3 種 `KEYFORMAT`（FairPlay、PlayReady、Widevine） |
| license 路徑和預告片相同嗎 | 預告片沒有加密，沒有 license 請求（APPLETV-OBS1）。正片的主清單和預告片是同一個路徑，但多了子清單與 license 請求 |
| L3 的解析度上限 | 沒有看到。沒有播出畫面 |
| 同時播放的上限 | 沒有看到相關的訊息 |
| 停止時有沒有釋放 license 的請求 | 沒有。license 沒有發出，所以沒有要釋放的 license。停止後 20 s 內沒有 `fpsRequest`，EME 沒有 `remove()` |

判定：Linux Chrome 的 Widevine L3 不能播 Apple TV 的正片。依硬界線「license 伺服器拒絕時，這個平台判定不可行」，結果交給 lead 判定。

## 2. 播放的順序（第 2 次，時間是按下播放後的秒數）

| 秒 | 請求或事件 |
|---|---|
| 0.5 | `GET play-edge.itunes.apple.com/WebObjects/MZPlayLocal.woa/hls/subscription/playlist.m3u8`（主清單） |
| 0.6 | `GET mediaservices.cdn-apple.com/store_bags/hlsjs/atvw/v1/rtc_storebag.json` |
| 0.9 | `GET buy.tv.apple.com/account/web/infoRefresh` |
| 1.0 | `GET tv.apple.com/api/uts/v3/contents/umc.cmc.<id>/player-tabs` |
| 1.2 | 主清單再要 1 次，查詢參數多了 `drmUsed` |
| 1.4 | `GET play-edge.itunes.apple.com/WebObjects/MZPlayLocal.woa/hls/subscription/stream/playlist.m3u8`（子清單，2 個） |
| 2.1 | `GET play.itunes.apple.com/WebObjects/MZPlay.woa/wa/widevineCert`（1510 bytes） |
| 2.1 | EME：`setServerCertificate`（705 bytes），2 個 `createSession`（`temporary`），各 1 個 `generateRequest`（`cenc`，56 bytes） |
| 2.2 | EME：2 個 `message`（`license-request`，1707、1708 bytes） |
| 2.3 | `POST play-edge.itunes.apple.com/WebObjects/MZPlayLocal.woa/wa/fpsRequest` 2 次，狀態碼 200，回應 134、135 bytes |
| 2.4 | EME：沒有 `update`。網頁對 2 個 session 呼叫 `close()` |
| 2.9 | `GET tv.apple.com/api/uts/v3/contents/play-metadata/vod` |
| 2.9 | `POST cma2.itunes.apple.com/rtcjs/v1` 2 次 |
| 3.5 | `POST tv.apple.com/api/np/play/json`（狀態碼 204） |
| 5.1 | 畫面出現「An Error Occurred」 |

第 1 次的順序與大小相同（`fpsRequest` 回應 134、135 bytes，EME 一樣沒有 `update`）。

## 3. license 請求（`fpsRequest`）

- 方法：`POST`，`content-type` 是 JSON。路徑名稱是 `fpsRequest`，但 Widevine 也用這個路徑。
- header 名稱：`accept`、`authorization`、`content-type`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`、`user-agent`、`x-apple-music-user-token`、`x-apple-renewal`。
- 每個 key 送 1 個請求。這次 2 個 key，送了 2 個請求。

請求內文的欄位：

| 欄位 | 型別 |
|---|---|
| `streaming-request.version` | 數字（1） |
| `streaming-request.streaming-keys[].id` | 數字（1、2） |
| `streaming-request.streaming-keys[].lease-action` | 字串（5 個字元） |
| `streaming-request.streaming-keys[].challenge` | 字串（2276、2280 個字元，CDM 的 license 請求） |
| `streaming-request.streaming-keys[].uri` | 字串（146 個字元） |
| `streaming-request.streaming-keys[].key-system` | 字串（18 個字元） |
| `streaming-request.streaming-keys[].adamId` | 字串（10 個字元） |
| `streaming-request.streaming-keys[].isExternal` | `true` |
| `streaming-request.streaming-keys[].svcId` | 字串（12 個字元） |

回應的欄位：

| 欄位 | 值 |
|---|---|
| `streaming-response.version` | 1 |
| `streaming-response.streaming-keys[].id` | 1、2 |
| `streaming-response.streaming-keys[].status` | -1002（2 個 key 都是） |

回應的原文（134 bytes），依記下的欄位與值重組。這個回應沒有識別值，`id` 是請求內的序號：

```json
{"streaming-response":{"streaming-keys":[{"id":1,"status":-1002}],"version":1}}
```

- 第 2 個 key 的回應相同，只有 `"id":2`（135 bytes）。
- 回應沒有 license 的欄位，也沒有錯誤說明的文字。EME 沒有呼叫 `update`，所以 CDM 沒有收到 license。
- `key-system` 的值沒有記，只記了長度 18。`com.widevine.alpha` 是 18 個字元，和播放時用的 key system 相符。

## 4. 播放清單

| 清單 | 結果 |
|---|---|
| 主清單（`hls/subscription/playlist.m3u8`） | 477 個 `EXT-X-STREAM-INF`，51 個 `EXT-X-I-FRAME-STREAM-INF`，403 個 `EXT-X-MEDIA`，23 個 `EXT-X-SESSION-DATA`，有 `EXT-X-CONTENT-STEERING`。沒有 `EXT-X-KEY` 與 `EXT-X-SESSION-KEY` |
| 主清單的解析度 | 12 種，最大 3840×2160 |
| 主清單的 codec | avc1（`64001f`、`640028`）、hvc1（`L123`、`H150`）、dvh1（`05.01`、`05.03`、`05.06`）、`mp4a.40.2`、`mp4a.40.29`、`ac-3`、`ec-3`、`mjpg` |
| 子清單（`hls/subscription/stream/playlist.m3u8`，3 個） | 有 `EXT-X-MAP`，有 3 種 `EXT-X-KEY` |

子清單的 `EXT-X-KEY`：

| `METHOD` | `KEYFORMAT` | `URI` 的形式 |
|---|---|---|
| `SAMPLE-AES` | `com.apple.streamingkeydelivery`（FairPlay） | `skd:` |
| `SAMPLE-AES` | `com.microsoft.playready` | `data:` |
| `SAMPLE-AES` | `urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed`（Widevine） | `data:` |

- 子清單的查詢參數名稱：`cc`、`g`、`cdn`、`t`、`mainAssetAdamId`、`a`、`p`、`st`、`keyInfo`。
- 主清單的查詢參數名稱：`cc`、`svcId`、`a`、`isExternal`、`t`、`brandId`、`id`、`l`、`aec`、`webbrowser`、`vsgn`、`xapsub`。第 2 次多了 `drmUsed`。
- 分段在 `vod-ap-aoc.tv.apple.com` 與 `vod-fa-aoc.tv.apple.com`。

## 5. EME

- 開頁時試的 key system 和 APPLETV-OBS1 相同：PlayReady 與 FairPlay 是 `NotSupportedError`，Widevine 與 ClearKey 可以。
- 請求的 robustness：
  - 開頁時的 4 次（PlayReady、Widevine、ClearKey、FairPlay）沒有設 `robustness`。
  - 播放時的 `com.widevine.alpha` 都是空字串。沒有要求 `SW_SECURE_CRYPTO` 以上的等級，等於 L3。
  - avc1（`42E01E`、`64001f`、`640020`、`640028`）可以。
  - hvc1（`L123`）與 dvh1（`05.01`）是 `NotSupportedError`。
  - 同一個 codec 有時可以、有時 `NotSupportedError`（例如 `64001f`）。原因是每次要求的其他條件不同，這次只記了 codec。
- session 是 `temporary`。`generateRequest` 的 initData 類型是 `cenc`。

## 6. 對帳號的影響

- 第 1 次按的鈕是「Play First Episode」。第 2 次同一個位置的鈕變成「Resume」。
- 畫面沒有播出，但服務記下了這集的觀看狀態。可能的來源是 `POST tv.apple.com/api/np/play/json`。

## 7. 給 lead 的重點

- license 伺服器拒絕了 Linux Chrome 的 Widevine L3 正片請求（`status=-1002`）。依決定 55 與硬界線，不能改用其他路徑。
- 預告片沒有加密，可以播（APPLETV-OBS1）。正片有加密，不能播。
- `-1002` 是什麼意思，這次沒有資料可以確認，例如是不是安全等級不夠。

## 8. APPLETV-OBS2B：非無頭的 Chrome（決定 254 第 2 節）

- 日期：2026-12-26，22:33～22:34。
- 瀏覽器：lead 用 `tools/headless.sh` 啟動的非無頭 Chrome（私有的 Wayland 顯示，`appletv-test` 設定檔，`--mute-audio`，CDP 9339）。`navigator.userAgent` 沒有 `Headless`。
- 租約：`grant --self APPLETV-OBS2B --minutes 20 --service appletv`，用 `nflease.py run` 執行。22:34 歸還。
- 片子：同 1 集，只試 1 次。按鈕是「Resume」（OBS2 留下的狀態）。

| 項目 | 結果 |
|---|---|
| `fpsRequest` | 2 次，狀態碼 200，回應 134、135 bytes |
| 回應的 `status` | 2 個 key 都是 -1002 |
| EME 的 `update` | 沒有。順序和 OBS2 相同：`setServerCertificate`、2 個 `createSession`、2 個 `generateRequest`、2 個 `message`、2 個 `close()` |
| 畫面 | 按播放約 5 s 後出現「An Error Occurred」 |

- 判定：非無頭也是 `-1002`。license 伺服器拒絕的原因不是無頭模式。
