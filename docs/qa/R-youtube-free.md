# qa 報告：R-youtube-free

- **Issue／PR：** issue #130，PR #131（合併 commit `1ea7c29`，`--force`）
- **版本：** main（含 `1ea7c29`）。研究文件 `docs/youtube/research-free.md`（563 行）。不屬於任何版本（lead 決定 69）。
- **日期：** 2026-12-15
- **方法：** 逐條讀文件，對照 issue #130 的驗收條件（REQ-YT-030）與研究項目 1～6。不連 YouTube，不用帳號實測。
- **結論：** PASS（條件 1～4）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 6 項各有結論與來源 | PASS | 見下表。每節開頭有「結論：」，第 6 節有結論表。來源是網址或原始碼的檔案與行號，版本在第 0.1 節。不確定的部分標 **[不確定]**，對應第 8 節的 T 編號 |
| 2 免費帳號的判定 | PASS | 第 6.1 節：「有條件可行」，5 個條件，任 1 項不成立就不可行（第 502～510 行） |
| 3 沒有違反硬界線 | PASS | 見「硬界線」 |
| 4 sttc lint | PASS | `0 finding(s)` |

| 研究項目 | 結論 | 行 |
|---|---|---|
| 1 引擎與身分 | 要實測（T1、T2）。WebKitGTK 與 CEF 的比較表，實際 User-Agent | 77～164 |
| 2 BotGuard 與 PO token | 要實測（T3）。3 個開源實作都不是 WebKitGTK | 168～273 |
| 3 程序與記憶體 | 有條件可行：引擎在輔助程序執行，取得 token 後結束 | 277～339 |
| 4 廣告 | 有條件可行，風險高。工作量 5.5～10.5 週 | 343～440 |
| 5 字幕 | 可行，條件是 BotGuard 通過（T7） | 459～488 |
| 6 實測項目 | T1～T7，各有前提、步驟與預期結果 | 528～546 |

## 硬界線

- 身分：只用引擎實際的 User-Agent 與 Linux。參考實作宣稱其他作業系統（NPA）或模擬瀏覽器（BGP、GV 範例）的做法，都標「記錄，不採用」（第 62～68 行）。
- 廣告：不跳過、不封鎖、不縮短，可略過的廣告也完整播放（第 60、509 行）。要求伺服器不給廣告的參數標「不採用」（第 370 行）。
- 影音內容：引擎只產生 token，不播放影片。引擎的多媒體設定關閉（第 289 行）。影音資料不經過引擎（L4）。
- 機密：沒有 cookie、token、API 金鑰的值。`rg` 搜尋 60 字元以上的字串、`AIza`、`ya29.`、cookie 的 `=` 形式：0 筆。實測項目只記錄欄位名稱、狀態碼與數字（第 530 行）。

## 觀察

1. 研究期間在本機用 WebKitGTK 開 1 個空白頁量記憶體（第 19 行、3.2 節）。文件寫明沒有網路請求。這不是 YouTube 的請求，不違反 issue 的限制。但 issue 寫「不安裝引擎」，這次用的是系統已有的套件，沒有安裝。
2. 第 92 行有 1 個帶 query 的網址，是公開論壇的文章網址（`viewtopic.php?f=6&t=...`），不是 token 或帳號資料。
3. L1～L7 要 lead 決定。T3、T4 要等 L1～L3 與輔助程序原型，T1、T5～T7 要使用者的免費帳號。

## 帳號實測 T1、T5、T6、T7（2026-12-15，issue #130，決定 72）

### 環境

- 瀏覽器由 lead 開，使用者登入。qa 只連 lead 指定的 port，沒有連 `9222`。
- 瀏覽器、版本與 `User-Agent`：
  - T1：WebKitGTK 2.54.4 的 MiniBrowser。remote inspector 在 `127.0.0.1:9334`。`User-Agent` 是 `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/60.5 Safari/605.1.15`。
  - T5～T7：Chrome 156.0.8078.47。CDP 在 `127.0.0.1:9333`。`User-Agent` 是 `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/156.0.0.0 Safari/537.36`。
- 記錄方式：
  - 記錄程式在寫檔前過濾，只記主機、路徑、狀態碼、欄位名稱、長度與影片 id。
  - `googlevideo.com` 的路徑只記第 1 段。超過 32 字元的路徑段記成 `<len N>`。
