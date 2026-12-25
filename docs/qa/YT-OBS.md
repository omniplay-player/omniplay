# qa 觀察紀錄：YT-OBS（YouTube 網頁版的廣告與統計）

- **依據：** lead 的 `yt-obs-t.md`（2026-12-25）、`docs/youtube/research-ads.md` 第 9 節。T5 依決定 197，T6 依決定 84。
- **瀏覽器：** 使用者桌面的 Chrome 測試視窗，CDP `127.0.0.1:9337`，已登入免費帳號。lead 交接到 12:00。
- **日期：** 2026-12-25，08:35～09:50。
- **做完的項目：** T1～T6、82～85。

## 方式

- 記錄程式用 CDP 的 `Network` 事件，在寫檔前過濾。只記主機、路徑、參數名稱、header 名稱、有沒有 cookie、狀態碼、時間、影片 id。
  - googlevideo 的主機寫成 `<edge>.googlevideo.com`。
  - 路徑中 16 字元以上的片段寫成 `<s長度>`。路徑參數（`;` 之後）只記名稱。
  - 寫檔前再掃描 1 次。40 字元以上的字串改成 `<masked長度>`，只記位置。
  - 時間參數只留數字：`cmt`、`st`、`et`、`rt`、`len`。
- SABR 的請求與回應：用 `src/youtube_sabr.rs` 的 `decode_request` 與 `ResponseReader` 解析。分段資料只在記憶體，不寫檔。
  - `VideoPlaybackAbrRequest` 沒有欄位 21 與 24。qa 另外用 protobuf 的外層欄位讀這 2 個欄位，再讀內層的欄位 5～8。
- 頁面的 `Runtime.evaluate` 只讀：`#movie_player` 的 `ad-showing`、`video` 的時間、略過按鈕的位置、`getPlayerResponse()` 的廣告欄位。
- 只有 T5 按了 1 次略過按鈕（`Input.dispatchMouseEvent`）。只有 T6 封鎖 2 個網址。
- 每部影片都用 `Page.navigate` 重新載入。T3 每次開新分頁，做完關閉。
- 結束時瀏覽器回到 `https://www.youtube.com/`，沒有登出，沒有關視窗。

## T1：SSAP 與 SABR 的廣告欄位

12 部，不同頻道，每部播約 2 分鐘。

| 影片 | 長度（秒） | `daiConfig` 的欄位 | `adPlacements` | 廣告種類 | `ad-showing` | 欄位 21 | 欄位 24 | `CUEPOINT_LIST` |
|---|---|---|---|---|---|---|---|---|
| V9Z1TM9x560 | 632 | `sendSsdaiMissingAdBreakReasons` | 3 | 實際廣告 | 有 | 0 | 0 | 0 |
| fFf9Pt27mu0 | 481 | 同上 | 4 | 只有預測 | 沒有 | 0 | 0 | 0 |
| xFlpdz-2oM4 | 577 | 同上 | 3 | 只有預測 | 沒有 | 0 | 0 | 0 |
| fUbeZAeUfWg | 1293 | 同上 | 5 | 只有預測 | 沒有 | 0 | 0 | 0 |
| hSf_sSSortI | 2583 | 同上 | 8 | 實際廣告 | 有 | 0 | 0 | 0 |
| i9I8cDF_VKQ | 61 | 同上 | 沒有 | － | 沒有 | 0 | 0 | 0 |
| U2aqeK7MDxc | 658 | 同上 | 2 | 只有預測 | 沒有 | 0 | 0 | 0 |
| CRuJZdlPO68 | 626 | 同上 | 5 | 只有預測 | 沒有 | 0 | 0 | 0 |
| ES_jsbC0JRc | 797 | 同上 | 沒有 | － | 沒有 | 0 | 0 | 0 |
| awUH8xkJlAw | 828 | 同上 | 4 | 實際廣告 | 有 | 0 | 0 | 0 |
| UA2X9SfRVW0（直播） | 0 | `allowUstreamerRequestAdconfig`、`sendSsdaiMissingAdBreakReasons` | 2 | 只有預測 | 沒有 | 0 | 11 筆 | 22 筆 |
| gl4r64Fkd_s | 15 | `sendSsdaiMissingAdBreakReasons` | 沒有 | － | 沒有 | 0 | 0 | 0 |

