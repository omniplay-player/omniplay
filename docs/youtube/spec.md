# YouTube 播放：spec

- 狀態：lead 定案（2026-12-25，使用者要求開始實作）。
- 依據：
  - 決定：66、68、71、72（含補充）、84，以及本檔第 6 節的 L4、L5 暫定值。
  - 研究：`docs/youtube/research.md`、`research-free.md`、`research-ads.md`。
  - 需求：REQ-YT-020～027、REQ-CLR-001～007（`docs/requirements/multi-service.md`）。
- 使用者已接受 YouTube 使用條款的風險，含服務可能停用帳號（決定 71）。
- 帳號：免費帳號，沒有 Premium（決定 71）。

## 1. 範圍

第 1 版：

- 登入：使用者貼上瀏覽器的 cookie（REQ-YT-025，決定 72 L6）。
- 播放：一般影片，不加密，經 libav 解碼（REQ-YT-024、REQ-CLR-002）。
- 身分：網頁用戶端，User-Agent 是 WebKitGTK 的實際值（REQ-YT-020）。
- PO token：每次播放啟動 1 次 WebKitGTK 輔助程序 `omniplay-ytbg`，用網頁自己的 `WebPoClient` 取得（REQ-YT-021、026、027）。
- 串流：SABR 加 UMP（`src/youtube_sabr.rs`）。`n` 與 signature 在沙箱執行（`src/youtube_jsc.rs`）。
- 廣告：免費帳號的廣告照原樣播放，並照服務的要求回報（REQ-YT-022）。
- 選片資料：首頁推薦、搜尋、訂閱、播放清單（Y-CATALOG）。
- 字幕：取得 PO token 後顯示（REQ-YT-023）。排在播放與廣告之後。

不在第 1 版：

- 租借與購買的影片（Widevine）。
- 直播、Shorts、會員專屬影片。
- 留言、按讚、訂閱等寫入動作。
- Windows 版（WebKitGTK 只有 Linux）。

## 2. 硬界線（YouTube 適用的部分）

- 不跳過、不封鎖、不縮短任何廣告。略過按鈕只照服務的規則顯示，使用者按下才略過（決定 84 L1）。
- 有排定的廣告，但播放器不能照原樣播放時，整部影片停止，畫面提示原因。不改成直接播正片。
- BotGuard 只在不修改的 WebKitGTK 內執行。所有請求的 User-Agent 和引擎回報的值相同。不用其他用戶端身分（Android、iOS、TV）。
- 輔助程序只交回 PO token、有效期、`INNERTUBE_CONTEXT`，另附引擎的 User-Agent 與網頁 `ytcfg` 的 `PLAYER_JS_URL`（都不是機密）。播放器用這個路徑下載 `base.js`，不送 `iframe_api` 等網頁版觀看頁不送的請求。影音資料不經過輔助程序。
- 輔助程序另有 `--user-agent` 模式：只印引擎的預設 User-Agent 就結束。這個模式不連網路，不讀 cookie。選片請求在播放前就要 User-Agent，用這個模式取得（REQ-YT-047）。
- 協定解析失敗時，畫面提示「服務協定改變」，log 寫失敗的欄位。不改用其他用戶端或其他串流（決定 68 L5）。
- 解碼後的畫面與聲音只留在本程序記憶體。分段不寫檔。
- cookie、PO token、`visitorData`、`playbackCookie` 的值不進 log、不進命令列參數、不進環境變數。log 只寫名稱、數量、長度。
- `base.js` 不放進 repo。

## 3. 可以送的請求

只能送下表的請求。要加新的種類，先問 lead。

| 用途 | 請求 | 任務 |
|---|---|---|
| PO token | 輔助程序載入 `www.youtube.com` 的網頁 | Y-PLAY |
| 播放資料 | `POST /youtubei/v1/player` | Y-PLAY |
| 播放器程式 | `GET` 網頁指定的 `base.js` | Y-PLAY |
| 影音 | SABR 的 `POST` 到 `serverAbrStreamingUrl` | Y-PLAY |
| 廣告排程 | `POST /youtubei/v1/player/ad_break` | Y-ADS-PLAY |
| 廣告回報 | 回應中 `pings` 列出的網址（`/api/stats/ads`、`/ytcs/adview`、`/ytcs/adinteraction`、`/ptracking`、`/pagead/aclk` 等） | Y-ADS-PLAY |
| 播放統計 | 回應中 `playbackTracking` 列出的網址（`/api/stats/playback`、`/api/stats/watchtime`） | Y-PLAY |
| 選片資料 | `POST /youtubei/v1/browse`、`/youtubei/v1/search`、`/youtubei/v1/next` | Y-CATALOG |
| 字幕 | `GET /api/timedtext`（帶 PO token） | Y-SUBS |
| 縮圖 | `GET` 回應中的圖片網址（`i.ytimg.com` 等回應指定的主機），不帶 cookie | Y-UI |

