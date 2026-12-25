# YouTube 播放：plan

- 狀態：lead 定案（2026-12-25）。規格見 `docs/youtube/spec.md`。
- 拆法照決定 68：Y-LOGIN、Y-PLAY、Y-CATALOG。廣告與字幕另外拆成 Y-ADS-PLAY、Y-SUBS，畫面拆成 Y-UI。
- 版本與排序由 pm 決定。下面的順序是技術上的前後關係。

## 1. 任務

| 任務 | 內容 | 前提 | 線 | 主要檔案 |
|---|---|---|---|---|
| Y-LOGIN | 貼上 cookie 登入與登出 | 無 | 本機 cargo | `src/youtube_login.rs`、`commands/login.rs` |
| Y-PLAY | 命令列播放沒有廣告的一般影片 | Y-LOGIN | 本機 cargo | `src/youtube_play.rs`、`commands/yt_play.rs`、`src/youtube_bg.rs` |
| Y-PLAY-SABR | SABR 連線把分段交給 engine（`wt/lead-build/y-play-tech.md` 第 2 節） | 無（接上命令時要 Y-PLAY） | 本機 cargo | `src/youtube_media.rs`、`src/engine.rs`、`src/nfsource.rs` |
| Y-CATALOG | 首頁推薦、搜尋、訂閱、播放清單的資料層 | Y-LOGIN | home 或本機 cargo | `src/youtube_catalog.rs`、`src/service.rs` |
| UX-MOCKUP-YT | 5 個版本的版面示意稿 | 無 | design | `docs/design/UX-MOCKUP-YT*.html` |
| Y-ADS-PLAY | 廣告照原樣播放、回報、略過按鈕 | Y-PLAY、T2、T4、T6 | 本機 cargo | `src/youtube_ads.rs` |
| Y-SUBS | 字幕 | Y-PLAY | 本機 cargo | `src/youtube_play.rs` 以外的新檔 |
| Y-UI | YouTube 的畫面 | UX-MOCKUP-YT 確認、Y-CATALOG | design | 依示意稿 |

順序：Y-LOGIN → Y-PLAY → Y-ADS-PLAY。Y-PLAY-SABR 和 Y-PLAY 同時做，主要檔案不重疊。Y-CATALOG、UX-MOCKUP-YT 和它們並行。

## 2. Y-LOGIN

- 指令：`omniplay login youtube`。從 stdin 讀 1 行瀏覽器的 `Cookie` request header。終端機輸入時不回顯。
- 存檔：`~/.config/omniplay/youtube/cookies`，權限 0600。寫入用暫存檔加 `rename`。
- 檢查：要有登入後才有的 cookie 名稱（`SAPISID` 或 `__Secure-3PAPISID`）。沒有時，拒絕存檔，提示「這不是登入後的 cookie」。
- `omniplay logout youtube`：刪除檔案。
- log 只印 cookie 的名稱與數量。
- 不從命令列參數或環境變數讀 cookie（REQ-YT-025）。
- 驗收：REQ-YT-025 的 CI 測試。qa 用使用者貼上的 cookie 執行 1 次輔助程序，log 有 token 長度與有效期。

## 3. Y-PLAY

- 新增 `src/youtube_play.rs` 與命令 `omniplay yt-play <影片 id>`。
- 流程照 spec 第 5 節。
- `youtube_bg`：stdin 改成接受影片 id 清單（spec 第 6 節 L4），輸出加上引擎的 User-Agent。這次只傳正片 1 個 id。
- 請求的 User-Agent 用輔助程序回報的值（REQ-YT-020）。HTTP 用現有的 `ureq`（決定 72 L4）。
- 分段交給現有的 libav 不加密路徑（REQ-CLR-002）。`[video]` 行印 `service=youtube path=clear`。
- 有廣告時，照 spec 第 6 節的過渡規則停止。
- 播放統計照 `playbackTracking` 送，值來自實際的播放狀態。
- 協定錯誤用 `ProtocolChanged` 的提示。
- 驗收：
  - CI：用假的 `player` 回應與假的 UMP 資料播放。有 `adPlacements` 時停止，沒有送 SABR 請求。User-Agent 和輔助程序回報的相同。
  - 本機 qa：用使用者的 cookie 播放 1 部沒有廣告的一般影片 60 秒（REQ-YT-024）。用 `tools/headless.sh`。
  - regress（播放路徑）。
- 技術風險高：review 前 lead 寫審查重點。

## 4. Y-CATALOG

- 新增 `src/youtube_catalog.rs`，用 `browse`、`search`、`next` 取得選片資料。
- `ServiceId` 加 `YouTube`。這會改到很多 `match`。只加分支，YouTube 沒有的功能回 `Unsupported`。
- YouTube 沒有設定檔：設定檔畫面不顯示 YouTube。
- 不接畫面（spec 第 7 節）。只做資料層與單元測試。
- 驗收：CI 用假的回應讀出卡片的 id、標題、頻道名稱、長度、縮圖。

## 5. UX-MOCKUP-YT

- 使用者要求 5 個版本的版面示意稿，做法照 UX-MOCKUP-MERGED。交接單：`wt/lead-build/yt-start.md` 第 2 節。

## 6. Y-ADS-PLAY

- 前提：T2、T4、T6 的結果。lead 依結果確認 L4、L5，再寫技術段落。
- 範圍：用戶端插入的片頭與片中廣告、`pings` 回報、略過按鈕（決定 84 L1）、可見度照實回報（決定 84 L3）。SSAP 等 T1 證實出現再做。
- 合併後拿掉 Y-PLAY 的過渡規則。

## 7. 實測

- 要使用者動手的項目：`wt/lead-build/yt-start.md` 第 3 節。
- qa 的觀察用 Chrome 的測試設定檔 `~/.cache/omniplay/yt-test/chrome/`（啟動時加 `--disable-extensions`）。記錄程式寫檔前就過濾，只記名稱、長度、狀態碼與影片 id。
- 觀察用 Chrome 時，拿到的廣告可能和 WebKitGTK 不同。最後用 omniplay 播放來確認（Y-ADS-PLAY 的實測）。