- 12 部都沒有 `enableDai`、`enableServerStitchedDai`、`daiType` 這 3 個欄位。`daiConfig` 只有上表的欄位。
- 「只有預測」：`adPlacements` 的內容只有 `clientForecastingAdRenderer`。「實際廣告」：有 `instreamVideoAdRenderer` 與 `adSlotRenderer`。
- 一般影片（11 部）：SSAP 0 部。SABR 請求沒有欄位 21 與 24，回應沒有 `CUEPOINT_LIST`。
- 直播 1 部（`UA2X9SfRVW0`）有 SSAP 的訊號：
  - 請求的欄位 24 共 11 筆。每筆只有欄位 8（`state`），值都是 7（`ssdisabled`）。沒有欄位 5、6、7。
  - 回應的 `CUEPOINT_LIST` 共 22 筆：`type` 1，`event` 2（CONTINUE）與 3（STOP），`identifier` 長度 48，`total_duration_sec` 換算 60000 ms。
  - 頁面沒有出現 `ad-showing`。
- 判定（交 lead）：一般影片的 SSAP 是 0 部。直播的 SSAP 是停用的狀態，用戶端回 `state` 7。

## T2：片頭廣告的取得方式

影片 `V9Z1TM9x560`（T1 的那次），從頁面載入起記錄全部請求。這次有 2 則片頭廣告。

| 時間（ms，從載入算起） | 事件 |
|---|---|
| 77 | `GET /watch`（頁面，`player` 回應在 HTML 內） |
| 1181、1185 | `POST <edge>.googlevideo.com/videoplayback`（SABR）。1185 的回應 `MEDIA_HEADER` 是 `m0eVAT1H_9s` itag 251、397 |
| 1289 | `ad-showing` 出現（第 1 則） |
| 5496 | SABR 回應的 `MEDIA_HEADER` 是正片 `V9Z1TM9x560` itag 251、398（預先緩衝） |
| 12522、17840 | SABR 回應的 `MEDIA_HEADER` 是 `E3Vprhfi9II` itag 250、397（第 2 則） |
| 50103 | 正片開始播放 |

- `ytInitialPlayerResponse` 的廣告 `externalVideoId`：`m0eVAT1H_9s`、`E3Vprhfi9II`。和 SABR 回應的 `video_id` 相同。
- 廣告前和廣告期間都沒有 `/youtubei/v1/player` 請求。整頁只有 1 個 `player` 回應（在 HTML 內）。
- SABR 請求的內文都能用 `decode_request` 解析成 `VideoPlaybackAbrRequest`。
- 判定（依第 9 節）：**B**。廣告的影音由同一條 SABR 送出，`MEDIA_HEADER` 的 `video_id` 是廣告的影片 id。T3、T5、T6 有廣告的 3 次也一樣。
- 其他：每次載入都有 6 個 `GET /videoplayback`，回 403 或 `ERR_NAME_NOT_RESOLVED`。它們不是 SABR，播放不受影響。

## T3：片頭廣告出現的條件

T1 的第 1、2、4 部，各開 3 次新分頁，每次播約 40 秒。

| 影片 | 第 1 次 | 第 2 次 | 第 3 次 |
|---|---|---|---|
| V9Z1TM9x560 | 沒有廣告 | 有廣告（`dBgy70-4JUQ`） | 沒有廣告 |
| fFf9Pt27mu0 | 沒有廣告 | 沒有廣告 | 沒有廣告 |
| fUbeZAeUfWg | 沒有廣告 | 沒有廣告 | 沒有廣告 |

- 9 次的 `player/ad_break` 請求都是 0 次。
- 有廣告的那次，`player` 回應有 `instreamVideoAdRenderer`。沒有廣告的 8 次只有 `clientForecastingAdRenderer`。
- 判斷：片頭廣告由 `player` 回應決定，不由 `ad_break` 決定。
- T1 只有 1 次 `player/ad_break`（`CRuJZdlPO68`，正片約 76 秒，`AD_PLACEMENT_KIND_MILLISECONDS` 的位置）。回應的欄位是 `responseContext`、`playerAds`、`adThrottled`、`trackingParams`，內容只有 `clientForecastingAdRenderer`，沒有播廣告。

## T4：廣告的回報

影片 `V9Z1TM9x560`（和 T2 同一次）。

### `pings` 的清單

`ytInitialPlayerResponse` 的廣告共有 20 個 `pings` 清單。每個項目都沒有 `headers` 欄位。