- 過濾檢查：記錄檔 2 個，共 3492 行。比對 `SAPISID`、`__Secure`、`visitorData`、`@gmail`、`Bearer`，0 次。
- 操作：
  - T1 的影片由使用者在 MiniBrowser 點選。
  - T5～T7 用 CDP 的 `Page.navigate` 開首頁，再跳轉到影片頁。縮圖不在畫面內時，直接跳轉到 `/watch`。這次 7 次都是直接跳轉。
  - `Runtime.evaluate` 只讀取縮圖位置與 `ad-showing` 狀態。
  - 開字幕用 CDP 的按鍵輸入（`c`）。
- 廣告：沒有跳過，沒有擋。T5 第 5 部除外，見觀察 1。

### 結果

| 編號 | 預期結果（research-free.md 第 8 節） | 實測結果 | 判定 |
|---|---|---|---|
| T1 | `User-Agent` 和 1.2 節相同，或記下差異。記下格式種類 | `User-Agent` 和 1.2 節相同。格式是 SABR，見「T1」 | PASS |
| T5 | 記下 5 部的結果 | 5 部都有 `adPlacements`，`daiType` 都是空的（用戶端插入）。見「T5」表。SABR 回應的 `CUEPOINT_LIST`、`backoff_time_ms` 沒有取得 | 記錄值（SABR 部分未取得） |
| T6 | 記下請求清單與廣告影音的取得方式 | 前提成立（T5 第 3 部有片頭廣告，1.4～38.7 秒）。廣告期間沒有新的 `player` 請求，影音推定在同一個 SABR 連線（`POST /videoplayback`）。見「T6」 | 記錄值（推定） |
| T7 | 記下參數名稱與長度 | `timedtext` 有 `pot`、`potc`、`c`、`fmt`、`exp`。`pot` 長度 116。SABR 的 PO token 長度沒有取得，無法比較 | 記錄值（比較未完成） |

### T1

- `player` 請求：`POST www.youtube.com/youtubei/v1/player`，回應 200，`playabilityStatus=OK`，影片 id `adleznaPDp8`。
- `context.client`：`clientName=WEB`、`clientVersion=2.20261214.00.00`、`browserName=Safari`、`osName=X11`。
  - WebKit 的 inspector 不帶 `player` 請求的 body。
  - qa 用 1 次只讀的 `Runtime.evaluate` 讀 `ytcfg.get('INNERTUBE_CONTEXT').client`。這組值就是頁面放進 `context.client` 的值。
  - 這段程式在頁面內過濾，只傳回 4 個欄位、`navigator.userAgent` 與路徑，沒有改頁面。
- `streamingData` 的欄位：`adaptiveFormats`（34 個）、`expiresInSeconds`、`formats`、`serverAbrStreamingUrl`。
  - 沒有 `hlsManifestUrl`。
  - `adaptiveFormats[0]` 沒有 `url`，也沒有 `signatureCipher`。
- 影音：`POST *.googlevideo.com/videoplayback`，回應 `application/vnd.yt-ump`，9 次 200。

### T5

| 部 | 影片 id | `adPlacements` 的 `kind` | `adSlots` | `daiType` | `ad-showing` |
|---|---|---|---|---|---|
| 1 | `u2SX3kYvl_Y` | `START` 1、`MILLISECONDS` 3、`END` 1 | 0 | 空 | 沒有出現 |
| 2 | `rXMF29rp0qI` | `START` 1、`MILLISECONDS` 3 | 0 | 空 | 沒有出現 |
| 3 | `wYGuLm90Xq0` | `MILLISECONDS` 3、`END` 1 | 4（`triggerEvent` 有 `SLOT_TRIGGER_EVENT_BEFORE_CONTENT`） | 空 | 1.4～38.7 秒 |
| 4 | `rDTEpiRLNX8` | `START` 1、`MILLISECONDS` 3、`END` 1 | 0 | 空 | 沒有出現 |
| 5 | `jyhCvjhPKw4` | `MILLISECONDS` 3、`END` 1 | 8（`triggerEvent` 有 `SLOT_TRIGGER_EVENT_BEFORE_CONTENT`） | 空 | 2.0 秒開始，120 秒時仍在顯示 |