- 播放統計照網頁用戶端送，值來自實際的播放狀態。服務靠它判斷播放是否正常。不送時，服務可能判定異常。
- 不送 `log_event` 等遙測請求，比照決定 128 與 196。T5 證實略過時需要時，lead 另外決定。

## 4. 程序與元件

```
omniplay（主程序，不連結 WebKit）
  ├─ youtube_login   cookie 的讀寫（0600）
  ├─ youtube_bg      啟動 omniplay-ytbg，stdin 交 cookie，stdout 讀 3 項
  ├─ youtube_jsc     base.js 的 n 與 signature（rquickjs 沙箱）
  ├─ youtube_sabr    SABR 請求與 UMP 解析
  ├─ youtube_play    player 請求、SABR 迴圈、分段交給 libav、播放統計
  ├─ youtube_ads     廣告排程、廣告影音、回報、略過按鈕
  └─ youtube_catalog browse、search、next → 選片資料
omniplay-ytbg（輔助程序，feature ytbg，WebKitGTK，取得 token 後結束）
```

- 每個元件是 1 個 `src/youtube_<名稱>.rs`，照「一個功能一個檔」。
- `omniplay-ytbg` 只在 Linux build（feature `ytbg`）。打包時和 `omniplay` 放在同一個目錄。

## 5. 播放流程

1. 讀 cookie。沒有 cookie 時，提示先登入，不送請求。
2. 啟動輔助程序，交 cookie 與影片 id。讀回 PO token、有效期、`INNERTUBE_CONTEXT`、引擎的 User-Agent。
3. 輔助程序結束後，送 `player` 請求。`playabilityStatus` 不是 `OK` 時，照它的原因提示，停止。
4. 讀 `streamingData.serverAbrStreamingUrl`、格式清單、`adPlacements`、`playbackTracking`。
5. 下載 `base.js`，在沙箱解 `n` 與 signature。
6. 有廣告時，照第 6 節處理。
7. SABR 迴圈：送請求，讀 UMP，把分段交給 libav。
8. 播放中照 `playbackTracking` 送播放統計。
9. 結束時送最後 1 次統計，log 印 `[youtube] play end`。

## 6. L4、L5 暫定值（lead 決定，2026-12-25）

使用者授權 lead 先定，不等使用者。T2、T4、T6 的結果出來後，lead 再確認。

- **L5（決定 72 的廣告）：維持 A。** 免費帳號的廣告在播放器內照原樣播放，回報照網頁用戶端送。下列任 1 項成立時，改成 B：免費帳號判定「不支援」，YouTube 暫停。
  - T2 證實廣告影音只能經瀏覽器取得。
  - T4 證實回報不能照送。
  - T6 證實服務停止給影音。
- **L4（research-ads 第 8 節，廣告影片的 PO token）：**
  - 輔助程序仍是每次播放 1 次。這 1 次就要取得正片與 `adPlacements` 中所有廣告影片的 token。輔助程序的 stdin 改成接受影片 id 清單。
  - 片中廣告的 id 要等 `player/ad_break` 才知道時，在那則廣告前暫停正片，再啟動 1 次輔助程序。每個廣告時段最多 1 次。輔助程序執行時不解碼（REQ-YT-026）。
  - 廣告影音拿不到時，整部影片停止，提示「這則廣告無法播放」。不跳到正片。
- **Y-ADS-PLAY 合併前的過渡：** Y-PLAY 只播沒有排定廣告的影片。`adPlacements` 不是空的時候，停止播放。SABR 出現 SSAP 的 cue point 時，也停止。2 種情況都提示「這部影片有廣告，播放器還不支援廣告」，不播正片。

## 7. 畫面

- YouTube 的畫面要等 UX-MOCKUP-YT 的示意稿經使用者確認，才實作（使用者要求，2026-12-25）。
- 在那之前：
  - 播放只用命令列 `omniplay yt-play <影片 id>`，用現有的播放視窗。
  - 選片資料只做資料層與單元測試，不接畫面。
- 介面不用 YouTube 的商標、標誌與品牌配色。服務名稱只用純文字。

## 8. 驗收的方式

- CI：協定、解析、cookie 存檔、廣告排程都用假資料做單元測試，不連 YouTube。
- 本機 qa：用使用者的免費帳號實測播放與廣告。cookie 由使用者貼上（`plan.md` 第 7 節）。
- 協定解析與 SABR 路徑的 PR 要跑 regress（決定 191：播放與解碼的路徑）。