| 清單 | 目的地（主機與路徑） |
|---|---|
| `impressionPings` | `www.youtube.com/ytcs/adview`、`www.youtube.com/api/stats/ads`、`ad.doubleclick.net/ddm/trackimp/…` |
| `progressPings` | `www.google.com/pagead/aclk`、`ade.googlesyndication.com/ddm/activity_ext/…` |
| `errorPings`、`rewindPings`、`closePings` | `www.youtube.com/ytcs/adinteraction` |
| `mutePings`、`unmutePings`、`pausePings`、`resumePings` | `www.youtube.com/ytcs/adinteraction`、`ade.googlesyndication.com/ddm/activity_ext/…` |
| `skipPings`、`abandonPings`、`completePings` | `www.youtube.com/ytcs/adinteraction`、`ad.doubleclick.net/ddm/activity_ext/…` |
| `activeViewViewablePings`、另 1 個（名稱超過 40 字元，已遮蔽） | `www.youtube.com/pcs/activeview`、`pagead2.googlesyndication.com/activeview_ext` |
| `activeViewMeasurablePings` | `pagead2.googlesyndication.com/activeview_ext` |
| `startPings`、`firstQuartilePings`、`secondQuartilePings`、`thirdQuartilePings`、`fullscreenPings` | `ade.googlesyndication.com/ddm/activity_ext/…` |

- 第三方的目的地依廣告主而不同。`hSf_sSSortI` 那次（T6）只有 YouTube 與 Google 的目的地。

### 廣告期間送出的回報

| 路徑 | 時間（ms） | cookie | header 名稱（`sec-ch-*`、`x-browser-*` 等瀏覽器自動加的以外） |
|---|---|---|---|
| `www.youtube.com/ytcs/adview` | 1478、3522、12615 | 有 | XHR 的那次另有 `x-goog-authuser`、`x-goog-visitor-id`、`x-youtube-ad-signals`、`x-youtube-client-name`、`x-youtube-client-version`、`x-youtube-datasync-id`、`x-youtube-device`、`x-youtube-identity-token`、`x-youtube-page-cl`、`x-youtube-page-label`、`x-youtube-time-zone`、`x-youtube-utc-offset`。圖片的那次沒有 |
| `www.youtube.com/api/stats/ads` | 1479、12616 | 有 | 同上一列的 `x-goog-*`、`x-youtube-*` |
| `www.youtube.com/ytcs/adinteraction` | 1480、3523、12519、12616、12684、42798、42799、49901 | 有 | 同 `adview`：XHR 有 `x-youtube-*`，圖片沒有 |
| `www.youtube.com/pcs/activeview` | 3715、4715、14827 | 有 | 有的有 `x-youtube-*`，有的沒有 |
| `www.google.com/pagead/aclk` | 11489、12519、22675、42646 | 有 | `origin`、`referer`，沒有 `x-youtube-*` |
| `ad.doubleclick.net/ddm/trackimp/…` | 3584、12678 | 有 | `referer`（1 次另有 `origin`） |
| `ade.googlesyndication.com/ddm/activity_ext/…` | 12617～42646，共 6 次 | 沒有 | `referer` |
| `pagead2.googlesyndication.com/activeview_ext` | 12617、14827 | 沒有 | `referer` |

- 第 1 則廣告在 1289 ms 開始，第 2 則在 12728 ms 開始。
- `progressPings` 的 `offsetMilliseconds` 是 10000、11000、10000、30000、30000。`/pagead/aclk` 的時間：第 1 則開始後 10.2 秒、11.2 秒，第 2 則開始後 9.9 秒、29.9 秒。和 offset 一致。
- 每個路徑都對應到 1 個以上的清單。

## T5：略過

影片 `hSf_sSSortI`（第 1 次的 `V9Z1TM9x560` 沒有廣告，換這部）。

- 廣告 `cZDebplUiRU` 在 1871 ms 開始。略過按鈕在 7956 ms 出現（廣告 5.9 秒）。
- 8101 ms 按 1 次略過按鈕。8605 ms 回到正片。
- 按下後 5 秒內的請求：

| 按下後（ms） | 請求 |
|---|---|
| 0 | `GET www.youtube.com/ytcs/adinteraction`（`skipPings` 的目的地） |
| 2、7 | `POST www.youtube.com/api/stats/watchtime` |
| 3 | `POST www.youtube.com/api/stats/qoe` |
| 7、8 | 播放器的 `endscreen.js` 等腳本 |
| 174 | SABR `POST /videoplayback`（之後的回應是正片 `hSf_sSSortI`） |
| 3302 | `POST www.youtube.com/api/stats/qoe` |

- 有 `skipPings` 的網址（這則廣告的 `skipPings` 只有 `/ytcs/adinteraction`）。
- 5 秒內沒有 `/youtubei/v1/log_event`。
- 同一時段的第 2 則廣告（`DPK3PGxnEiE`）沒有播放，直接回到正片。
- 回到正片後，`video` 是暫停的狀態（`paused`）。qa 沒有再按播放。

## T6：封鎖 2 個網址