- `kind` 的值省略了字首 `AD_PLACEMENT_KIND_`。
- `adSlots` 的 `slotType`：第 3 部有 `SLOT_TYPE_PLAYER_BYTES` 2、`SLOT_TYPE_IN_PLAYER` 2、`SLOT_TYPE_ABOVE_FEED` 1。第 5 部有 4、4、3。
- 5 部的 `streamingData` 欄位都是 `adaptiveFormats`、`expiresInSeconds`、`formats`、`serverAbrStreamingUrl`。
- 第 1、2、4 部有 `START` 的 `adPlacements`，但播放時沒有出現片頭廣告。
- 首頁的預覽播放器另外送了 `player` 請求，`kind` 是 `AD_PLACEMENT_KIND_SELF_START`。這些不算在上表。
- `*.googlevideo.com/videoplayback` 的回應：
  - 200：194 次，都是 `application/vnd.yt-ump`。
  - 403：60 次，都是 `text/plain`。
  - 403 對應哪一種請求（GET 或 POST）沒有記錄。播放沒有中斷。

### T6（第 3 部的片頭廣告，1.4～38.7 秒）

| 開始（秒） | 次數 | METHOD | 主機 | 路徑 |
|---|---|---|---|---|
| 1.02 | 8 | POST | `*.googlevideo.com` | `/videoplayback` |
| 1.42 | 1 | GET | `www.youtube.com` | `/api/stats/ads` |
| 1.42 | 1 | GET | `www.youtube.com` | `/ytcs/adview` |
| 1.42 | 4 | GET | `www.youtube.com` | `/ytcs/adinteraction` |
| 1.43 | 2 | GET | `www.youtube.com` | `/ptracking` |
| 1.43 | 1 | GET | `static.doubleclick.net` | `/instream/ad_status.js` |
| 1.89 | 2 | GET | `googleads.g.doubleclick.net` | `/pagead/id` |
| 1.93 | 6 | GET | `*.googlevideo.com` | `/videoplayback` |
| 2.14 | 1 | GET | `www.google.com` | `/pagead/lvz` |
| 2.14 | 1 | GET | `www.google.com.tw` | `/pagead/lvz` |
| 11.46、31.25 | 2 | GET | `www.youtube.com` | `/pagead/aclk` |

- 廣告期間沒有 `POST /youtubei/v1/player`。廣告結束後有 1 次 `POST /youtubei/v1/player/ad_break`。
- 6 次 `GET /videoplayback` 在 5 部影片都有，沒有廣告的影片也有。所以不是廣告專用的請求。
- 推定：廣告影音和正片走同一個 SABR 連線（`POST /videoplayback`）。SABR 的 UMP 內容沒有解析，所以沒有直接證據。
- 回報用的請求：`/api/stats/ads`、`/ytcs/adview`、`/ytcs/adinteraction`、`/ptracking`、`/pagead/aclk`。

### T7

- 影片：`rXMF29rp0qI`（`captionTracks` 1）。字幕在頁面載入後 2.3 秒自動載入，比按 `c` 早。
- `GET www.youtube.com/api/timedtext`，回應 200。
- 參數名稱：`c`、`caps`、`cbr`、`cbrver`、`cos`、`cplatform`、`cplayer`、`cver`、`ei`、`exp`、`expire`、`fmt`、`hl`、`ip`、`ipbits`、`key`、`kind`、`lang`、`opi`、`pot`、`potc`、`signature`、`sparams`、`v`、`variant`、`xoaf`、`xobt`、`xorb`、`xospf`、`xovt`、`xowf`。
- `pot` 長度：記錄到的 `timedtext` 請求共 15 次，都是 116。
- SABR 請求的 PO token 長度沒有取得。PO token 在 SABR 請求的二進位 body 裡，記錄程式沒有解析。所以「`pot` 和 SABR 的 PO token 長度是否相同」沒有結論。

### 觀察（交 lead）

1. T5 第 5 部的廣告在 120 秒時仍在顯示。記錄程式依時間表跳到下一部，所以這個廣告沒有看完。原因可能是廣告長度超過 2 分鐘，也可能是 `ad-showing` 狀態沒有清掉。下次記錄程式要等廣告結束再離開。
2. Chrome 的設定檔有 1 個擴充功能 `cimiefiiaegbelhefglklhhakcgmhkai`。它在 YouTube 頁面載入 `page-script.js`。qa 不知道它的用途。這和「不裝任何擴充功能」的規則不同，請 lead 確認它不會擋廣告。
3. 7 次開影片都是直接跳轉到 `/watch`，所以 Chrome 沒有 `player` 請求，`context.client` 沒有記錄。廣告欄位改從 HTML 的 `ytInitialPlayerResponse` 讀取。
4. T5 的 SABR 欄位與 T7 的長度比較要解析 UMP。要補做時，lead 再派。L1 選定引擎後，T5～T7 要再做 1 次。
5. 瀏覽器沒有關。`~/.cache/omniplay/yt-test/` 沒有動。登入狀態歸還 lead。