影片 `hSf_sSSortI`。`Network.setBlockedURLs` 只封鎖 `*/instream/ad_status.js*` 與 `*/pagead/id*`。做完已解除（`blockCleared: true`）。

- Chrome 擋下的請求：`static.doubleclick.net/instream/ad_status.js` 1 次，`googleads.g.doubleclick.net/pagead/id` 3 次（`blockedReason: inspector`）。
- 廣告：
  - 第 1 則 `tV9_5ruXS88`：2038 ms 開始，播到 135212 ms（約 133 秒，沒有略過）。
  - 第 2 則 `klYzkvyfIMc`：142272 ms 開始，播到 162508 ms。
  - 2 則都完整播放。中間在 135212 ms 有 1 次 7 秒的暫停。
- 正片：162508 ms 開始播放。記錄在 165 秒停止，所以正片只記到約 3 秒。
- SABR `/videoplayback`：21 次，都是 200。沒有 403。`MEDIA_HEADER` 有 2 則廣告與正片的 id。
- `pings`：`/ytcs/adview` 3 次、`/api/stats/ads` 2 次、`/pagead/aclk` 4 次、`/ytcs/adinteraction` 8 次、`/pcs/activeview` 3 次。這則廣告的清單目的地都有送出。
- 判定（依第 9 節）：廣告與正片都播放，沒有 403。**C4 成立**。
- 其他：`/api/stats/qoe` 與部分 `/ptracking` 在 CDP 顯示 `ERR_ABORTED`。沒有封鎖的 T1、T5 也一樣，和封鎖無關。

## 82、83：播放清單

用頁面上的連結切換（SPA），記錄 `/youtubei/v1/browse` 的請求內文（gzip，解壓後只讀欄位名稱與 `browseId`）。

| 項目 | 操作 | 請求 | `browseId` |
|---|---|---|---|
| 83 | 「你」頁面按「播放清單」，網址變成 `/feed/playlists` | `POST /youtubei/v1/browse?prettyPrint`，內文欄位 `context`、`browseId` | `FEplaylist_aggregation`（固定字串，長度 22） |
| 82 | 清單頁按第 1 個 `PL` 開頭的清單，網址變成 `/playlist` | 同上 | 字首 `VLPL`，長度 36，字元是 base64url |

- 清單頁有 12 個 `PL` 開頭的清單、`WL`（稍後觀看）與 `LL`（喜歡的影片）。
- 清單頁也會列出收藏的其他人的清單。qa 沒有確認第 1 個 `PL` 清單的擁有者。
- 第 1 次嘗試在首頁按側邊欄的連結。側邊欄收起，按到首頁的縮圖區，觸發 2 次預覽的 `player` 請求，沒有進入影片頁。

## 84、85：播放統計

影片 `ES_jsbC0JRc`（沒有 `adPlacements`，沒有廣告），播約 2 分鐘。正片在載入後 1923 ms 開始。

| 送出時間（從正片開始算起，秒） | `cmt` | `st` | `et` | cookie | 方法 |
|---|---|---|---|---|---|
| 2.4 | 2.529 | 0 | 2.529 | 有 | POST |
| 12.3 | 12.437 | 2.529 | 12.437 | 有 | POST |
| 22.3 | 22.437 | 12.437 | 22.437 | 有 | POST |
| 35.3 | 35.437 | 22.437 | 35.437 | 有 | POST |
| 75.3 | 75.437 | 35.437 | 75.437 | 有 | POST |
| 115.3 | 115.437 | 75.437 | 115.437 | 有 | POST |

- 84：間隔是 10、10、13、40、40 秒。其他沒有廣告的影片也一樣：`i9I8cDF_VKQ` 在 5.3、15.4、25.3 秒，`CRuJZdlPO68` 在 9、19、29、55、95 秒。
- 第 1 次的時間不固定（2～9 秒）。之後 2 次間隔 10 秒，再來間隔 40 秒。
- 載入新頁面時，會先送 1 次上一部影片的 `watchtime`（`cmt` 是上一部的位置）。
- 85：所有 `/api/stats/watchtime` 都帶 cookie（12 部影片都一樣）。header 也有 `x-goog-*`、`x-youtube-*`。
- 主機是 `www.youtube.com`，方法是 `POST`。

## 其他

- 帳號：播放的影片會進帳號的觀看紀錄，共約 30 次播放。沒有改播放清單、沒有訂閱、沒有按讚。
- 有 5 次 T1 的記錄因為掃描到長字串沒有寫檔，修正遮蔽的方式後重新播放。
- 3 次 T1 的記錄檔留下廣告網址的路徑參數值（廣告編號）。檔案只在 scratchpad，qa 寫報告前已清掉。之後的記錄程式在寫檔前就去掉。
