# 本機佇列（`docs/process/autoflow.md` 第 2 節）

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。cargo 名額 2 個，`py` 另計最多 2 個。

「主要檔案」欄（決定 195，autoflow 第 9 節第 6 點）：本機線與 home 線並行。需要 Linux（CDM、Wayland、PipeWire、Linux 播放、Linux 帳號實測）的任務排本機線，其他排 home 線。同一個檔案不給 2 條線同時改：另一條線在改的檔案，排在後面或從它的分支開工（決定 186）。已結束的列寫 `—`。

| 順序 | TaskID | 角色 | 主要檔案 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|---|
| 155 | Y-ADS-REQ3B | swe | `proto/youtube/sabr.proto`、`src/youtube_sabr.rs`、`src/youtube_media.rs`、`src/youtube_open.rs`、`src/youtube_play.rs`、`src/userenv.rs` | Done（qa PASS，`docs/qa/Y-ADS-REQ3B.md`）：UMP part 46 只在開 `f38` 時出現，每個回應都有，media 0 bytes。`viewport`、`f72` 正常播放。lead 依結果決定 f38、f72 怎麼送（第 151 列 #874、第 137 列 #854） | #884 | — |
| 187 | TD-ADS-BREAK-KEYS | swe | `src/youtube_ads.rs`、`src/youtube_play.rs` | Done（cb3ccfb5，PR #935）：驗收 1、2 由 CI 與審查確認；決定 222 檢查 PASS（登入 shown=1155、未登入 shown=1158，結束碼 0） | #934 | 第 186 列合併（合併前） |
| 188 | Y-ADS-OBS11 | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/Y-ADS-OBS11.md`）：網頁不為片頭送 `ad_break`，7 個都是 `breakIndex=1` 的片中位置。內文沒有 `videoId`，有 `params`（等於 `getAdBreakUrl` 的 token）。等 lead 寫 #932 Redo 的第 1 件 | #932 | — |
| 189 | Y-ADS-AD-FORMAT | swe | `src/youtube_ads.rs`（`parse_stream`）、`src/youtube_play.rs`、`src/youtube_media.rs` | Done（d94d6eb6，PR #937，`docs/qa/Y-ADS-AD-FORMAT.md`）。#932 驗收 3 的 VP9 278 部分已解決；HTTP 500 部分看第 190 列 | #936 | 第 187 列合併（合併前） |
| 190 | Y-ADS-BREAK-PARAMS | swe | `src/youtube_ads.rs`、`src/youtube_play.rs` | Done（9972c0d6，PR #940，`docs/qa/Y-ADS-BREAK-PARAMS.md`）。第 186 列 #932 驗收 3 重驗進行中，結果出來後 pm 決定第 86 列 #869 的 hold | #938 | 第 189 列合併（合併前） |
| 191 | TD-PATROL-X1 | py（工具） | `tools/patrol.py`、`tools/test_patrol.py` | Merged（615e07d4，PR #941）。coordinator 確認看門狗讀到 queue-x1 後 pm 判 Done | #939 | — |
| 192 | TD-NFLEASE-X1 | py（工具） | `tools/nflease.py`、`tools/test_nflease.py`、`handoff/NETFLIX-SESSION.md` | Done（da494507，PR #948）。驗收 2（lead 在 x1 的空票流程）PASS | #945 | — |
| 193 | DOC-USAGE-WIN-LOGIN | py（文件） | `docs/usage.md` | Done（d6020d9f，PR #947）。只有文件，pm 判 Done | #946 | — |
| 194 | Y-ADS-OBS12 | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/Y-ADS-OBS12.md`）：片中廣告的 config 與網址在 `ad_break` 回應的 `adSlots`…`playerVars.player_response`（和片頭相同結構）；廣告後用原本正片的 config 從位置 +18 ms 接著播，沒有重取 `player`。等 lead 定 Y-ADS-MIDROLL（第 145 列 #864）的做法 | #864 | — |
| 195 | DOC-USAGE-NF-LOGIN | py（文件） | `docs/usage.md` | Done（514399b6，PR #950）。只有文件，pm 判 Done | #949 | — |
| 196 | Y-ADS-MIDROLL-BROWSE | swe | `src/youtube_open.rs`、`src/browse.rs`（必要時 `src/ui.rs`）；程式庫不改 | Done（PR #970，731af7c3，0.23.1；qa `docs/qa/Y-ADS-MIDROLL-BROWSE.md`）：222 PASS，`q` 離開續播 PASS（`Esc` 不離開是 REQ-YT-121 的規定），片中路徑沒有執行到（不算 FAIL，#973 合併後和 #864 第 2 項一起重跑）。手冊第 648 行另開第 215 列，離開時沒送統計另開第 216 列（lead `lead-951-qa.md`） | #951 | — |
| 197 | DEF-YT-AD-FAIL-SKIP | swe | `src/ui.rs`、`src/bin/omniplay/commands/yt_play.rs`、`src/browse.rs` | Done（ba3a41fd，PR #960）。review 與 CI 驗收；qa 決定 222 檢查 PASS（已登入 shown=1158、未登入 shown=1157，結束碼 0，part 46=0） | #954 | — |
| 198 | TD-PATROL-REMOTE-FLAKY | py（工具） | `tools/patrol.py`、`tools/test_patrol.py` | Done（c10e244c，PR #957）。只有工具，驗收由 review 與 CI 的單元測試，pm 判 Done | #956 | — |
| 199 | FORMAL-ADS-MIDROLL | py（文件） | `docs/formal/ads.tla`、`ads.cfg`、`ads.md` | Done（5f6dba3b，PR #961）：只有文件，CI 的 TLC 驗過。反例（第 6.3 節）交第 152 列 #878（決定 242）。之後的模型任務：#878 合併後 `StopAtBreak` 改 TRUE；#959 合併後 `ads.md`「main 現在的行為」的更正（r959） | #958 | — |
| 200 | Y-ADS-ABOVE-FEED | swe | `src/youtube_ads.rs`（`parse_placements`）、`src/youtube_play.rs`（`during_video`）與測試 | Done（0f9d2da0，PR #963，0.23.1）：#973 合併後 #864 第 2 項重驗 PASS，ABOVE_FEED 橫幅不再讓 204500 停止 | #962 | — |
| 201 | Y-ADS-OBS13 | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/Y-ADS-OBS13.md`：204500 的網頁回應 4 次都只有預測；113566 有 1 次同時有 `SLOT_TYPE_ABOVE_FEED`（頁面橫幅的 renderer，沒有影片）與 `SLOT_TYPE_PLAYER_BYTES`（`instreamVideoAdRenderer`），網頁播了影片廣告再接正片。沒有看到網頁對 ABOVE_FEED 在播放器做別的事，不推翻判斷）。9337 已收回（fe7f764a） | #864 | — |
| 202 | TD-FLAKY-ADS-SEEK | swe | `src/youtube_ads.rs`（測試與 `held`、`gated`） | Done（baa5ff0d，PR #969）。只改測試，review 與 CI 確認，pm 判 Done | #964 | — |
| 203 | Y-ADS-ABOVE-FEED-LOG | swe | `src/youtube_ads.rs`（`parse_placements`、`names_a_video`）與測試 | Done（6c5bc247，PR #967）。6c5bc247 的 log（qa）：決定 222 PASS；`ykSH` 4 次仍在 204500 `stop`，1 個 ABOVE_FEED 項目的路徑是 `aboveFeedAdLayoutRenderer.renderingContent.topBannerImageTextIconButtonedLayoutViewModel.?`（鍵名以 `videoId` 結尾，不在連結底下），已交 lead 定規則 。lead 決定 246 已依路徑定規則（第 206 列），pm 判 Done；之後 pm 判 Done | #966 | — |
| 204 | FORMAL-ADS-SYNC | py（文件） | `docs/formal/ads.md`、`docs/formal/ads-current.cfg.txt` | Done（34b64b80，PR #968）。只有文件，CI 的 TLC 驗過。`StopAtBreak` 留到第 152 列 #878 合併後再改 | #965 | — |
| 205 | TD-YT-UNLISTED-NOWAIT | swe | `src/youtube_media.rs`、`src/youtube_play.rs`、`src/youtube_ads.rs` | Done（pm 2026-12-27，lead `lead-971-qa2.md`：分段後 #971 的路徑 2 版相同，第 1 段另開 #1147）。Merged（PR #987，76bb8ec1，0.23.1）：qa 照 r959 的方法比較開播到第 1 個畫格的時間（已登入平均和 v0.23.0 相差 0.2 s 以內），加決定 222 檢查。qa（`docs/qa/TD-YT-UNLISTED-NOWAIT.md`）：222 PASS；開播平均快 0.270 s（PASS），拿掉 v0.23.0 的 1 輪離群值時慢 0.244 s，lead `lead-971-qa.md`：資料不能判斷，重量 1 次（低負載，各 10 輪交替，用 log 時間，判斷用中位數，丟幀低負載仍超過 1% 交 lead），結果交 pm 判定 | #971 | — |
| 206 | Y-ADS-ABOVE-FEED-2 | swe | `src/youtube_ads.rs`（`parse_placements` 的 ABOVE_FEED 段）與測試 | Done（PR #973，97a7add4，0.23.1）：222 PASS，#864 第 2 項重驗 PASS（4 次沒有 `not known`，第 4 次片中廣告播完接著播）。選片畫面的 `ykSHce1y3xQ` 重跑（#951 第 3 項）還沒做，不擋 | #972 | — |
| 207 | DEF-YT-WATCH-CLIP | design | `src/browse_youtube_watch.rs`、`docs/design/DEF-YT-WATCH-CLIP.md` | Done（PR #978，79c1a52b，0.23.1；qa `docs/qa/DEF-YT-WATCH-CLIP.md`：真實回應 chapters=7，修改前 14，章節 PASS）。章節列 hover 反白在第 213 列 #980 驗收第 8 點 | #974 | — |
| 208 | Y-WATCH-WEB-OBS | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/Y-WATCH-WEB-OBS.md`，7f8347de）：已轉 sa 改 REQ-YT-066～070 | — | — |
| 209 | Y-POPUP-PLAY | swe | `src/browse.rs`、`src/ui.rs`、`src/window_state.rs`、`src/app_window.rs` | Done（PR #985，c1ffc68c，0.24.0；qa `docs/qa/Y-POPUP-PLAY.md`：222 與 REQ-YT-140～144 PASS）。CPU 剩下的 3 回合不量（lead `y-overlay-card.md` 第 5 節），改在第 230 列量 | #976 | — |
| 210 | Y-POPUP-PLAY-UI | design | `docs/design/Y-POPUP-PLAY.md`、播放視窗的標題列與控制（檔案由 design 文件定）、`docs/usage.md`（返回按鈕那一句）、`src/ui.rs`、`src/player_bar.rs`、`src/browse.rs`（只限交章節的幾行） | Done（PR #997，2bf018a4，0.23.1；qa `docs/qa/Y-POPUP-PLAY-UI.md`）：222、headless 拖曳與最大化、沒有返回按鈕、章節分段、Netflix 照舊都通過。拖曳照 log 判 PASS，不在真桌面實測（lead `lead-995-qa.md`）。共用播放畫面設定符合 REQ-YT-122、141 | #995 | — |
| 211 | DEF-YT-SUBS-VTT | swe | `src/youtube_subs.rs`、`src/youtube_play.rs`（只改 1 行：`WEB_CLIENT_NAME` 改 `pub(crate)`） | Done（PR #982，28b10848，0.23.1；qa `docs/qa/DEF-YT-SUBS-VTT.md`：驗收 4 PASS，2 部都顯示字幕，沒有 `load failed`） | #977 | — |
| 212 | Y-WATCH-WEB-DATA | swe | `src/youtube_catalog.rs`（必要時 `src/browse_youtube.rs` 的 `YtSource`） | Done（PR #986，41fe5539，0.23.1）：只改資料解析，驗收都是單元測試（CI），畫面沒有改變 | #979 | — |
| 213 | Y-WATCH-WEB-LAYOUT | design | `src/browse_youtube_watch.rs`、`docs/design/Y-WATCH-WEB-LAYOUT.md`（必要時 `src/theme.rs`），不改 `src/browse.rs` | Done（PR #990，9350bf2a，0.23.1；qa `docs/qa/Y-WATCH-WEB-LAYOUT.md`：真實回應 4 項，假資料補測說明展開、章節卡片、排序、第 8 點） | #980 | — |
| 214 | Y-WATCH-WEB-HOOKS | swe | `src/browse.rs`、`src/browse_youtube_watch.rs` | Done（PR #999，63e9a586，0.24.0；qa `docs/qa/Y-WATCH-WEB-HOOKS.md`：222 PASS，第 2 項通過，第 3 項跳轉通過；跳過片中位置的廣告部分服務沒送廣告，lead `lead-981-item3.md` 判定通過，由單元測試涵蓋） | #981 | — |
| 215 | DOC-USAGE-YT-WINDOW | py（文件） | `docs/usage.md` | Cancelled（lead r985 第 1 點）：PR #985（#976）已把 `docs/usage.md` 改好，lead 准留著。「左上角的返回按鈕」那一句交第 210 列 | — | — |
| 216 | DEF-YT-STATS-EXIT | swe | `src/youtube_play.rs`、`src/youtube_open.rs`、`src/bin/omniplay/commands/browse.rs`（不改 `src/browse.rs`、`src/ui.rs`） | Done（pm 2026-12-27，qa 5 項通過）。Merged（PR #984，d22f28a3，0.23.1）：qa 照 #983 驗收第 5 點實測（`Q`、`Backspace`、全螢幕 `Esc` 再 `Q`、離開後立刻關視窗、`yt-play` 時間到）與決定 222 檢查 | #983 | — |
| 217 | FORMAL-ADS-NOWAIT | py（文件） | `docs/formal/ads.tla`、`docs/formal/ads.md`（必要時 `.cfg`） | Done（PR #998，7ab8fc68）：只改 `docs/formal/`，TLC 通過（PR 與 CI）。略過後的例外與 review 觀察由第 221 列 #1000 處理 | #988 | — |
| 218 | TD-POPUP-WINDOW-FAIL | swe | `src/browse.rs` | Done（PR #996，4bbe150c，0.23.1）：驗收都是單元測試（CI），本機 regress pass=16 diff=0 | #989 | — |
| 219 | TD-YT-FAKE-WATCH | py（測試資料） | `tests/fixtures/browse/gen-youtube.py`、`youtube-watch-*.json`、`youtube-comments-*.json` | Done（PR #994，c7428347）：只改 `tests/fixtures/browse/` 與 1 張截圖，驗收由 PR 與 CI 確認。PR #990 合併後一行試播看得到新欄位 | #991 | — |
| 220 | TD-YT-CATALOG-ADLIKE | swe | `src/youtube_catalog.rs`（只加 1 個測試） | Done（PR #993，a71cd63e，0.23.1）：lead 准擴大 Scope，`collect()` 不往 `adSlotRenderer` 裡面找；加 REQ-YT-066 驗收 (9) 的測試（CI） | #992 | — |
| 221 | DEF-YT-SKIP-UNLISTED | swe | `src/youtube_media.rs`（`State::active`、`Inner::apply`）、`docs/formal/ads.tla`、`docs/formal/ads.md` | Done（PR #1001，5f048318，0.23.1；qa `docs/qa/DEF-YT-SKIP-UNLISTED.md`：222 PASS） | #1000 | — |
| 222 | DEF-YT-SKIP-UNLISTED-MID | swe | `src/youtube_play.rs`（`set_skipped`）、`src/youtube_media.rs`（`unlisted_stops`）、`docs/formal/` | Done（PR #1004，bc35d8d1，0.24.0；qa `docs/qa/DEF-YT-SKIP-UNLISTED-MID.md`：222 PASS） | #1002 | — |
| 223 | TD-WATCH-LAYOUT-LOG | design | `src/browse_youtube_watch.rs` | Done（PR #1005，67202910，只有工具；只改版面 log，不跑 regress，qa 不用實測）：#981 第 2、3 項改用新 log 補確認 | #1003 | — |
| 224 | APPLETV-OBS1 | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/APPLETV-OBS1.md`）：Linux 的 Chrome 開得了，預告片能播。HLS（fMP4），預告片沒有加密，沒有 license 請求。Widevine L3 只有 avc1 加 AAC，不支援 PlayReady 與 FairPlay。正片要登入。加密正片、license 協定與解析度上限在第 226 列 OBS2 看 | — | — |
| 225 | TD-LEASE-APPLETV | swe | `tools/nflease.py`、`tools/test_nflease.py` | Done（PR #1007，746bb465，只有工具；qa 不用實測，Netflix、Disney+ 行為不變） | #1006 | — |
| 226 | APPLETV-OBS2 | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/APPLETV-OBS2.md`）：正片不能播。license 伺服器拒絕 Linux Chrome 的 Widevine L3，每個 key 都是 `status=-1002`，沒有發 license。正片有 `EXT-X-KEY`（`SAMPLE-AES`，FairPlay、PlayReady、Widevine 3 種）。L3 解析度上限、同時播放上限沒有看到。沒有發 license，所以沒有要釋放的。租約 22:24 歸還。服務記下了這集的觀看狀態。結果交 lead 判定 | — | — |
| 227 | R-APPLETV | swe | `docs/research/R-APPLETV.md` | Done（PR #1030，edb1ae98，只有文件，不用 qa；swe-501，基底 origin/main，決定 254 補充 4，加「商店區域從哪裡取得」，py，決定 254 補充 3，lead `lead-appletv-feasible.md`）：恢復派 swe。Apple TV 在 Linux 可以播（Widevine L3，上限約 SD，864 寬）。研究播放路徑（決定 55 第 1 種路徑）、CDM 對 cbcs 的支援、license 的續約與釋放、登入狀態、同時播放的上限、區域。只讀紀錄，不播放。第 1 個播放任務要同時改 `display_guard.py`。lead 審查重點（`r1024.md` 第 3、4 節）：多個 session 拆成第 246 列；條款 U1 由使用者決定，回答前不開 Apple TV 登入與播放任務，不做 T1～T4；L2～L4 照 lead 的判斷 | #1024 | — |
| 228 | UX-SEEK-OBS | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/UX-SEEK-OBS.md`）：每次 10 s，左右對稱 60×60，約 600 ms 淡出。DOM 裡連按不累加（元素名稱一直是 `forward-10`）。圖示、畫面上的秒數寫法、畫面上有沒有累加沒有確認。租約已歸還，license 隨播放頁關閉釋放。已轉 sa 寫 REQ-UX-* | — | — |
| 229 | UX-SEEK-FEEDBACK | design | 新檔（例如 `src/player_seekfx.rs`）、`ui::Player` 只加呼叫 | Done（PR #1016，361bbe4d，0.25.0；qa `docs/qa/UX-SEEK-FEEDBACK.md`：222 通過；→ 連按 +10～+40 秒，不是閃爍。lead 與 sa：REQ-UX-103 停留時間不改，理由寫在 REQ-UX-104 (a)。← 的左右對稱由 REQ-UX-103 的單元測試（CI）涵蓋，lead 同意依 qa 結果判 Done） | #1009 | — |
| 230 | Y-OVERLAY-PLAY | design | `src/browse.rs`、`src/ui.rs`、`src/window_state.rs`、`src/app_window.rs`、`docs/usage.md` | Done（PR #1013，7a5416cd，0.25.0；qa `docs/qa/Y-OVERLAY-PLAY.md` 全部通過：決定 222、REQ-YT-150～154、X11 全螢幕、真的影片加廣告、資訊列與滑鼠移開不關閉；CPU 新 28.0%、舊 30.3%，丟幀都是 0） | #1008 | — |
| 231 | YT-RESUME-OBS | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/YT-RESUME-OBS.md`，bfdf1a77）：omniplay 已登入播 60 s 後服務有記下位置，但約 7 分鐘後才看得到（百分比 10）。網頁版直接開網址從 0 開始。新版卡片用 `lockupViewModel` 的 `startPercent` 與 `startTimeSeconds`，搜尋結果用 `thumbnailOverlayResumePlaybackRenderer.percentDurationWatched`。未登入不續播，`localStorage` 沒有位置，所以未登入不做（決定 252 第 4 點）。已轉 sa | — | — |
| 232 | Y-RESUME-POS | swe | 第 1 段：`src/youtube_catalog.rs`、`src/youtube_resume.rs`（新檔）。第 2 段：`src/browse_youtube.rs` | Done（PR #1014，7a425a03，0.25.0；qa `docs/qa/Y-RESUME-POS.md`：222 通過；同一次執行的記憶體續播通過（停在 69 s，再開從 69 s）。第 7 點服務的位置：網頁版搜尋結果也沒有進度欄位，lead 判定「服務未提供，未確認」，不算缺陷。lead：以後 qa 在別的實測順便看 1 次服務有沒有記下 omniplay 的位置，有問題再開缺陷） | #1010 | — |
| 233 | Y-CHANNEL-OBS | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/Y-CHANNEL-OBS.md`，bfdf1a77）：頻道頁用 `browse`，`browseId` 是頻道 id，`params` 照分頁資料的值。從觀看頁進來只要 `browseId`。「影片」分頁每頁 30 部，下一頁用 `continuation`。分頁數依頻道不同，照 `tabs[]` 顯示。已轉 sa | — | 第 231 列（同一次 9337） |
| 234 | Y-CHANNEL | swe 加 design | `src/youtube_catalog.rs`（解析）、`src/browse_youtube_channel.rs`（新檔）、`src/browse_youtube.rs` 與 `src/browse_youtube_watch.rs`（入口） | Done（PR #1019，57e1a5ca，0.25.0；qa `docs/qa/Y-CHANNEL.md`：決定 222、「已訂閱」、首頁與訂閱頁卡片的頻道 id 通過；1 張卡片沒有頻道 id 時名稱不是連結，是設計的行為） | #1011 | — |
| 235 | APPLETV-OBS2B | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/APPLETV-OBS2.md` 第 8 節）：非無頭的 Chrome 也是 `status=-1002`，沒有發 license。無頭模式不是原因。依決定 254，Linux 判不可行，lead 寫最後的判定並告訴使用者 | — | — |
| 236 | Y-HOME-STYLE-MOCK | designer（只有文件） | `docs/design/Y-HOME-STYLE-MOCK.html` | Done（PR #1022，0601f58a，只有文件：示意稿與使用者確認紀錄，第 3 版「左圖右文」、畫頭像）。實作是第 242 列 #1023 | #1012 | — |
| 237 | Y-HOME-LOOK-QA | qa | —（實測，文件） | Done（qa `docs/qa/Y-HOME-LOOK-QA.md`，eca866e8）：3 點都不是缺陷，不交 triage。(1) 灰色方塊是左側導覽「首頁」的底色，照 `docs/design/Y-UI.md` 第 3.1 節。(2) 標籤列下緣硬切有重現，但設計沒有規定樣式，已交 designer-492 在第 236 列的示意稿處理。(3)「節目」沒有重現，是截圖範圍造成的 | — | — |
| 238 | TD-OVERLAY-MENU-CLOSE | design | `src/ui.rs`、`docs/design/Y-OVERLAY-PLAY.md`（「／」的寫法） | Done（PR #1017，8b7baeb8，0.25.0；qa `docs/qa/TD-OVERLAY-MENU-CLOSE.md`：決定 222 與第 1、2 項通過） | #1015 | — |
| 239 | TD-MENU-OUTSIDE-CLICK | design | `src/context_menu.rs` | Done（PR #1020，ed0ba06d，0.25.0；qa `docs/qa/TD-MENU-OUTSIDE-CLICK.md`：決定 222 與選單外按下通過） | #1018 | — |
| 240 | DEF-YT-CHANNEL-TABS | swe | `src/browse_youtube.rs` | Done（PR #1025，79f130ef，qa 通過 `docs/qa/DEF-YT-CHANNEL-TABS.md`；swe-498，基底 origin/Y-CHANNEL，PR 加 `merge:hold` 到 #1019 合併，swe，cargo，中優先，lead `lead-1019-obs.md`）：PR #1019 審查的 2 項建議。(1) 切分頁時給 `s.rev` 新的值，舊回應丟掉，同 1 批只出現 1 次。(2) 1 頁全被濾掉但有下一頁時自動載入，最多連續 3 頁，log `youtube channel tab=<videos 或 playlists> autoload page=<n>`。2026-12-27 #1019 合併（57e1a5ca），PR 的 `merge:hold` 可以拿掉。REQ-YT-172 改成第 1 頁之後最多再載入 3 頁，共 4 個請求（lead `lead-1025-req.md`） 。sa 補 REQ-YT-172。基底：#1019 合併後的 origin/main，或從 `origin/Y-CHANNEL` 開工（#1019 已 PASS，決定 186，`merge:hold`） | — | 第 234 列 #1019 PASS（已達成） |
| 241 | Y-HOME-AVATAR-OBS | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/Y-HOME-AVATAR-OBS.md`）：路徑和 lead 推測的相同（`metadata.lockupMetadataViewModel.image.decoratedAvatarViewModel.avatar.avatarViewModel.image.sources[].url`）。影片卡片 36/36 有頭像（68x68，1 筆 source），播放清單與廣告的卡片沒有。已轉 sa 寫 REQ | — | — |
| 242 | Y-HOME-STYLE | design | `src/youtube_catalog.rs`（頭像）、`src/browse_youtube.rs`（版面、標籤、捲動對齊）、`docs/design/Y-HOME-STYLE.md` | Done（PR #1033，4fb81f0c，qa PASS `docs/qa/Y-HOME-STYLE.md`；design-503，#1021 已合併，design，cargo，lead `lead-home-style-v3.md`）：YouTube 首頁改成示意稿第 3 版「左圖右文」，回應有頭像欄位時畫頭像（只用回應裡的欄位，不另外送請求，REQ-YT-105）。需求 REQ-YT-180～183（第 12.17 節），lead 確認 181 (e)、182 (a)（150 ms 後對齊，200 ms 內，有新輸入時停下）與 183 (e)。`youtube_catalog.rs` 與 `browse_youtube.rs` 和第 240 列同檔時照決定 192 排 | #1023 | 第 240 列 #1021（PR #1025）合併（同檔，決定 192，lead 不給例外）（已達成，79f130ef） |
| 243 | APPLETV-OBS3 | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/APPLETV-OBS3.md`，決定 254 補充 4）：`/tw` 的網址能拿到 license。OBS2 被拒的原因是區域（US 網址對 TW 帳號） | — | — |
| 244 | TD-WATCHDOG-TIMEOUT | swe | `tools/systemd/omniplay-watchdog.service` | Done（PR #1028，4af03c3b，只有工具，不用 qa；swe-499，基底 origin/main，py，本機，lead 決定 255 第 3 節、決定 241 補充第 2 點）：home 恢復，`TimeoutStartSec` 120 改成 240，只改這 1 行，PR 內文寫理由 | #1026 | — |
| 245 | TD-MENU-CLOSE-ON-RESIZE | design | `src/context_menu.rs` | Done（PR #1029，bb178868，qa 通過 `docs/qa/TD-MENU-CLOSE-ON-RESIZE.md`；design-500，基底 origin/main（含 #1018 ed0ba06d），design，cargo，低優先，lead `lead-1020-obs.md`）：右鍵選單開著時視窗大小改變就關閉選單（`reason=resize`）。`Host` 記下開選單時的大小，每個畫格比較，不改 `ui.rs`、`browse.rs` 與 `edge_resize` 的順序。sa 已補 REQ-UX-073（`reason=resize`，驗收 (5c)）。和第 239 列同檔，排在它合併後 | #1027 | — |
| 246 | TD-CDM-MULTISESSION | swe | `src/cdm.rs` | Done（PR #1032，2ff33772，regress pass=16 diff=0，qa PASS `docs/qa/TD-CDM-MULTISESSION.md`：Netflix、Disney+ 各 2 次 license released，沒有 E123；多 session 同時開的情況沒有出現，留給 Apple TV 驗收；swe-502，lead 的技術段落與審查重點已在 issue，swe，cargo，高風險，lead `r1024.md` 第 3 節第 1 點）：`Cdm` 支援多個 session（各自 id、各自更新與關閉，結束時全部關閉），Netflix 與 Disney+ 的行為不變。用公開測試內容做回歸，合併前本機跑 regress。不連 Apple TV，可以在 U1 回答前做。 | #1031 | — |
| 247 | APPLETV-OBS4 | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/APPLETV-OBS4.md`）：cert 是原始 SignedDrmCertificate，`data:` 是完整 PSSH，影片 key 依 HDCP 分 6 個、音訊 1 個，停止時有 `lease-action=stop`。5 項未確認（第 5 節），交 lead 與 sa。原內容：qa，決定 256 第 3 節第 1 點）：R-APPLETV 第 11 節的 T1～T4，1 次做完。lead 開 9339，租約 `--service appletv`，只播 1 部正片 30 s，用帳號的商店區域，測試不登出。只記欄位名稱、型別、長度與是否相同，不記值，不截圖。T1 帳號區域與登入 cookie 名稱、token 來源、主清單網址來源；T2 `widevineCert` 格式、PSSH、key 對應、`HDCP-LEVEL`／`ALLOWED-CPC`、license 回應欄位；T3 `lease-action` 開始與停止的動作、`x-apple-renewal`、停止後的 `fpsRequest` 是不是釋放、`renew-after` 單位；T4 搜尋、電影、繼續觀看的 API、字幕格式、設定檔切換 | — | — |
| 248 | REQ-ATV | sa | `docs/requirements/`（sa 定檔名） | Done（sa `docs/requirements/appletv.md`，REQ-ATV-001～050；pm 確認 043 第 1 版只在 Apple TV 頁）。原內容：sa，文件，決定 256 第 3 節第 2 點）：依 R-APPLETV 與 APPLETV-OBS4 寫 REQ-ATV-*，涵蓋登入、播放（選軌上限 864×486 `avc1`，L4）、釋放（L2）、目錄、詳細頁、搜尋、繼續觀看 | — | 第 247 列 OBS4 完成（已達成）；第 227 列 #1024 合併（已達成，edb1ae98） |
| 249 | APPLETV-LOGIN | swe | `src/appletv_login.rs`（新，lead 已建空檔）、`src/appletv_auth.rs`（新，lead 已建空檔）、`src/login_browser.rs`（只在共用部分一定要改時） | Done（PR #1042，d7ce2714，qa PASS `docs/qa/APPLETV-LOGIN.md`；swe-506，基底 4fd7a638，lead 的技術段落已在 issue，空檔已建 4fd7a638，審查重點 `r1035.md`，swe，cargo，決定 256 第 3 節第 3 點）：照決定 208 的做法（專用瀏覽器設定檔，CDP 讀 cookie），只讀 cookie 名稱允許清單內的項目，位置照 `handoff/CREDENTIALS.md`。lead 寫技術段落。需求 REQ-ATV-001～003、004 (a)～(c)、010、011 (a)（lead `lead-atv-003-030.md`）。PR #1042：合併前要 (1) 作者確認網頁 token 找得到（不帶 cookie，只印 `ok=0` 或 `ok=1`）；(2) 第 261 列 APPLETV-OBS6 完成後作者照結果調整 `me/account` 的 header 與 `meta`（lead `lead-1042-reply.md`）。PR #1042 review 備註（lead `lead-1042-obs-reply.md`）：REQ-ATV-001 (c) 改成 cookie 出現後送 1 次 `me/account`，401 不接受、視窗留著等新的值，驗收 (2) 補「401 時不寫登入資料，繼續等」；Windows UA 另開第 266 列；`accept-language` 維持 `en-US`（pm 決定） | #1035 | 第 248 列 REQ-ATV（已達成） |
| 250 | APPLETV-PLAY | swe | `src/appletv_play.rs`（新，lead 已建空檔）、`tools/hooks/display_guard.py`、`tools/hooks/test_display_guard.py`、`src/hls.rs`、`src/nfsource.rs`、`src/engine.rs`（這 3 個只新增或 20 行以內，期間其他改這 3 個檔的任務排在後面）、`src/cdm.rs`、`src/playguard.rs`、`src/service.rs` | Done（pm 2026-12-27，Apple TV 租約：驗收 7、8 通過，qa `docs/qa/DEF-MP4-MULTI-TRACK.md` 1fc42f7e）。 原紀錄：Redo 2（qa FAIL `docs/qa/APPLETV-PLAY.md`：`page playables=0` 改走 `from=api`；license 只送 1 次，第 1 個 `cbcs` 分段 `key not in the license`；license 已釋放。交 triage 查根因，修正的技術段落由 lead 寫（高風險：license）。下一次 Apple TV 租約前先問 lead。和第 251 列 #1043 同改 `src/appletv_play.rs`，lead：第 1 步是第 290 列 DEF-ATV-KEY-DIAG（只加 log），第 2 步的修正等 #1043 合併後從 origin/main 開工）；原紀錄：Merged（Redo：PR #1088，68adaa19，regress pass=16 diff=0，load_max=6.49；qa 租約下實測 8 項，含 `from=page`、#1062 驗收第 7 點）；原紀錄：Redo，ready（本機 cargo 優先，lead 補充 3 已在 issue：`hlsUrl` 先從電影頁 HTML 取，找不到才送 `uts/v3/movies`（帶 2 個 header，網址有 `ctx_agid` 才帶），log `[appletv] assets from=<page 或 api>`；Scope 只有 `src/appletv_play.rs` 與測試。和第 270 列 #1062 同檔：#1062 已合併（3d731988），從 origin/main 開工（lead 補充 4）。作者 swe-511 用 --resume 接續。qa 第 1 次播放失敗：`uts/v3/movies` 的回應沒有 `hlsUrl`。APPLETV-OBS7（`docs/qa/APPLETV-OBS7.md`）：程式比網頁版少 `authorization`、`media-user-token` 2 個 header 與頻道頁連結帶的 `ctx_agid`。等 lead 的修正段落，交回 #1036 的作者。`src/appletv_play.rs` 和第 270 列 #1062（swe-517 進行中）同檔，依決定 186、192 排；原紀錄：PR #1058，e480e0ba，regress pass=16 diff=0，qa 待測（要租約）；swe-511，基底 origin/main，高風險，lead 技術段落與補充 1 已在 issue，swe，cargo，高風險，決定 256 第 3 節第 4 點）：第 1 個播放任務。未修改的 Widevine CDM，影片只走 `DecryptAndDecodeFrame`，選軌只選 `HDCP-LEVEL=NONE` 的 `avc1`（k3，最大 864×432，不宣稱 HDCP，取代 L4）。停止時照網頁版只對音訊的 key 送 `lease-action=stop`，都是 `status=0` 時 log `[appletv] license released`，失敗或沒送時 `[appletv] sessions closed n=<N>`，之後 `Cdm::close_all()`（取代 L2）。不做字幕、設定檔切換、續約（lead `lead-appletv-obs4.md`）。驗收：PR 內文寫主清單與 `hlsUrl` 是否同 1 個；qa 連播 2 次，第 2 次沒有被拒。技術項目見 lead `appletv-play1-notes.md`。Scope 與驗收都要含 `display_guard.py` 的 `SERVICES`、`SERVICE_DOMAIN`、`LEASE_MSG` 與測試（合併的必要條件）。合併前本機跑 regress。需求 REQ-ATV-010、011 (a)(b)、020～029、050；030 移到第 258 列，`ServiceId` 移到第 251 列，`playguard` 用字串 `appletv`，播放不送 `np/play/json` 與 `player-tabs`，lead 技術段落已在 issue，審查重點 `r1036.md`。補充 1（lead `lead-progress-obs-decision.md`）：第 1 版入口只接受電影的網址，集的播放移到第 252 列；`sf` 與目錄參數從片子頁面 HTML 內嵌的 JSON 取得。PR #1088 備註（lead `lead-1088-followup.md`）：qa 驗收後，`from=page` 且播的是正片時，pm 開低優先測試任務 TD-ATV-ASSETS-TESTS（`src/appletv_play.rs` 的測試，2 項，不需 lead）；播的不是正片，或 `from=api` 且這部片的項目不是 1 個時，是缺陷，交 triage。第 1 步 #1096 Done，log 在 `docs/qa/DEF-ATV-KEY-DIAG.md`；第 2 步等 lead 依 log 寫技術段落與第 251 列合併。lead `lead-atv-obs8.md`：#1096 的 log 排除 H1、H4、H5，影片 `tenc` 的 key 不在任何 Widevine PSSH 裡；先做第 295 列 APPLETV-OBS8，第 2 步的技術段落等 OBS8 之後寫。lead `lead-atv-diag2.md`：triage 讀法成立，`fragment=3` 可能是音訊，候選 H2、H6、H7；加第 296 列 DEF-ATV-KEY-DIAG2（#1106）。第 2 步等 OBS8 與 DIAG2 的 qa 都到了。OBS8 完成（`docs/qa/APPLETV-OBS8.md`），網頁版 init 的 `tenc` 也是 `374708ff` 但照常播放，推論 H6；第 2 步還等 #1106 的 qa。lead `lead-obs8-decision.md`：H2 排除，修正在 `src/mp4.rs` 與 `src/engine.rs`，第 2 步不用等第 251 列 #1043；只等 #1106 合併與 qa。#1043 已合併（`aa6524a4`），第 2 步可以從 main 開工，仍等 #1106（PR #1108）的 qa log 與 lead 的段落。第 2 步合併後，pm 排 PR #1110 備註第 4 點（新入口的 `of_another` 對電影改成和 `page_assets` 一樣嚴）。#1106 Done（`docs/qa/DEF-ATV-KEY-DIAG2.md`）：失敗的是音訊，沒有 `seig`，`stsd` 只有 1 個 entry；第 2 步等 lead 依這份 log 寫段落。lead `lead-1036-step2.md`：第 2 步是第 298 列 DEF-ATV-PLAYLIST-KID（#1114）；合併後 qa 播 60 秒以上，再照 #1036 驗收第 4～8 點。第 298 列 #1114 合併（`9a1b2942`）。qa 在 lead 同意的租約下：#1114 驗收、#1036 驗收 8（連播 2 次）、#1062 驗收 7、#1044 第 6、7 項。2026-12-27 #1128 合併後的租約實測，第 1 步影片 `bad NAL length`，第 2～4 步沒做；等影片修正 | #1036 | 第 298 列 #1114 合併與 qa |
| 251 | APPLETV-CATALOG | swe | `src/service.rs`（`ServiceId`）、選片畫面有 `ServiceId` `match` 的檔（`src/browse.rs` 等）、新的 Apple TV 目錄模組（swe 自己新增）、`src/lib.rs`、`src/appletv_play.rs`（共用請求程式移出） | Done（Redo 的 qa `docs/qa/APPLETV-CATALOG.md` 第 6 節通過：10 排，每排至少 3 張，排名稱讀 `header.title`，`contentLogo` 0 張；合併模式的「繼續觀看」沒有 Apple TV，照 REQ-ATV-043 第 1 版的規則，不是缺陷）。Redo 已合併（PR #1112，`0203fc00`），等 qa（已登入，不播放：排名稱、卡片圖、合併模式的「繼續觀看」）。原紀錄：（swe-540，基底 origin/APPLETV-DETAIL，從 PR #1110 的分支 `APPLETV-DETAIL`（PASS，head `20a560d9`）開工，分支 `APPLETV-CATALOG-redo`，`merge:hold`，決定 186。qa `docs/qa/APPLETV-CATALOG.md`：驗收 4 通過（10 排，每排至少 3 張），但真實回應的排名稱在 `header.title`，實作讀最上層的 `title`，10 排名稱都是空的）。Redo 範圍：(1) 排名稱讀 `header.title`；(2) 卡片圖不選 `contentLogo`（片名標誌圖），其他照最接近 16:9 的規則，4:3 的 `transitionImage` 可以用（pm 決定）；(3) 假回應改成真實回應的結構，測試排名稱與 7 張只有標誌圖的情況。cargo，一般，和第 252 列 #1044 同改 Apple TV 目錄模組，等第 252 列合併後從 origin/main 開工（決定 192）。合併後 qa 看排名稱，並看合併模式的「繼續觀看」有沒有 Apple TV 的接續觀看排。原紀錄：已合併（PR #1099，`aa6524a4`，不跑 regress，lead 判定），等 qa 驗收 4（已登入、不播放，首頁至少 3 排）。原紀錄：swe-529，基底 origin/main（含 #1036 Redo），#1062、#1036 Redo 都已合併（3d731988、68adaa19），從 origin/main 開工）。原紀錄：一般，決定 259，swe，cargo）：Apple TV 目錄（首頁各排）。需求 REQ-ATV-040、004 (b) 的登入失效畫面、011 (c)(d)，`ServiceId` 加 Apple TV。issue 內文含決定 259 第 4 節的注意事項。前提項（lead `r1036.md` 第 12 節）：`TrackedLicense` 轉送 `release_with`（否則停止時不送 stop），`page_params` 等共用請求程式移到 Apple TV 模組。PR #1099 review FAIL（head `bb2c386c`），只缺登出 Apple TV 的測試，退回 swe-529；驗收 0a 的實測帶到第 252 列。PR #1099 更新 head `dcf5905b`（合併 origin/main，補登出的測試），MERGEABLE，等重審。PR #1099 重審 PASS（head `dcf5905b`），交 platform-merge。PR #1110 已合併（`fad28d76`），`merge:hold` 可以拿掉。PR #1112 開了（`src/appletv_catalog.rs` +5 −5、測試 +41 −8，在範圍內）。PR 有 `merge:hold`，PR #1110 已合併，請 platform-merge 拿掉。PR #1112 review PASS（head `437b4ae6`），交 platform-merge | #1043 | 第 252 列合併（已達成，fad28d76）；sa 補 REQ-ATV-040（已達成） |
| 252 | APPLETV-DETAIL | swe | Apple TV 目錄模組、詳細頁的 Apple TV 分支 | Done（pm 2026-12-27，第 3 項：8 部劇都沒有第 0 季，和網頁版一致；第 0 季的單元測試併進第 323 列 #1154）。原紀錄：已合併（PR #1110，`fad28d76`，不跑 regress，platform 判定），等 qa（已登入，詳細頁不播加密分段；0a 的播放實測等第 250 列第 2 步）。原紀錄：swe-538，基底 origin/APPLETV-CATALOG，從 PR #1099 的分支 `APPLETV-CATALOG`（PASS，head `dcf5905b`）開工，`merge:hold`，決定 186；PR #1099 合併後拿掉 hold。一般，決定 259，swe，cargo）：Apple TV 詳細頁與集的播放（REQ-ATV-041）。集的播放只呼叫 `appletv_play` 的入口，要改 license 的程式時算高風險，停下問 lead。驗收加：從詳細頁播放停止時 log 是 `license released`（`TrackedLicense` 轉送 `release_with`）。驗收再加 3 項（lead `lead-1099-followup.md` 第 2、4 節）：(1) 背景更新以後，首頁只載入 1 次；(2) 重新登入後再開選的片子，詳細頁會載入完成，不停在載入中，要有測試；(3) #1043 驗收 0a 的實測：從選片畫面播 Apple TV 後停止，log 有 `[appletv] license released`。PR #1099 已合併（`aa6524a4`），`merge:hold` 可以拿掉。lead 在 #1044 選 A：這個 PR 把 `appletv_login::save` 改用 `rename_own`（內容、權限不變，測試 2 項），驗收不變；同意範圍外 `src/appletv_play.rs`（分出入口，不改 license 程式）與 `src/bin/omniplay/commands/browse.rs`。高風險（決定 259 第 2、5 項），review tab。0a 的播放實測等第 250 列第 2 步合併。PR #1110 開了（目錄模組、`appletv_login.rs`（`save`）、`appletv_play.rs`（`AppleLicense::new` 改傳值，要 lead 確認沒有改 license 的程式）、`appletv_web.rs` +2、`commands/browse.rs`、`browse.rs`、`usage.md`），review tab。PR #1110 review PASS（head `20a560d9`），交 platform-merge。qa 驗收加 3 項（platform `platform-1110-obs.md` 第 1～3 點）：log `episodes=<列出>/<總數>` 2 數相同；有特別篇（第 0 季）的劇看 1 次；播的是按下的那 1 集。有問題交 triage，播哪 1 集的規則由 lead 寫技術段落。第 4 點（電影的 id 比對改嚴）等第 250 列第 2 步後再排。qa 第 1～5 項（`docs/qa/APPLETV-DETAIL.md`，`e93aafb4`）：第 2 項不通過（6 部劇有 5 部 `episodes=` 少於總數，例如 6/10、6/50），qa 已交 triage；第 3 項找不到有特別篇的劇，沒有做；第 1、4、5 項通過（集數少的原因同第 2 項）。等 triage 的修正交接單與第 6、7 項。第 2 項由第 302 列 DEF-ATV-EPISODES-PAGE 修正，合併後 qa 再看 `episodes=`。2026-12-27 第 2 項 qa 重看通過（#1120 合併後，`8e022aa1`）；剩第 3 項與第 6、7 項 2026-12-27 第 6、7 項通過；剩第 3 項（特別篇），交 qa（`pm-1044-item3.md`），找不到時用 cargo test 判定。 | #1044 | 第 251 列合併（已達成，aa6524a4） |
| 253 | APPLETV-SEARCH | swe | Apple TV 目錄模組、搜尋畫面的 Apple TV 分支 | Done（qa `docs/qa/APPLETV-SEARCH.md`，`c0c202df` 通過：有結果、沒有 `search/hints`、前 5 個的 id 與順序和網頁版相同、合併模式沒有失敗的組）。已合併（PR #1116，`48d391c4`，不跑 regress），等 qa（已登入，不播放）。原紀錄：swe-543，基底 origin/APPLETV-CATALOG-redo，從 PR #1112 的分支 `APPLETV-CATALOG-redo`（PASS，head `437b4ae6`）開工，`merge:hold`，決定 186；PR #1112 合併後拿掉 hold。一般，決定 259，swe，cargo）：Apple TV 搜尋（REQ-ATV-042）。#1043 已知限制第 4 點（搜尋多 1 組「Apple TV 搜尋失敗」）由這列處理：排在接下來 2 個 Apple TV 任務內，照 lead `lead-1099-followup.md` 第 3 節不另開任務；這列排到更後面時，pm 開小任務（搜尋不送 Apple TV、不顯示這一組）。PR #1112 nit（下一個改 `src/appletv_catalog.rs` 的任務，就是這列）：驗收加 3 項：(1) 詳細頁只有 `contentLogo` 時背景的測試；(2) `coverArt` 優先的規則補測試，真實回應沒有 `coverArt` 時拿掉這條規則；(3) 修 `tests.rs` 第 40 行與 `rows` 的 doc 註解。PR #1112 已合併（`0203fc00`），`merge:hold` 可以拿掉。lead 在 #1045 回覆 2 點：(1) `search/hints` 第 1 版不送，驗收第 1 點只驗 `search`，sa 改 REQ-ATV-042；(2) `topResultsOnly` 的值不猜，等第 300 列 APPLETV-OBS9；swe 先寫成常數，OBS9 出來後改成觀察到的值再開 PR。OBS9 完成：`topResultsOnly` 改成 `true`，之後開 PR。PR #1116 開了（`appletv_catalog.rs` 與測試、`browse.rs` 的搜尋畫面 Apple TV 分支、`usage.md`，在範圍內，沒有 `merge:hold`）。PR #1116 review PASS（head `f176715a`），交 platform-merge。備註 4 項（platform `platform-1116-note.md`）：第 1、2 點交 sa 補 REQ-MSV-074，再由第 303 列做；第 3 點併進第 303 列；第 4 點併進第 302 列 #1120 | #1045 | 第 251 列 Redo 合併（已達成，0203fc00）；第 300 列 OBS9（已達成） |
| 254 | APPLETV-CONTINUE | swe | Apple TV 目錄模組、Apple TV 頁的繼續觀看排 | Done（pm 2026-12-27，「繼續觀看」實播從游標 326 開始，差 0.034 s；REQ-ATV-043 的寫法交 sa 照真實回應改）。 原紀錄：Merged（fdb10d02，PR #1133）。等 qa：真實回應的「繼續觀看」列與從游標播放；併進 #1136 那次的 Apple TV 租約第 5 步（lead 補充 1，第 1～4 步通過才做）。 2026-12-27 第 5 步沒有播：Apple TV 第 1 版不回報進度，列裡沒有禁谷。lead 同意再領 1 次租約，用列裡現有的片（`isDone` 不是 true、游標大於 0）；沒有這種卡片時，pm 改成只用 CI 的假回應驗收。 原紀錄：進行中（swe-552，基底 origin/DEF-ATV-EPISODES-PAGE（`323be802`），PR 加 `merge:hold`，PR #1123 合併後拿掉。PR #1123 重審 PASS（head `323be802`），照決定 186 從 origin/DEF-ATV-EPISODES-PAGE 開工，PR 加 `merge:hold`；PR #1123 已合併時從 origin/main 開工，不用 `merge:hold`。一般，決定 259，swe，cargo）：Apple TV 繼續觀看（REQ-ATV-043），第 1 版只在 Apple TV 自己的頁面。PR #1133 開了（`appletv_catalog.rs` +98 −12、`tests.rs` +124、`browse.rs` +5 −1（Apple TV 頁接上繼續觀看排，在 Scope 內）、`usage.md` +3）；PR #1123 已合併，不用 `merge:hold`。PR #1133 修 review 後更新（head `eb55177f`，同 4 個檔，`tests.rs` +200），等重審 | #1046 | 第 302 列 PR #1123 PASS（已達成） |
| 255 | TD-REVIEW-CLAUDE-P | swe | `tools/review_run.py`（新檔）、`tools/test_review_run.py`（新檔）、`tools/patrol.py`、`tools/test_patrol.py`、`AGENTS.md`、`docs/process/autoflow.md`、`docs/workflow/hooks.md` | Done（驗收第 7 點通過：`review_run.py` 審 #1055 PASS、#1059 FAIL、#1064 PASS，判定都送到正確的 PR 與 head，沒有 NO_VERDICT、ERROR，合計 $0.13，platform `platform-review-run-3pr.md`）；原紀錄：PR #1037，e9814c1d，不用 qa；驗收第 7 點等 #1050 合併後由 platform 用 `review_run.py` 審 3 個 PR；swe-504，基底 origin/main，swe，py，本機，高優先，決定 257，lead `claude-p-review.md`，技術段落已在 issue）：review-1～4 改用 `claude -p`，platform 用 `review_run.py start <PR>` 在背景起程序（名額 4 個，`dontAsk`，允許清單，45 分鐘上限，4 種結果通知 platform，`--resume`）。watchdog 改看鎖檔與程序。順手改 `patrol.py` 第 192 行註解 120→240。高風險，lead 寫審查重點。合併後 platform 用它審 3 個 PR 驗收。決定 257 補充 1：子程序用 API key（`ANTHROPIC_API_KEY`，拿掉 `CLAUDE_CODE_OAUTH_TOKEN`，沒有 key 時結束碼 4），每次 `--max-budget-usd 3`，每日合計 30 美元（可改的設定，上限等使用者決定）。PR #1037 PASS（lead `lead-1037-guard-followup.md`）：照 PASS 合併；review 的 2 點建議另開第 265 列 #1050，補好之前 platform 照舊開 review tab。驗收第 7 點 1/3：PR #1055 PASS（#1059、#1061 等 CI） | #1034 | — |
| 256 | TD-FLAKY-EVENTS-PARAMS | swe | `src/events.rs`（測試） | Done（PR #1040，db1bf8d7，只改測試，不用 qa；swe-505，基底 origin/main，lead `lead-flaky-events.md`，swe，cargo，低優先，量很小）：根因是 sessionId 的亂數 10000～10001 進位到下一秒（約 2/10001）。產品公式不改，只改測試：`params_full` 用 before／after 的範圍檢查，公式抽成 `session_id(secs, r)` 加單元測試。驗收連跑 200 次通過。決定 259：一般任務 | #1038 | — |
| 257 | APPLETV-PROGRESS-OBS | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/APPLETV-PROGRESS-OBS.md`，含 APPLETV-OBS5）：`np/play/json` 只在停止時送 1 次（204）；繼續觀看是 `mainContentInfo` 的正片位置，和播放器位置差 7.9～42.8 s；集的 `hlsUrl` 來自 `shows/<id>(/episodes)` 的 `data.playables`；`sf` 等目錄參數在首頁 HTML。4 項未確認（第 3 節）。原內容：qa，lead `lead-atv-003-030.md`）：用 9339 觀察網頁版播放時送的觀看狀態請求（`np/play/json`、`play-metadata/vod`、`player-tabs`）的欄位名稱、型別與時機，寫成 OBS，給 sa 補 REQ-ATV-030 的細節。lead 開 9339 與 `--service appletv` 租約。只記名稱、型別、長度與時機，不記值。先記下帳號的繼續觀看。同 1 次也做 APPLETV-OBS5（lead `lead-atv-ready.md`）：集的主清單來源、`sf` 與目錄參數的來源，給 #1036 用 | — | — |
| 258 | APPLETV-PROGRESS | swe | `src/appletv_progress.rs`（新）與測試、`src/lib.rs` 1 行、`src/appletv_play.rs`（呼叫處）；lead 補充 2 加 `commands/play.rs`、`commands/browse.rs`、`src/appletv_catalog.rs`（只傳 observer 與 params） | Merged（606e27e5，PR #1180，release regress pass=16 diff=0）。等 qa（不佔名額）：Apple TV 1 次租約（lead 預先同意，條件含 release regress 和 main 相同），交接 `pm-1179-qa.md`；結果交 sa 更新 REQ-ATV-030 的已知差異；qa 實測不通過（`docs/qa/APPLETV-PROGRESS.md` 9e2ae9ee）：停止後 `progress failed status=nouser`，登入資料沒有 `pldfltcid`，沒有送出觀看狀態，license 已釋放。lead `lead-atv-nouser.md`：不重存登入資料（會蓋掉產品缺陷），交 triage 查 DEF-ATV-NOUSER；它的修正合併後 qa 重做 (17)，租約到時找 lead；lead `lead-1181-bookmark.md`：#1179 (17) 與 #1181 驗收 2 合併成 2 次 omniplay 播放，相隔 5 分鐘（第 1 次第 4 集約 90 s 做出 bookmark 兼 (17)，第 2 次從繼續觀看開始約 20 s），lead 預先同意這 2 次租約（條件：PR #1185 合併、登入結果 `user=yes`、合併後 main 的 release build 與 regress 和 main 相同；任 1 項不通過就停止並回報 lead） | #1179 | 第 333 列合併且使用者登入結果是 user=yes |
| 259 | TD-THEME-CHIP-CLEANUP | design | `src/theme.rs` | Done（PR #1041，3a098beb，刪 7 個沒有使用的常數，畫面不變，不用 qa；design-507，基底 origin/main，design，cargo，低優先，量很小，lead `lead-atv-ready.md` 第 2 節第 3 點，PR #1033 review 的建議 3）：刪除 9 個沒有使用的舊標籤列常數（`CHIP_*`、`FONT_CHIP`），`cargo check` 與 clippy 沒有警告，畫面不變。不需要 lead | #1039 | 第 242 列 #1023（PR #1033）合併（已達成，4fb81f0c） |
| 260 | APPLETV-PROGRESS-OBS2 | qa | —（網頁版觀察，文件） | Done（pm 2026-12-27，qa `docs/qa/APPLETV-PROGRESS-OBS2.md` f2b750f0，#1176） | #1176 | — |
| 261 | APPLETV-OBS6 | qa | —（網頁版觀察，文件，`docs/qa/APPLETV-OBS6.md`） | Done（qa `docs/qa/APPLETV-OBS6.md`）：`me/account` 是 `GET amp-api.music.apple.com/v1/me/account?meta=subscription`，200；header 有 `Origin`、`referer`、`sec-ch-ua` 3 個，沒有 cookie。PR #1042 的作者照結果調整。原內容：qa，高優先，PR #1042 合併前的前提，lead `lead-1042-reply.md`）：用 9339（已登入，無頭），不播放，不需要租約。在首頁重新整理，讓網頁版送 1 次 `me/account`，記：請求的 header 名稱（含有沒有 `Origin`、`sec-ch-ua*`、`referer`）、查詢參數的名稱、`meta` 的值（欄位選擇，這次例外可以記值）、HTTP 狀態碼。其他查詢參數與 header 只記名稱。完成後通知 platform 與 lead | — | — |
| 262 | DOC-NEED-LEAD-SCOPE | swe | `docs/process/autoflow.md`、`AGENTS.md`、`tools/pr_queue.py` | Done（PR #1053，e1e7de4e，只有文件與工具，不用 qa；swe-509，基底 origin/main，py，一般，決定 259、261、262）：「需 lead」限縮到高風險 8 項（autoflow 第 2 節第 3 點、第 4 節第 4 點的高風險 PR 表加新增相依套件與流程工具）、`pr_queue.py` 的高風險判斷；決定 261 的分工（功能需求與改版意見由 pm 接、缺陷由 triage 接、進度問題由 pm 答、唯讀分頁的轉交）；決定 262 的 architect 角色列與「結構」「硬界線」2 節的規則。3 個決定併 1 個 PR | #1047 | 第 255 列 #1034 合併（已達成，e9814c1d） |
| 263 | TD-QA-CLAUDE-P | swe | `tools/qa_run.py`（新）與測試、qa-p 專用的 hook（`tools/hooks/` 新檔）與測試、`AGENTS.md`、`docs/process/autoflow.md`、`docs/workflow/hooks.md`、`docs/workflow/release.md`（只改「角色」與「出版驗收」2 處，architect `r1090.md` 第 5.1 節第 2 點） | Merged（PR #1090，1b3ba7c4，不跑 regress；驗收第 7 項是合併後的工作：等第 292 列 #1103 合併後，第 1 次由互動的 qa 起動（不算驗收），之後前 5 次互動的 qa 同做 1 次比對）；原紀錄：swe-527，基底 origin/main；review_run 觀察期滿：5 個 PR（#1055、#1059、#1064、#1061、#1072）判定都送到正確的 PR 與 head，沒有 NO_VERDICT、ERROR，合計 $0.17，platform `platform-review-run-obs.md`；從 origin/main 開工（含 #1063、#1071 的預算下限），py，高風險：流程工具，決定 260，lead `lead-qa-p.md` 技術段落已在 issue；決定 262 後技術問題與審查重點由 architect）：qa 的合併後實測（`browse --fake`、`test-play`）與出版前的機械檢查改用 `claude -p`，名額 1 個，`--model sonnet`。決定 263：`qa_run.py` 也加預算下限（剩餘低於 $2 不起）。#1103 已合併（`1ce8d80c`），驗收 7 可以開始：下一個不用帳號的 qa 由互動的 qa 起第 1 次 qa-p（不算），之後比較前 5 次 | #1048 | review_run 觀察期（5 個 PR，已達成）；第 262 列 #1047 合併（已達成，e1e7de4e） |
| 264 | TD-CRED-BROWSER | swe | `tools/cred_browser.py`（新）與測試、`tools/patrol.py`、`tools/test_patrol.py`、`tools/hooks/display_guard.py`、`tools/hooks/test_display_guard.py`、`handoff/CREDENTIALS.md`（只改「目前交接」）、`docs/workflow/hooks.md` | Done（qa PASS `docs/qa/TD-CRED-BROWSER.md`：`open youtube` 後 9337 有回應、`close 9337` 後埠關閉、沒有租約時 `--play` 被拒絕）；Merged（PR #1065，45f6c069，qa 驗收照 issue 第 2.7 節：`open youtube` 後 9337 有回應、`status` 列出；`close 9337` 後埠關閉、沒有殘留程序；沒有租約時 `open appletv --play` 被拒絕）；原紀錄：swe-514，基底 origin/APPLETV-PLAY，#1058 已合併（e480e0ba），`merge:hold` 可以拿掉，py，高風險：登入狀態、租約守門，決定 261，lead `lead-cred-browser.md` 技術段落已在 issue，lead 保留）：登入的測試瀏覽器（9336～9339）由 qa 用工具自己開關，只開無頭，`--play` 要是租約持有者，到期由 patrol 通知、過期 30 分鐘才關，hook 擋下直接啟動 | #1049 | 第 255 列 #1034 合併（已達成，e9814c1d）；`display_guard.py` 和第 250 列 #1036 同檔：PR #1058 已 PASS（已達成），從 `origin/APPLETV-PLAY` 開工並加 `merge:hold`，或 #1058 合併後從 origin/main（決定 186、192） |
| 265 | TD-REVIEW-GUARD-PR | swe | `tools/hooks/review_guard.py` 與測試、`tools/review_run.py`、`tools/test_review_run.py` | Done（PR #1051，e3715df2；驗收第 5 點通過：`review_run.py` 審 PR #1055，判定送到正確的 PR 與 head；swe-508，基底 origin/TD-REVIEW-CLAUDE-P，#1037 已合併（e9814c1d），`merge:hold` 不用加，py，本機 py 最優先，高風險：流程工具，lead `lead-1037-guard-followup.md`，技術段落與審查重點已在 issue）：hook 只放行這次 PR 的 `issue.py review`（`REVIEW_GUARD_PR`），拒絕沒有引號的展開字元，拒絕原因只寫規則名稱。基底：#1037 合併前從 `origin/TD-REVIEW-CLAUDE-P` 開工，PR 加 `merge:hold`（決定 186）；已合併時從 `origin/main`。合併後 platform 用 `review_run.py` 審 1 個 PR 驗收 | #1050 | 第 255 列 PR #1037 PASS（已達成） |
| 266 | DEF-UA-PER-OS | swe | `src/web_ua.rs`（新）、`src/lib.rs`、`src/disney_auth.rs`、`src/appletv_auth.rs` | Done（PR #1061，75a7d872，Linux 的 UA 與 sec-ch-ua 值不變（測試鎖住），驗收用 `cargo test` 與 CI，不用 qa）；原紀錄：swe-512，基底 origin/main，cargo，高風險：身分，lead `lead-1042-obs-reply.md` 技術段落已在 issue）：Windows 版送 Linux 的 User-Agent 違反 REQ-XPL-025（Disney+ 與 Apple TV）。新增 `web_ua` 依 `cfg(target_os)` 選 Chrome／Linux 或 Edge／Windows；Windows 上的 Disney+ 沒有觀察過的值時回傳不支援，不猜值；`msl.rs` 不改；Linux 的身分值不變 | #1052 | 第 249 列 #1035 合併（已達成，d7ce2714） |
| 267 | DEF-NF-205000 | swe | `src/msl.rs`、`src/netflix.rs`、`src/bin/omniplay/commands/browse.rs`、`src/browse.rs` | Done（PR #1055，bd04747b，regress pass=16 diff=0，qa PASS `docs/qa/DEF-NF-205000.md`；2 項交 lead：MSL 回應的 `Set-Cookie` 有 `NetflixId`、`SecureNetflixId`（候選 B），Disney+ 失效列在合併首頁最下面；swe-510，基底 origin/main，本機 cargo 最優先，使用者遇到的缺陷，高風險：登入狀態，lead `lead-nf-205000.md` 的決定加 triage 第 5 節是技術段落，已在 issue）：MSL 回 205000（`errorcode` 7）時分類成要重新登入，訊息改成登入失效，背景更新 1 次再試 1 次，失敗時馬上開重新登入畫面並帶這部片，失效列照樣標上。Disney+ 一起做（另 1 個 commit）。Set-Cookie 只記名稱的 log，不寫回。合併前本機跑 regress | #1054 | `src/browse.rs` 和第 251 列 #1043 同檔時照決定 192 排（#1043 還沒開工，本任務先做） |
| 268 | DEF-NF-MIDPLAY-RELOGIN | swe | `src/netflix.rs`、`src/browse.rs`、`src/bin/omniplay/commands/browse.rs`、`docs/usage.md`（1 列） | Done（qa PASS `docs/qa/DEF-NF-MIDPLAY-RELOGIN.md`：停止時 `license released`、背景更新 1 次、重新登入畫面帶片子）；Merged（PR #1068，2daf6734，regress pass=16 diff=0，load_max=4.61；qa 照驗收第 5 點用 `browse --fake --fake-fail license:20:60` 看重新登入畫面與停止時的 `license released`）；原紀錄：swe-515，基底 origin/main，高風險，lead 技術段落與審查重點已在 issue（`lead-midplay-relogin.md`），高風險：license 與登入狀態，cargo，低優先，lead `r1054.md` 第 0 節）：DEF-NF-205000（PR #1055）的已知限制。播放中途 license 請求收到要重新登入（`MslError::Reauth`）時，現在只改訊息；改成和開始播放時相同：背景更新 1 次，失敗時開重新登入畫面並帶這部片，失效列照樣標上（REQ-MSV-084、085、043）。併進 PR #1055 review 的 2 點：`live_msl` 失敗也回 `NotLoggedIn`（共用 `REFRESH_TRIED`），`netflix_opener` 接線加測試 | #1056 | 第 267 列 #1054 合併（已達成，bd04747b） |
| 269 | TD-PRQUEUE-DEP-SOURCE | swe | `tools/pr_queue.py`、`tools/test_pr_queue.py`、`docs/process/autoflow.md` | Done（PR #1059，52005662，只有工具與文件，合併即 Done）；原紀錄：swe-513，py，基底 `origin/DOC-NEED-LEAD-SCOPE` 加 `merge:hold`（PR #1053 已 PASS，決定 186），高風險：流程工具，lead `lead-1053-followup.md` 技術段落與審查重點已在 issue）：PR #1053 review 的 2 點備註。`adds_dependency()` 加套件換來源、`Cargo.lock` 非 crates.io 的新套件、`.cargo/config.toml` 的 patch／source／registries 變更，版本升級不算；autoflow 第 2 節第 3 點加「不是高風險」5 項。PR #1053 已合併（e1e7de4e），`merge:hold` 可以拿掉 | #1057 | 第 262 列 PR #1053 PASS（已達成） |
| 270 | DEF-ATV-START-RELEASE | swe | `src/appletv_play.rs`、`tools/nflease.py`、`tools/test_nflease.py`、`docs/usage.md` | Done（pm 2026-12-27，驗收 7：license requested 與 released 都有，沒有 unreleased）。 原紀錄：Merged（PR #1069，3d731988，regress pass=16 diff=0，load_max=24.08；`nflease.py` 對 Apple TV 多 1 條 unreleased 規則。qa（租約 `--service appletv` 播 1 部電影，停止後有 `license requested` 與 `license released`，沒有記 `unreleased`，再播 1 次沒有被拒）要等第 250 列 #1036 Redo 合併後一起驗：現在 Apple TV 播不起來）；原紀錄：swe-517，基底 origin/main，cargo，本機 cargo 優先，高風險：license 與租約守門，lead `lead-atv-start-release.md` 技術段落與審查重點已在 issue）：PR #1058 review 的備註第 1～3 點。送出任何 `start` 後結束時一定送音訊的 `stop`，先印 `license requested`；`nflease.py` 把 requested 沒有 released 記成 `unreleased`；2 把 key 都要 usable；`stop` 被拒的訊息。合併前本機跑 regress | #1062 | 第 250 列 #1036 合併（已達成，e480e0ba） |
| 271 | TD-REVIEW-RUN-BUDGET-FLOOR | swe | `tools/review_run.py`、`tools/test_review_run.py` | Done（PR #1064，cf65c1a1，只有工具與文件，合併即 Done）；原紀錄：swe-516，基底 origin/main，py，高風險：流程工具，決定 263）：起程序前看 `claude-api status`，剩餘金額低於 $2 或讀不到時不起程序，結果 `ERROR`，platform 改開 review tab。測試用假的 status。審查重點就是這 1 點 | #1063 | — |
| 272 | DEF-NF-COOKIE-ROTATE | swe | `src/msl.rs`、`src/catalog.rs`、`src/netflix.rs`、寫登入資料檔的模組與測試 | Done（qa PASS `docs/qa/DEF-NF-COOKIE-ROTATE.md`：`cookie rotated ... saved=1`，第 2 次播放沒有 205000，license 已釋放，租約已歸還）；Merged（PR #1079，399e1f3c，regress pass=16 diff=0，load_max=9.83；qa 租約下播 1 次，log 有 `cookie rotated ... saved=1`，再播 1 次沒有 205000）；原紀錄：swe-522，基底 origin/main（含 #1056），cargo，本機 cargo 優先，使用者遇過的缺陷，高風險：登入狀態，lead `lead-nf-cookie-rotate.md` 技術段落與審查重點已在 issue）：MSL、shakti、`/browse` 回應換的 `NetflixId`、`SecureNetflixId` 寫回記憶體與登入資料檔（flock、暫存檔加 rename、600、值相同不寫）。`src/netflix.rs` 和 #1056 同檔（決定 192）：#1056 已合併（2daf6734），從 origin/main 開工 | #1066 | #1056 合併（已達成，2daf6734） |
| 273 | UX-EXPIRED-ROW-TOP | design | `docs/design/UX-EXPIRED-ROW-TOP.md`（新）、`src/browse_home.rs` 與測試（改 `src/browse.rs` 時等 #1056 PASS） | Done（qa PASS `docs/qa/UX-EXPIRED-ROW-TOP.md`，6 項；合併首頁沒有 grid 分區的 `Tabs` 行，PR #1080 備註第 4 點不開缺陷）；Merged（PR #1080，e24b7375，只改版面與焦點，不跑 regress；qa 驗 REQ-MSV-040 (k)～(n)、焦點與 grid 分區的確認）；原紀錄：design-518，基底 origin/main；不改 `src/browse.rs` 的部分已做完（`browse_home.rs` 的 `top_bars` 等）。`home_layout` 在 `src/browse.rs`，#1056 已合併（2daf6734）：把 origin/main 合併進本分支後完成 `home_layout`，不用 `merge:hold`，cargo，一般 UX，派 design，sa 7c1b3de8 已補 REQ-MSV-040 位置與驗收 (k)～(n)，pm 確認範圍只有合併模式的首頁）：各服務的「登入已失效」列放在主打區之下、第 1 排之上，照服務順序，不捲動就看得到；拆開模式與合併模式的其他頁照現在。PR #1080 備註第 4 點（platform `platform-1080-obs.md`）：合併後 qa 驗收時加 1 項，確認合併首頁有沒有 grid 分區（`Tabs` 行），有的話看前面有沒有服務標題；有問題時 pm 開低優先 UX 缺陷。第 1～3 點不處理 | #1067 | — |
| 274 | Y-MEMBERS-OBS | qa | —（網頁版觀察，文件，`docs/qa/Y-MEMBERS-OBS.md`） | Done（qa `docs/qa/Y-MEMBERS-OBS.md`）：新格式的卡片是 `badgeViewModel.badgeStyle=BADGE_MEMBERS_ONLY`；觀看頁有 `BADGE_STYLE_TYPE_MEMBERS_ONLY` 與 `UNPLAYABLE`；omniplay 的 `lockupViewModel` 解析不看這個徽章。交 sa 寫 REQ | — | — |
| 275 | Y-MEMBERS-ONLY | swe | `src/youtube_catalog.rs`、`src/settings.rs`、`src/youtube_play.rs`、`src/bin/omniplay/commands/yt_play.rs`、`docs/usage.md`（1 段）與測試 | Done（qa PASS `docs/qa/Y-MEMBERS-ONLY.md`：`yt-play` 印會員專屬的訊息、結束碼 1；已登入首頁 `members=12` 並隱藏；決定 222 的檢查通過。已登入頻道「首頁」分頁的會員區塊沒有徽章，交第 282 列）；Merged（PR #1074，7fede2ec；qa：已登入、不是會員，用觀察紀錄的片跑 1 次 `yt-play`，印會員專屬的訊息、結束碼不是 0；REQ-YT-190 的 [推論]（WEB 用戶端的回應有同樣欄位）在驗收時確認；194 (a) 在第 277 列）；原紀錄：swe-519，基底 origin/main，cargo，一般，REQ-YT-190、191 (1)(2)、192、194，預設隱藏；pm 確認 192 播放清單全隱藏的文字照 sa 預設；設定鍵 `yt_members_only`（lead 確認），資料層保留卡片）：新格式 `BADGE_MEMBERS_ONLY` 與舊格式 style 都算會員專屬，卡片加標記、顯示時過濾；`UNPLAYABLE` 加 `sponsors_only_video` 是會員專屬的錯誤，不重試。要改 `src/browse.rs`、`src/browse_home.rs` 時先留言（#1056、#1067 在改） | #1070 | — |
| 276 | APPLETV-OBS7 | qa | —（網頁版觀察，文件，`docs/qa/APPLETV-OBS7.md`） | Done（qa，lead `lead-obs7-ask.md`，9339 已歸還）：網頁版 `uts/v3/movies` 帶 `authorization`、`media-user-token`、cookie 與 `ctx_agid`（頻道頁連結的查詢參數），回應 1 個 playable 有 `hlsUrl`。直接開電影頁時 HTML 已有 `playables` 與 `hlsUrl`，請求只帶 cookie。修正交 lead | #1036 | — |
| 277 | UX-MEMBERS-DIM | design | `docs/design/UX-MEMBERS-DIM.md`（新）、`src/browse_youtube.rs`、`src/browse_youtube_watch.rs`、`src/browse_settings.rs`、`src/browse.rs`、`src/theme.rs`（照需要）與測試 | Done（qa PASS `docs/qa/UX-MEMBERS-DIM.md`：`Shift+N` 跳過會員專屬；推薦影片沒有自動接續（只有播放清單有，#1094）；194 (a) 在選片畫面沒有觸發的方法，以 CI 的單一測試判定；決定 222 PASS）；Merged（PR #1087，0dd00f3c，不跑 regress；qa 驗 REQ-YT-191 (3)、193、194 (a) 與「下一部」跳過，6 項）；原紀錄：design-524，基底 origin/main（含 #1070），cargo，一般 UX）：REQ-YT-193「變暗顯示」（變暗、「會員專屬」標示、點了只顯示提示不開播放）、設定畫面的「會員專屬影片」選項與 REQ-YT-191 (3)、REQ-YT-194 (a) 的選片畫面提示。lead（PR #1074 備註第 1 點）：驗收加 REQ-YT-194 (a)：播放時才知道是會員專屬時，選片畫面顯示 REQ-YT-193 (b) 的提示，不顯示播放面板的錯誤；本任務合併前 194 (a) 算未滿足。sa b526f586：REQ-YT-193 (b) 補「下一部」（`Shift+N`）與自動接續跳過會員專屬影片（PR #1087 的做法，lead 確認，不算需求變更），qa 驗收時一起確認 | #1081 | 第 275 列合併（已達成，7fede2ec） |
| 278 | TD-REVIEW-RUN-BUDGET-NOTES | swe | `tools/review_run.py`、`tools/test_review_run.py` | Done（PR #1072，21c32045，只有工具，合併即 Done）；原紀錄：swe-520，基底 origin/main，py，低優先，一般，lead `lead-1064-followup.md`）：剩餘金額接受整數、小數、千分位；docstring 寫 3 種不起審查的情形；測試加逾時、整數、千分位 3 個案例。第 271 列 #1063 已合併（cf65c1a1），從 origin/main 開工 | #1071 | 第 271 列合併（已達成，cf65c1a1） |
| 279 | TD-HOOKS-DOC-COORD | swe | `docs/workflow/hooks.md` | Done（PR #1075，51261b31，只改文件，合併即 Done）；原紀錄：swe-521，基底 origin/main，py，低優先，只改文件，一般，lead `lead-1065-followup.md`）：「所有 agent 都適用」加上例外：`display_guard.py` 放行 coordinator（`is_coordinator`），照程式寫出理由與範圍，不改程式。第 264 列 #1049 已合併（45f6c069），從 origin/main 開工 | #1073 | 第 264 列合併（已達成，45f6c069） |
| 280 | DEF-NF-STICKY-NETWORK | swe | `src/bin/omniplay/commands/browse.rs`（`NetflixLogin`）與測試 | Done（PR #1082，38bf61e7，不跑 regress（lead 判定），合併即 Done，qa 不用實測）；原紀錄：swe-523，基底 origin/main（含 #1056），cargo，低優先，高風險：登入狀態，lead `lead-1068-followup.md` 技術段落與審查重點已在 issue）：`drop_msl` 與 `reload` 照 `live()` 的規則，`reconnect` 回 `Err(Network)` 時不存，下一次用到時再連 1 次；不重試，不加等待。第 268 列 #1056 已合併（2daf6734），從 origin/main 開工 | #1076 | 第 268 列合併（已達成，2daf6734） |
| 281 | TD-YT-MEMBERS-TESTS | swe | `src/browse_youtube.rs` 與測試、`docs/design/UX-MEMBERS-DIM.md`（第 3 節的已知例外） | Done（PR #1107 合併 `c4ffcea5`，合併即 Done）。原紀錄：swe-536，基底 origin/Y-PLAYLIST-MEMBERS，從 PR #1101 的分支 `Y-PLAYLIST-MEMBERS`（PASS，head `76ffd123`）開工，`merge:hold`，決定 186；PR #1101 合併後拿掉 hold。cargo，低優先，一般，lead `lead-1074-followup.md`）：`FakeYt` 不讀真實設定檔，設定用參數給；測試：使用者設定是 `"dim"` 時 `cargo test` 結果不變、1 排 12 張都是會員專屬時沒有這一排、autoload 連續 3 頁都只有會員專屬時不讀第 4 頁。和第 277 列 #1081 同改 `src/browse_youtube.rs`，排在第 277 列合併之後（決定 192）。加 1 項：#1094 合併後，設計文件第 3 節「播放清單的下一部不擋」的已知例外拿掉（PR #1101 作者的提醒）。PR #1101 已合併（`2544d0ef`），`merge:hold` 可以拿掉。PR #1107 開了（`src/browse_youtube.rs`、設計文件各在範圍內；範圍外 1 行 `src/bin/omniplay/commands/browse.rs` 接上 `with_members_only`，是驗收 1「`browse --fake` 照舊讀設定」需要的接線，pm 同意，審查確認只有這 1 行）。PR #1107 更新 head `69af0380`（`browse_youtube.rs` +104 −7，檔案和上次相同），MERGEABLE，等重審 | #1078 | 第 277 列合併（已達成）；第 288 列合併（已達成，2544d0ef） |
| 282 | Y-MEMBERS-OBS2 | qa | —（網頁版觀察，文件，`docs/qa/Y-MEMBERS-OBS2.md`） | Done（qa `docs/qa/Y-MEMBERS-OBS2.md`）：已登入頻道首頁的會員區塊 `shelfRenderer.endpoint.browseEndpoint.browseId` 以 `VLUUMO` 開頭（會員專屬影片清單），卡片的徽章是 `BADGE_COMMERCE`（`iconName=PRICE_TAG`），「影片」分頁同 1 部片是 `BADGE_MEMBERS_ONLY`。交 sa 補 REQ（第 283 列） | — | — |
| 283 | Y-MEMBERS-SHELF | swe | `src/youtube_catalog.rs` 與測試 | Done（qa `docs/qa/Y-MEMBERS-SHELF.md`：`UUMO` 清單頁沒有入口（頻道的播放清單分頁沒有 `UUMO`），照 pm 定的方式以 CI 的單一測試（REQ-YT-190 (5)～(8)）判定；決定 222 的檢查 PASS）；Merged（PR #1086，b3b48c4b，不跑 regress；qa 驗 `UUMO` 播放清單頁，沒有入口時以 CI 判定）；原紀錄：swe-525，基底 origin/main，cargo，低優先，一般，lead `lead-members-obs2.md`）：區塊 `browseId` 以 `VLUUMO` 開頭時，區塊內的卡片都算會員專屬；播放清單 id 以 `UUMO` 開頭時同樣。不用 `BADGE_COMMERCE`，不比對文字，不另送請求。REQ-YT-190 (c) 與驗收 (5)～(8) 已補（sa 8299a9ab）。qa 驗收（pm，PR #1086 作者的說明）：omniplay 的頻道頁沒有「首頁」分頁，改驗 `UUMO` 播放清單頁（顯示「這個播放清單只有會員專屬影片」）；沒有入口時以 CI 的單一測試判定，合併即 Done。頻道首頁分頁不另開需求 | #1083 | — |
| 284 | DOC-BUILD-OUT-VARTMP | swe | `docs/workflow/issues.md` | Done（PR #1085，b9933553，只改文件，合併即 Done）；原紀錄：swe-526，基底 origin/main，py，只改文件，一般，lead 決定 264）：建置輸出與超過 100 MB 的大檔不放 `/tmp`（含 scratchpad），改放 `/var/tmp/omniplay-build/<角色>/`（權限 700），swe 與 design 照舊用 worktree 的 `target/`，用完就刪自己角色的目錄；舊的「合併後刪 swe 的 scratchpad 建置輸出」照舊。PR #1085 PASS（review_run），review 的 nit（舊段落仍寫 swe 的暫存 build 在 `/tmp` 的 session 目錄，和新規則字面上有張力）：pm 判定不另開任務。決定 264 明文保留舊規則，舊段落的作用是清掉決定 264 之前留下的建置輸出 | #1084 | — |
| 285 | DEF-NF-COOKIE-LOCK-FOLLOWUP | swe | `src/msl.rs`、`src/browse_accounts.rs` 與測試 | Done（PR #1093，9f41e027，不跑 regress，合併即 Done，qa 不用實測）；原紀錄：swe-528，基底 origin/main（含 #1066），cargo，低優先，高風險：登入資料檔的刪除，lead `lead-1079-followup.md` 技術段落與審查重點已在 issue）：登出刪除登入資料檔時在 `cookies.json.lock` 裡刪；換值寫回時在鎖裡讀不到檔就不寫（`saved=0`），不重建；測試 `two_writers_leave_a_whole_file` 先讀好 2 份再寫，2 核心連跑 1000 次。第 272 列 #1066 已合併（399e1f3c），從 origin/main 開工 | #1089 | 第 272 列合併（已達成，399e1f3c） |
| 286 | TD-PATROL-QAP | swe | `tools/patrol.py`、`tools/test_patrol.py`、`docs/workflow/hooks.md`、`docs/process/autoflow.md`（2 份文件只改技術段落第 4 節的地方） | Done（PR #1104 合併 `fe3c0442`，合併即 Done；pm 的「qa-p 起 70 分鐘沒有通知時跑 `qa_run.py status`」規則到此結束，改由 `patrol.py` 通知）。原紀錄：swe-535，基底 origin/main（含 #1048），第 263 列 #1048 已合併（1b3ba7c4），從 origin/main 開工；py，高風險：流程工具，architect `r1090.md` 第 5.3 節第 1 點，architect 技術段落已在 issue（`arch-1091-tech.md`））：`patrol.py` 監看 qa-p 的名額，程序不在或執行超過 65 分鐘時通知 pm 1 次。要在 qa-p 前 5 次的觀察期結束前完成。lead 併入 PR #1090 備註第 3 點：名額沒有活著的程序、`nftest-qa` 還在時停止它。PR #1104 開了（`tools/patrol.py`、測試、`hooks.md`、`autoflow.md` 各 1 行，在範圍內；審查照 architect 技術段落）。PR #1104 更新 head `e545b294`（`patrol.py` +63 −2、測試 +117，文件各 1 行），MERGEABLE，等重審 | #1091 | 第 263 列合併（已達成，1b3ba7c4） |
| 287 | TD-CLAUDE-RUN-SHARED | swe | `tools/claude_run.py`（新）與測試、`tools/review_run.py`、`tools/qa_run.py` 與它們的測試、`tools/test_patrol.py`（只改 mock）、`tools/pr_queue.py`、`tools/test_pr_queue.py`、`docs/process/autoflow.md`（高風險清單） | Done（PR #1111 合併 `5921ed4f`，合併即 Done；審查與 qa-p 下一次 start 起用 `tools/claude_run.py`）。原紀錄：swe-539，基底 origin/main，py，高風險：流程工具，architect `r1090.md` 第 5.3 節第 2 點，architect 技術段落已在 issue（`arch-1092-tech.md`））：`review_run.py` 與 `qa_run.py` 的共用部分移到 `tools/claude_run.py`，行為不變。排在決定 257 第 5 點第 2 批（swe、triage）之前。PR #1111 開了（10 個檔都在範圍內：`claude_run.py` 新增與測試、`review_run.py` +28 −172、`qa_run.py` +29 −73、`pr_queue.py`、`autoflow.md` 等），審查照 architect 技術段落。PR #1111 review PASS（head `19c158ca`），交 platform-merge | #1092 | 第 263 列合併（已達成）；第 286 列 #1091 合併（已達成，fe3c0442）；第 292 列 #1103 合併（已達成，1ce8d80c） |
| 288 | Y-PLAYLIST-MEMBERS | swe | `src/youtube_catalog.rs`、`src/browse_youtube_watch.rs`、`src/browse_youtube.rs` 與測試 | Done（qa `docs/qa/Y-PLAYLIST-MEMBERS.md` PASS：下一部與自動接續跳過，決定 222 登入與匿名結束碼 0。真實面板項目沒有推論的徽章位置，`UUMO` 清單由清單 id 判斷；使用者自建清單裡的會員影片沒有確認，記為已知限制）。已合併（PR #1101，`2544d0ef`），等 qa（`browse --fake` 的下一部與自動接續、真實回應的徽章位置、決定 222 的未登入試播）。sa 已拿掉 REQ-YT-193 (b) 的已知例外。原紀錄：swe-532，基底 origin/main（含 #1081），cargo，一般，lead `lead-1087-fail-reply.md` 第 1、3 點）：`PlaylistItem` 加 `members_only`（`UUMO` 清單整個算，其他看徽章 style），`Watch::in_playlist` 用它，`autoplay_next`、`step_video` 跳過會員專屬且不送播放請求；會員專屬錯誤改比對型別。PR #1087 已合併（0dd00f3c），從 origin/main 開工。排在第 281 列 #1078 之前。PR #1101 開了：另改 `src/youtube_open.rs`、`src/browse.rs`（錯誤改比對型別，lead 在 #1094 同意）。和 PR #1099（#1043）同改 `src/browse.rs`，後合併的一方合併 main。PR #1101 review PASS（head `76ffd123`），交 platform-merge。合併後：sa 改 REQ-YT-193 (b) 的「合併前的已知例外」；設計文件第 43 行由第 281 列處理；qa 觀察真實播放清單的徽章位置（`metadataBadgeRenderer.style`，只用假資料測過）（platform `platform-1101-note.md`） | #1094 | 第 277 列合併（已達成，0dd00f3c） |
| 289 | UX-SETTINGS-SHORT | design | `docs/design/UX-SETTINGS-SHORT.md`（新）、設定畫面的 UI 檔（`src/browse_settings.rs` 等）與測試 | Done（qa `docs/qa/UX-SETTINGS-SHORT.md` PASS：400、450 px 可以捲動，焦點到關閉鍵，720 px 和 PR 的截圖 0 像素差）。已合併（PR #1102，`c04e7d12`），等 qa（main 的執行檔用 `tools/headless.sh` 與 `browse --fake`，視窗高 400 px 與 720 px 看設定畫面）。原紀錄：design-533，基底 origin/main（含 #1081），cargo，低優先，UX 缺陷，lead `lead-1087-fail-reply.md` 第 2 點）：視窗高度低於約 450 px 時，設定畫面的關閉鍵與說明文字超出視窗。做法由 design 定（最小高度或捲動），加 1 個低高度的測試。PR #1087 已合併（0dd00f3c），從 origin/main 開工。PR #1102 開了（設計文件、3 張截圖、`src/browse_settings.rs`，在範圍內）。PR #1102 lead 決定（platform `platform-1102-obs.md` 最後一節）：下一個改 `src/browse_settings.rs` 的任務，驗收加 1 項「測試 `a_low_window_scrolls` 比對完整的按鈕文字，不只比對開頭的「開」」，不單獨開任務 | #1095 | 第 277 列合併（已達成，0dd00f3c） |
| 290 | DEF-ATV-KEY-DIAG | swe | `src/mp4.rs`、`src/engine.rs` 與測試 | Done（qa `docs/qa/DEF-ATV-KEY-DIAG.md`，`cc505789`：分段 key `374708ff` 不在 license 的 2 把 key，也不是 moov 的 Widevine key；license 已釋放）。已合併（PR #1098，`c12d99f9`，regress pass=16 diff=0，load_max=8.40），等 qa（lead 先同意 1 次 Apple TV 租約）。原紀錄：swe-530，基底 origin/main，cargo，本機 cargo 優先，高風險：CDM 與 license，lead `lead-atv-key-diag.md` 技術段落與審查重點已在 issue）：#1036 Redo 2 的第 1 步，只加 log：每個 init segment 印 key id 雜湊（SHA-256 前 8 字元）、是否在 license、moov 的 `pssh` 數與 key 雜湊；停止前印 license 可用 key 的雜湊。不改行為，合併前本機跑 regress。和第 251 列 #1043 不同檔，可以並行。triage `docs/triage/APPLETV-PLAY-R2.md`：建議 `license kids=` 列全部 key 與狀態、`init fragment=` 加播放清單 PSSH 的 key 雜湊（方案 A，仍只改 `src/engine.rs`）。lead 補充 1（已在 issue）：照 triage 的 2 點加 log，`license kids=<h>:<狀態>` 列全部 key、`init fragment=` 加 `src_pssh_kid`、`src_pssh_ver`（第 0、1 版 `pssh` 都支援），測試加 1 項，Scope 不變 | #1096 | — |
| 291 | DEF-NF-REFRESH-AFTER-LOGOUT | swe | `src/netflix.rs` 與測試 | Done（PR #1100 合併 `67bc0539`，合併即 Done，不用 qa）。原紀錄：swe-531，基底 origin/main（含 #1089），cargo，低優先，高風險：登入資料檔的寫入，lead `lead-1093-followup.md` 技術段落與審查重點已在 issue）：背景更新在鎖裡檢查登入資料檔還在，不在時不寫也不開瀏覽器（log `refresh skipped: logged out`）；主動登入照舊可以建檔。用同 1 把鎖，第 285 列 #1089 已合併（9f41e027），從 origin/main 開工 | #1097 | 第 285 列合併（已達成，9f41e027） |
| 292 | TD-QA-RUN-FIXES | swe | `tools/qa_run.py`、`tools/test_qa_run.py`、`tools/hooks/qa_guard.py`、`tools/hooks/test_qa_guard.py` | Done（PR #1105 合併 `1ce8d80c`，合併即 Done，qa-p 第 1 次執行前合併已滿足）。原紀錄：swe-534，基底 origin/main（含 #1048），第 263 列 #1048 已合併（1b3ba7c4），從 origin/main 開工；py，高風險：守門 hook 與流程工具，lead `lead-1090-followup.md` 技術段落與審查重點已在 issue，review tab）：執行檔的 commit 由工具比對合併的 commit（不含時 `NO_VERDICT`「執行檔太舊」）；拿掉 `MERGED` 提示的「不留言」；`qa_guard.py` import 失敗時 deny；`base_env()` 拿掉 `NFPLAY_` 與名單外的 `NFVIEW_`、`OMNIPLAY_`。要在 qa-p 第 1 次真的執行前合併。和第 263 列同檔，PR #1090 合併後從 origin/main 開工。PR #1105 開了（`qa_run.py`、`qa_guard.py` 與 2 個測試，在範圍內；review tab，qa-p 第 1 次執行前合併）。PR #1105 更新 head `e6ad4c68`（照 lead B 改，另加 `docs/process/autoflow.md` 第 4.6 節 `NO_VERDICT` 1 行；和 PR #1104 改的第 303 行不同段），MERGEABLE，等重審 | #1103 | 第 263 列合併（已達成，1b3ba7c4） |
| 293 | DEF-ATV-REFRESH-FIXES | swe | `src/appletv_login.rs`、`src/browse_accounts.rs` 與它們的測試 | Done（PR #1113 合併 `d12d0c5d`，合併即 Done）。原紀錄：swe-541，基底 origin/APPLETV-DETAIL，從 PR #1110 的分支 `APPLETV-DETAIL`（PASS，head `20a560d9`，含 `save` 改用 `rename_own`）開工，`merge:hold`，決定 186。cargo，低優先，高風險：登入資料檔的寫入，決定 259 第 2 項，需 lead，lead 技術段落已寫 `lead-1099-followup.md` 第 1 節）：合併 DEF-ATV-LOGOUT-LOCK 與 #1043 已知限制第 1 點。(1) 登出與背景更新拿同 1 把鎖，登出後 `save` 不寫回 `cookies.json`，log `refresh skipped: logged out`；(2) 登入換新後清掉「已經更新過」的記號，同 1 份登入仍只更新 1 次。第 251 列 #1043 合併後開 issue，從 main 開工。PR #1110 已合併（`fad28d76`），`merge:hold` 可以拿掉。PR #1113 開了（`src/appletv_login.rs` +144 −28、`src/browse_accounts.rs` +43 −12，在範圍內，沒有 `merge:hold`；審查照 lead `lead-1099-followup.md` 第 1 節）。PR #1113 更新 head `58298bf4`（`appletv_login.rs` +170 −28，檔案和上次相同），等重審。PR #1113 review PASS（head `58298bf4`），交 platform-merge | #1109 | 第 251 列合併（已達成）；第 252 列合併（已達成，fad28d76） |
| 294 | UX-RELOGIN-SKIP-TEXT | design | `src/browse_relogin.rs` 與測試 | Done（qa `docs/qa/UX-RELOGIN-SKIP-TEXT.md` `1a9b4e97`，2 張畫面通過）。Merged（`fd786ffd`，design-544，基底 origin/DEF-ATV-REFRESH-FIXES（已合併，不用 `merge:hold`），PR #1113 已合併（`d12d0c5d`），從 origin/main 開工，不用 `merge:hold`。cargo，低優先，一般，決定 259）：背景更新因為登出被跳過時，失效列不寫「背景更新失敗」，第 1 行改成「<服務> 已登出。」（REQ-MSV-085，sa `ed6eb1cf`，pm 確認文字）。來源：platform `platform-1100-obs.md` 第 4 點。Netflix（第 291 列）與 Apple TV（第 293 列）都會有 `refresh skipped: logged out`，等 2 個都合併後 1 次改好。PR #1121 開了（`src/browse_relogin.rs` +62 −2，含測試，在範圍內，沒有 `merge:hold`）。PR #1121 review PASS（head `66a71573`），交 platform-merge。備註（platform `platform-1121-note.md`）：第 1 點文字 pm 已在 2026-12-28 確認（`216f7b60`）；第 2～5 點合成第 305 列。2026-12-28 PR #1121 合併（`fd786ffd`）；qa 用 `browse --fake` 看失效列 | #1117 | 第 291、293 列合併（已達成，67bc0539、d12d0c5d） |
| 295 | APPLETV-OBS8 | qa | —（網頁版觀察，文件 `docs/qa/APPLETV-OBS8.md`） | Done（qa `docs/qa/APPLETV-OBS8.md`：網頁版拿 2 把 key `faf3a7ee`、`25861513`，init 的 `tenc` 也是 `374708ff`，照常播放，推論是 H6；畫質大小和 omniplay 相同 862x466。第 2 項的 `BANDWIDTH` 與第 6 項沒有記到，lead `lead-obs8-decision.md`：不影響判斷，不再播）。原紀錄：qa，優先：擋第 250 列 #1036 第 2 步，lead 同意 1 次 Apple TV 租約，lead `lead-atv-obs8.md`，也貼在 #1036）：`cred_browser.py open appletv --task APPLETV-OBS8 --play`，9339 用網頁版播「禁谷」最多 60 秒。用 CDP 的 Network 記 5 項：電影頁 HTML 請求的 header 名稱；網頁版選的影片畫質（`RESOLUTION`、`CODECS`、`BANDWIDTH`）和 omniplay 的 862x466 比較；影片與音訊播放清單的 `EXT-X-KEY` 依 `KEYFORMAT` 計數與 Widevine key id 雜湊；`fpsRequest` 的次數、key 數、雜湊、`status`；master 的 `EXT-X-SESSION-KEY`。key id 只記 SHA-256 前 8 字元，不記 challenge、license、cookie、token，不截圖。播放前記下「繼續觀看」的狀態。播完關分頁、`cred_browser.py close 9339`、歸還租約，通知 lead 與 pm。lead `lead-atv-diag2.md` 加 2 項：(6) 網頁版選的音訊播放清單的語言、`GROUP-ID`、`CODECS`；(7) 這份音訊播放清單的 Widevine key id 雜湊，和 `25861513`、`374708ff` 比對 | — | — |
| 296 | DEF-ATV-KEY-DIAG2 | swe | `src/mp4.rs`、`src/engine.rs` 與它們的測試 | Done（qa `docs/qa/DEF-ATV-KEY-DIAG2.md`，`1ee58c32`：停在音訊的加密 init，`tenc` `374708ff`，`stsd_entries=1`，2 軌的 `seig_moov`、`seig_moof`、`sbgp` 都是 0；license 已釋放）。已合併（PR #1108，`9eb2f744`，regress pass=16 diff=0，load_max=6.88），等 qa（lead 先同意 1 次 Apple TV 租約）。原紀錄：swe-537，基底 origin/main，cargo，優先：擋第 250 列 #1036 第 2 步，高風險：CDM 路徑，決定 259 第 1 項，lead `lead-atv-diag2.md` 技術段落與審查重點已在 issue）：只加 log。`init fragment=` 加 `track=`、這 1 軌自己的 `src_pssh_kid`、`stsd_entries=` 與每個加密 entry 的 `tenc` 雜湊；每軌第 1 個加密 `moof` 印 `first encrypted moof track= seig= seig_kids= sbgp=`。輸出位元組與判斷不變，合併前本機跑 regress，合併後 qa 在 lead 同意的租約下播 1 次。從 origin/main 開工，和第 251 列 #1043 不同檔，可以並行。lead 補充 1（`lead-obs8-decision.md`，已在 issue）：`first encrypted moof` 改成 `seig_moov= seig_moov_kids= seig_moof= seig_moof_kids= sbgp=`，`seig` 在 `moov` 的 `sgpd`（第 2 版預設 index）與 `moof` 的 `traf` 都要看；測試加 1 項。PR #1108 開了（`src/mp4.rs` +209、`src/engine.rs` +143 −19，在範圍內；review 照 lead `lead-atv-diag2.md` 審查重點） | #1106 | — |
| 297 | TD-QA-RUN-NOTES | swe | `tools/test_qa_run.py`、`docs/process/autoflow.md`（第 4.6 節 `NO_VERDICT` 的處理欄） | Done（PR #1119 合併 `f8aa3acf`，合併即 Done）。原紀錄：swe-545，基底 origin/TD-CLAUDE-RUN-SHARED，從 PR #1111 的分支 `TD-CLAUDE-RUN-SHARED`（PASS，head `19c158ca`）開工，`merge:hold`，決定 186。py，低優先，一般：流程工具只加測試與文件，不改 `qa_run.py` 本身，不需 lead，PR #1105 review 第 1、2 點，platform `platform-1105-obs.md`）：(1) `NO_VERDICT` 處理欄補 2 句：沒有起 `claude` 時 `result.json` 沒有 `result`，原因在通知與 `run.log`；執行檔太舊時先重新 build 再跑；(2) 加 1 個測試：`gh pr view` 失敗時結果是 `ERROR`。第 3 點不處理。和第 287 列同改 `tools/test_qa_run.py` 與 `docs/process/autoflow.md`，排在它之後（決定 192）。PR #1119 開了（`merge:hold`，等 PR #1111 合併；這個任務自己的改動是 `tools/test_qa_run.py` +12（1 個測試）與 `autoflow.md` 第 4.6 節 1 行，在範圍內）。PR #1111 已合併（`5921ed4f`），`merge:hold` 可以拿掉 | #1118 | 第 292、287 列合併（已達成，1ce8d80c、5921ed4f） |
| 298 | DEF-ATV-PLAYLIST-KID | swe | `src/engine.rs` 與測試 | Done（修正有效：qa 有 `key from playlist track=audio`，沒有 `key not in the license`；lead `lead-1114-multi-trun.md` 判讀停止原因是另一個缺陷，改由第 306 列 #1128 修，剩下的實測併進 #1128 驗收 5）。原紀錄：Redo（qa 不通過，2026-12-27：key from playlist 有了，但音訊分段 `senc count 258 != trun count 64` 在 7 s 停止，`docs/qa/DEF-ATV-PLAYLIST-KID.md` `8e918da2`；交 triage 找根因，修正需 lead）。已合併（PR #1115，`9a1b2942`，regress pass=16 diff=0，load_max=10.04），等 qa（lead 先同意 Apple TV 租約）。原紀錄：swe-542，基底 origin/main，cargo，優先：第 250 列 #1036 第 2 步，高風險：CDM 與 license，決定 259 第 1 項，lead `lead-1036-step2.md` 技術段落與審查重點已在 issue，review tab）：HLS fMP4 加密分段，init 的 `tenc` key 不在 license 時，改用這個分段 `EXT-X-KEY` 的 Widevine key id（PSSH 只有 1 個 key id 且在 license 裡可用時），用在 `key_licensed` 與送給 CDM 的 `key_id`；`scheme`、IV 照 `tenc`；其他情形照舊停止。每軌第 1 次印 `key from playlist track= tenc= playlist=`。合併前本機跑 regress，合併後 qa 在 lead 同意的租約下播 60 秒以上。從 origin/main 開工。lead 補充 1（已在 issue）：讀 moov 時決定 1 次 key id，3 處共用；用這個分段自己的 `EXT-X-KEY`；測試加 2 項；qa 驗收加 8 s 後音量不是 0、沒有 `aac` 錯誤。PR #1115 開了（`src/engine.rs` +396 −42，含測試，在範圍內），review tab，照 lead `lead-1036-step2.md` 與補充 1 的審查重點。PR #1115 review 備註（lead 決定，platform `platform-1115-obs.md`）：第 3 項另開第 304 列；第 4 項 `src/mp4.rs` 的 2 處過時註解併進下一個改 `src/mp4.rs` 的任務 | #1114 | — |
| 299 | DEF-ATV-PAGE-PLAYABLES | swe | `src/appletv_play.rs` 與測試 | Done（lead 接受 API 路徑：`page playables=0`，`assets from=api`，播放沒被擋；不開後續任務）。Merged（PR #1126，`e32c0879`，regress pass=16 diff=0，load_max=6.00；qa 驗收第 7 點在 #1132 合併後 lead 同意的同 1 次 Apple TV 租約）。原紀錄：swe-548，基底 origin/main，cargo，一般，lead `lead-1036-step2.md` 最後一段）：電影頁 HTML 找不到 `playables`（log `page playables=0`），不擋播放（改用 `from=api`）。照 APPLETV-OBS8 第 1 項記下的網頁版 HTML 請求 header 名稱（`sec-fetch-dest`、`upgrade-insecure-requests` 等）修正頁面請求。第 298 列合併後開 issue。swe 在 #1124：電影頁請求缺的 `sec-ch-ua` 沒有補（決定 259 第 3 項），等 lead 決定；其他 header 已補，PR 照常送審。pm 同意先合併、qa 看 `page playables=`，仍是 0 時再開後續任務。lead 決定：`sec-ch-ua` 在 PR #1126 補上（只用 `web_ua::sec_ch_ua()`），不另開任務；退回 swe-548 補，合併後 qa 驗收第 7 點另經 lead 同意租約。lead：租約等 PR #1132 合併後，和 #1128、#1114、#1036、#1044 同 1 次；qa 另記網頁版電影頁請求的 `accept`、`accept-language`、`priority`（不記 `cookie`）。2026-12-27 驗收 7 不通過：`page html status=200`，`page playables=0`，`assets from=api`（播放沒被擋）；等 lead 決定繼續查或接受 API 路徑 | #1124 | 第 298 列合併（已達成，9a1b2942） |
| 300 | APPLETV-OBS9 | qa | —（網頁版觀察，文件 `docs/qa/APPLETV-OBS9.md`） | Done（qa `docs/qa/APPLETV-OBS9.md`，`8359160c`：`topResultsOnly=true`（3 個 `search` 都是）；網頁版在搜尋框內容改變時送 1 次 `search/hints` 和 1 次 `search`，按 Enter 不再送）。原紀錄：qa，優先：第 253 列 #1045 開 PR 前要，不用租約、不播放，lead 在 #1045 的留言）：`cred_browser.py open appletv --task APPLETV-OBS9`（不加 `--play`），在頁面內的搜尋框輸入 1 個詞，按送出。記 `uts/v3/search` 請求的 `topResultsOnly` 的值（旗標，可以記原文），其他參數只記名稱；記 `search/hints` 送了幾次。用完 `close 9339`，通知 pm 與 lead | — | — |
| 301 | APPLETV-OBS10 | qa | —（網頁版觀察，文件 `docs/qa/APPLETV-OBS10.md`） | Done（qa `docs/qa/APPLETV-OBS10.md`：回應沒有下一頁的欄位，網頁版自己算 `nextToken=<起點>:<數量>`，每頁 10 集，總數在 `totalEpisodeCount`；下一頁加 `selectedSeasonEpisodesOnly=false`、`includeSeasonSummary=false`）。原紀錄：qa，優先：擋第 302 列，不用租約、不播放，triage `docs/triage/DEF-ATV-EPISODES-PAGE.md` 第 5 節；triage 寫的 OBS9 已用在搜尋，改名 OBS10）：9339 不加 `--play`，在 `umc.cmc.6wsi780s` 的劇頁上頁內換頁，讓網頁版送 `uts/v3/shows/<id>/episodes`。記查詢參數名稱、回應 `data` 的 key 名稱、每次 `data.episodes` 的數量、有沒有第 2 次以上的請求與多的參數及值的形式、回應裡哪個欄位的值和那個參數相同；捲動集清單才送下一頁時記捲動後的請求。只記名稱、數量與形式。用完 `close 9339`，通知 pm 與 triage | — | — |
| 302 | DEF-ATV-EPISODES-PAGE | swe | `src/appletv_catalog.rs` 與測試 | Done（qa `docs/qa/DEF-ATV-EPISODES-PAGE.md` `8e022aa1`，6 部劇列出數等於總數）。Merged（PR #1123，`bccb3dff`；qa 用已登入的 browse 照 triage 交接單第 7 節，不用租約，並重看 #1044 第 2 項）。原紀錄：進行中（swe-546，基底 origin/APPLETV-SEARCH，從 PR #1116 的分支 `APPLETV-SEARCH`（PASS，head `f176715a`）開工，`merge:hold`，決定 186。cargo，一般：只改目錄的讀取，決定 259 不是高風險，triage `docs/triage/DEF-ATV-EPISODES-PAGE.md`）：Apple TV 詳細頁的集只讀 `shows/<id>/episodes` 的第 1 頁（大多 6 集），照回應的下一頁欄位讀完全部；上限 30 頁、值重複或沒有新的集時停止；照集 `id` 去重複，照（季、集）排序；每頁的 `playables` 都收；log `pages= stopped=` 與 `episodes data keys=`。測試 5 項。欄位名稱照第 301 列 OBS10。和第 253 列 #1045（PR #1116）同檔，排在它之後（決定 192），排在第 254 列 #1046 之前（缺陷優先）。OBS10 和交接單第 4.1 節的假設不同（沒有下一頁欄位），已請 triage 更新第 4、6 節後再開 issue。triage 已照 OBS10 更新交接單第 4～8 節（網頁版自己算 `nextToken=<start>:10`，停止靠 `totalEpisodeCount`，測試 11 項），issue #1120 開了。驗收加 PR #1116 備註第 4 點：`State.found`（`src/appletv_catalog.rs` 約 87 行）只在首頁重新整理或登入改變時清空，搜尋多時一直累積；改成有上限或換搜尋詞時清掉搜尋的部分，加 1 個測試。PR #1116 已合併（`48d391c4`），`merge:hold` 可以拿掉。PR #1123 開了（`src/appletv_catalog.rs` +135 −24、`tests.rs` +197，在範圍內，沒有 `merge:hold`）。（#1122 的 Apple TV 篩選 qa 已先做完） | #1120 | 第 301 列 OBS10（已達成）；triage 更新交接單（已達成）；第 253 列合併（已達成，48d391c4） |
| 303 | UX-MERGED-FILTER-ATV | design | `src/browse.rs`（合併模式的搜尋與篩選）與測試 | Done（qa `docs/qa/UX-MERGED-FILTER-ATV.md` `99d364d3`：Apple TV 篩選與 3 個服務輪流通過；Apple TV 的來源標示沒在畫面上確認，pm 接受）。Merged（PR #1125，`66ce5284`，qa-p 已起；`tests/fixtures/browse` 沒有 Apple TV 的假資料，qa 看畫面前要先準備）。原紀錄：design-547，基底 origin/main，cargo，低優先，一般，PR #1116 備註第 1～3 點）：合併模式的篩選加 Apple TV（現在是「全部、Netflix、Disney+」，選「全部」時已有 Apple TV 的結果）；輪流的順序照 sa 補的 REQ-MSV-074；補 2 個服務時 `merge::settle` 保留已顯示的卡、之後再併入的測試（PR #1116 備註第 3 點）。和第 253 列同改 `src/browse.rs`，等它合併。PR #1125 開了（`browse.rs` +110 −16；範圍外 `src/merge.rs`（`ListFilter` 加 Apple TV、搜尋與我的清單分開的篩選項目、settle 測試）、`src/browse_home.rs`（我的清單改用不含 Apple TV 的篩選）、`docs/usage.md`（篩選說明），pm 同意：都是篩選加 Apple TV 必要的接線）。qa-p PASS（只有 Netflix 與 Disney+ 的畫面）；Apple TV 的篩選、3 個服務輪流與來源標示交 qa 用已登入的 browse 補看（不播放，不用租約），和 #1120 合併後的實測排在同 1 次 | #1122 | 第 253 列合併（已達成，48d391c4）；sa 補 REQ-MSV-074（已達成） |
| 304 | DEF-ATV-SEEK-LOWRES | swe | `src/engine.rs` 與測試 | Done（pm 2026-12-27，fb898ff2，PR #1171；lead `lead-1155-qa.md`：技術段落的前提錯（Apple TV 是 notrack，不是 nokey），程式保留，驗收 3 改成播放不退步，qa 實測已通過。`(playlist)` 的實測等有較低的 variant 時再做（architect 登錄技術債）。triage 低優先查為什麼沒有較低的 variant） | #1155 | 第 324 列合併（已達成，505d1843）（同改 `src/engine.rs`，第 324 列優先） |
| 305 | UX-RELOGIN-SKIP-FOLLOWUP | design | `src/browse_relogin.rs` 與測試 | Done（qa-p #1127 PASS，3 張畫面符合規則）。Merged（PR #1129，`89e25264`；qa-p 等第 307 列 PR #1131 合併後起 1 次，看 3 種文字，也是 #1130 驗收 6）。原紀錄：design-549，基底 origin/main，cargo，低優先，一般，PR #1121 review 備註第 2～5 點，platform `platform-1121-note.md`）：(1) 從沒登入過 Netflix 時，失效列不寫「已登出」（第 1 次背景更新建立的 `cookies.json.lock` 讓它誤判）；(2) Apple TV 的登入檔不是由登出刪掉時（沒有 lock 檔），log 是 `refresh skipped: logged out`，失效列的文字和 log 一致；「已登出」的判斷規則由 design 在 issue 提出，pm 確認後 sa 補 REQ-MSV-085；(3) 測試經過 `expired_lines`，`logged_out_bar_not_disney` 拿掉服務條件時會失敗；(4) nit：`.lock` 字尾在 `browse_relogin.rs` 與 `msl.rs` 各寫 1 次，改用同 1 個常數（`msl.rs` 只改這 1 行）。PR #1129 開了（`browse_relogin.rs` +43 −26、`msl.rs` +4 −1：`LOCK_SUFFIX` 常數與 doc，pm 接受）。規則 3 列（登入已失效、已登出、未登入），REQ-MSV-085 sa `67679b9e`；合併後 qa 用 `browse --fake` 看 3 種 | #1127 | 第 294 列合併（已達成，fd786ffd） |
| 306 | DEF-MP4-MULTI-TRUN | swe | `src/mp4.rs` 與測試 | Done（triage `docs/triage/DEF-MP4-MULTI-TRACK.md`：這個修正有效，影片的 `bad NAL length` 是另一個缺陷，改由第 310 列修）。Merged（PR #1132，`3fdce1f5`，regress pass=16 diff=0，load_max=6.25；lead 預先同意的 Apple TV 租約已生效，qa 照 4 步實測）。原紀錄：swe-550，基底 origin/main，cargo，優先：擋第 250 列 #1036，高風險：CDM 路徑的樣本表，決定 259 第 1 項，需 lead，lead `lead-1114-multi-trun.md` 技術段落已在 issue，review tab，lead 在 PR 開出後寫審查重點，合併前本機跑 regress）：`fragment_samples_with` 讀 `traf` 裡全部的 `trun`（現在只讀第 1 個，Apple TV 音訊 `senc count 258 != trun count 64`）；順便修 `src/mp4.rs` 2 處過時的註解（PR #1115 備註）。合併後 qa 在 lead 同意的租約下驗 #1114 驗收 1～3 加 #1036 驗收 8 第 2 次，同 1 次租約可排 #1124、#1044 的實測。PR #1132 開了（`src/mp4.rs` +114 −26，含測試，在範圍內），review tab，等 lead 審查重點。lead 預先同意 1 次 Apple TV 租約（#1128 的 lead 留言），PR #1132 合併後生效：4 步（禁谷 90 s；等 300 s 再播 90 s；劇的網址被拒；選片畫面播 1 集 20 s），驗 #1128、#1114、#1036 驗收 7、8、#1124 驗收 7、#1062 驗收 7、#1044 第 6、7 項。2026-12-27 租約實測第 1 步：`senc` 錯誤沒再出現、音訊 90 s 正常；影片第 1 個加密分段 `bad NAL length`、`decode_errors=1`、90 s 只顯示 268 張，qa 停止並歸還（`463ddf57`）；交 triage，根因在這個 PR 時 Redo，不是時 Done | #1128 | — |
| 307 | TD-QAP-FAKE-ENV | swe | `tools/hooks/qa_guard.py`、`tools/hooks/test_qa_guard.py`、`tools/qa_run.py`（只改 `PROMPT`）、`docs/workflow/hooks.md` | Done（#1127 的 qa-p 用新的 env 與假登入檔，沒被擋下，驗收 6 通過）。Merged（PR #1131，`a08c903e`；驗收 6 的 qa-p 和第 305 列 #1127 同 1 次，platform-merge 在 #1123、#1132 合併後 build 再起）。原紀錄：swe-551，基底 origin/main，architect `arch-qap-fake-env-tech.md` 技術段落已在 issue；審查重點 lead 寫，結構一節 architect 寫；py，低優先，高風險：`tools/hooks` 與流程工具，決定 259 第 4、6 項，需 architect 技術段落，決定 262）：qa-p 的 `ENV` 清單沒有 `NFVIEW_FAKE_AUTH_EXPIRED`，#1117 的失效列畫面看不到，要另請 qa 補看；#1127 合併後會再遇到。加哪些變數、能不能建假的登入檔由 architect 定。合併後 qa-p 實測要等 #1127 合併。lead 同意界線並補 3 點（`lead-qap-fake-env-reply.md`，已併進 issue），審查用 review tab。PR #1131 開了（`qa_guard.py` +20 −4、`test_qa_guard.py` +68、`qa_run.py` +9 −1、`hooks.md` +4，在範圍內），等 lead 審查重點與 architect 結構一節 | #1130 | architect 技術段落（已達成） |
| 308 | DEF-ATV-SEARCH-EPOCH | swe | `src/appletv_catalog.rs` 與測試 | Done（pm 2026-12-27，efb53991，PR #1145，單元測試與 CI，不用實測）。原紀錄：進行中（swe-557，基底 origin/APPLETV-CONTINUE（`eb55177f`），PR 加 `merge:hold`。PR #1133 review PASS（head `eb55177f`），照決定 186 從 origin/APPLETV-CONTINUE 開工，PR 加 `merge:hold`；PR #1133 已合併時從 origin/main。cargo，低優先，一般，決定 259；platform `platform-1123-triage2.md`，PR #1123 重審的另記 1 點，triage 確認不是 #1120 的缺陷，main 原本就有）：`drop_all` 不清搜尋的 `term`，`found` 寫入時不檢查 epoch；搜尋在登入改變途中回來時，舊登入的結果寫進新狀態。改成登入改變時清 `term`，`found` 只收同一個 epoch 的結果，加 1 個測試。和第 254 列同改 `src/appletv_catalog.rs`，排在它後面。PR #1145 開了（`merge:hold`；自己的改動 `appletv_catalog.rs` +9 −2、`tests.rs` +32，在範圍內），一般審查。驗收 4 補（triage `platform-1145-triage.md`）：`home()` 同 1 個登入狀態（`account` 與地區相同）不呼叫 `drop_all`，加 3 個測試；PR #1145 退回作者。PR #1145 更新（head `45deac11`，`appletv_catalog.rs` +29 −5、`tests.rs` +105，3 個測試），等審查 | #1144 | 第 254 列 PR #1133 PASS（已達成） |
| 309 | TD-QAP-HAIKU | swe | `tools/qa_run.py`、`tools/test_qa_run.py`、`docs/process/autoflow.md` 第 4.6 節、`AGENTS.md` 角色表 qa-p | Done（第 1 次 qa-p 用 haiku；觀察期 4/5，第 3 次不計次（門檻次數 1；使用者決定維持 haiku 加規則，再 1 次「沒有證據」就改回 sonnet））。Merged（PR #1135，`e31b50df`；驗收 4 看合併後第 1 次 qa-p 的 `modelUsage`；觀察期前 5 次，pm 每次把執行目錄名稱通知 architect）。原紀錄：swe-553，基底 origin/main，lead 確認技術段落；觀察期第 5 點第 1 句照 architect 在 #1134 的留言，py，使用者決定，高風險：流程工具，決定 259 第 6 項，architect `arch-qap-haiku-tech.md` 技術段落已在 issue；審查重點 lead 寫，結構一節 architect 寫；觀察期規則已請 lead 確認）：qa-p 的模型從 `sonnet` 改成 `haiku`，第 4.6 節的觀察期換成前 5 次的比對規則。合併後每次 qa-p 結束，pm 把執行目錄名稱通知 architect，互動 qa 對同 1 個任務也做 1 次，pm 把結果交 architect。PR #1135 開了（`AGENTS.md` +1 −1、`autoflow.md` +16 −2、`qa_run.py` +1 −1、`test_qa_run.py` +1 −1，在範圍內），等 lead 審查重點與 architect 結構一節 | #1134 | — |
| 310 | DEF-MP4-MULTI-TRACK | swe | `src/mp4.rs` 與測試、`src/engine.rs`（呼叫處）、`commands/test_video.rs`、`test_audio.rs`（呼叫參數） | Done（pm 2026-12-27，驗收 5 第 1～4 步通過；接點跳 8 秒交 triage，lead `lead-atv-seam.md`）。 原紀錄：Merged（b68a3fbf，PR #1137，regress pass=16 diff=0，load_max=7.86）。等 qa：lead 已同意 Apple TV 租約，同 1 次做 #1136、#1114、#1036、#1062、#1044 第 6、7 項（#1136 lead 留言的 4 步），第 5 步 #1046 繼續觀看。 原紀錄：進行中（swe-554，基底 origin/main，lead `lead-mp4-multi-track.md` 技術段落已在 issue，review tab，lead 在 PR 開出後寫審查重點，合併前本機跑 regress；cargo，優先：擋第 250 列 #1036，高風險：CDM 路徑的分段解析，決定 259 第 1 項，需 lead 技術段落；triage `docs/triage/DEF-MP4-MULTI-TRACK.md`）：Apple TV 加密段的影片 init 有影片與 CEA-608 字幕 2 個 `trak`，`mp4.rs` 當成 1 個，字幕樣本混進影片（`bad NAL length`），timescale、`elst`、`trex` 也可能讀錯。改成只取要播的 `trak`，略過其他 `traf`。合併後 qa 在 lead 同意的租約下驗，同 1 次做 #1114、#1036、#1062、#1044 第 6、7 項。PR #1137 開了（`mp4.rs` +306 −39、`engine.rs` +57 −27（呼叫處，加 skipped 與 init 的 log、`file_origin`，pm 接受，交 lead 審查重點確認）、`test_video.rs`、`test_audio.rs` 各 +1 −1），review tab，等 lead 審查重點。lead（#1136 留言）：engine.rs 的 log 與 `file_origin` 接受；審查前退回作者補 `moof_tfdt` 照 `track_id` 選 `traf`、`init_kid` 只讀選到的 `trak`，各加 1 個測試；Scope 加 `commands/test_index.rs`（只改呼叫參數）。PR #1137 補完更新（head `9fde8b47`，`test_index.rs` +1 −1 是 lead 加的 Scope），等 lead 審查重點與 review tab | #1136 | lead 技術段落（已達成） |
| 311 | TD-SWE-CLAUDE-P | py | `tools/swe_run.py`（新）、`tools/patrol.py`、`tools/pr_queue.py` 與測試、`docs/process/autoflow.md`、`docs/workflow/hooks.md`、`AGENTS.md` | Merged（887fd927，PR #1142）。等驗收 4：第 317 列 #1148 用 `swe_run.py` 跑完 start 到 review 加 1 次 `--resume`，architect 核對 Read 與 /proc。原紀錄：進行中（swe-555，基底 origin/main，決定 265 補充 1 的技術段落已更新進 issue，py，決定 265，高風險：流程工具、沙箱與權限，決定 259 第 6 項，architect `arch-swe-claude-p-tech.md` 技術段落已在 issue；review tab，審查重點 lead 寫，結構一節 architect 寫）：不是高風險的 `py` 任務改用 `claude -p`，在 `pasta` 加 `bwrap` 的沙箱裡改檔，工具在沙箱外檢查、commit、開 PR。PR #1135 也改 `autoflow.md` 與 `AGENTS.md`，開 PR 前合併 origin/main。PR #1142 開了，作者補驗收 5（真的 `claude-api` 探測）。PR #1142 更新（head `9bc130f0`，退回 4 項已補）；新 head 要不要再跑 `claude-api` 探測等 lead 決定；驗收 4 留到合併後。lead：不再探測（舊 head 的結果仍有效）；合併後第 1 次真的 py 任務確認 `Read` 讀 worktree 成功、log 沒有 `/proc` 的讀取，architect 記下 2026-12-27 PR #1142 head 706c3602（修 CI linux 的 SandboxEnds），MERGEABLE，swe-555 已關，等重審。 2026-12-27 review PASS（head 706c3602）；4 點備註開第 326 列 TD-SWE-RUN-FOLLOWUP（lead `lead-1142-followup.md`）。；驗收 4 的 start→PR→review→合併已完成（#1148，PR #1159 PASS，03a37c0f）。`--resume` 依 lead 決定留到觀察期第 1 個真的 review FAIL | #1138 | — |
| 312 | TD-DRAFT-CLAUDE-P | py | `tools/draft_run.py`（新）與測試、`docs/process/autoflow.md`、`docs/workflow/hooks.md`、`AGENTS.md` | Done（pm 2026-12-27，cacd011e，PR #1167；驗收 3：triage 跑 1 次真的 `triage`（DRAFT，錯的引用 0，不採用：缺陷已修，不是獨立樣本），結果已交 architect（觀察期第 1 次）） | #1139 | 第 311 列 PASS（已達成）；第 326 列 PASS 或合併（已達成，PR #1161 PASS）（同改 `autoflow.md`、`hooks.md`，決定 192） |
| 313 | TD-DRAFT-CLAUDE-P2 | py | `tools/draft_run.py` 與測試、`docs/process/autoflow.md`、`docs/workflow/hooks.md`、`AGENTS.md` | Merged（307e2f18，PR #1173）。等驗收 3：`report`（platform-merge）、`structure`、`debt`（architect）、`req`（sa）各跑 1 次真的並留評語，交接 `pm-1140-acc3.md`（不佔名額）；驗收 3 進度：`debt` 完成（architect，改後採用）；還差 `report`、`structure`、`req` | #1140 | 第 312 列 PASS（已達成，PR #1167） |
| 314 | UX-PAGEKEY-ROW-SNAP | design | `src/browse_youtube.rs`（`yscroll::Scroll` 的 `page_key`）與測試、`docs/design/Y-HOME-STYLE.md`、`docs/design/Y-BROWSE-PAGEKEYS.md` | Done（pm 2026-12-27，qa-p 驗收 1～6，加速度最大 19587（architect 重算）；驗收 7～9 看 CI）。Merged（100c6354，PR #1143）。qa-p 已起動（2026-12-27，brief `qap-brief-1141.md`，驗收 4 的加速度）。 原紀錄：進行中（design-556，基底 origin/main，REQ 讀主 tree，sa `4f087c35` 改好 REQ-PLAY-079 (6)、REQ-YT-182 (8)；issue 內文由 claude-api 起草、pm 核對；開工前 origin/main 要含 `4f087c35`。cargo，低優先，一般，決定 259；#893 qa-p）：有列間對齊的頁面（REQ-YT-182），`Page Up`、`Page Down` 的目標直接取不超過 1 個可視高度的最遠列間位置，1 次動畫到位，不先超過再往回；`End` 有下一頁時，下一頁到達後位置不變。等 sa 改 REQ-PLAY-079 與 REQ-YT-182 (a)。PR #1143 開了（`browse_youtube.rs` +115 −14、`Y-BROWSE-PAGEKEYS.md` +15、`Y-HOME-STYLE.md` +3 −2，在範圍內），一般審查 2026-12-27 PR #1143 review PASS（3 點不擋：文件與測試缺口開第 318 列 #1149；驗收 4 的加速度交 qa-p brief `qap-brief-1141.md`）。 | #1141 | sa REQ（已達成，`4f087c35`；要已 push） |
| 315 | TD-QAP-EVIDENCE | py | `tools/qa_run.py`（只改 `PROMPT`）、`tools/test_qa_run.py` | Done（pm 2026-12-27，b6edf27a，PR #1160；驗收 4：architect `arch-qap-haiku-obs5.md` 核對 #1152 的 qa-p，漏判 0、誤判 0、沒有證據 0） | #1146 | 無 |
| 316 | TD-YTBG-LOAD-SLOW | qa | 不改程式碼（量測，`docs/qa/TD-YTBG-LOAD-SLOW.md`） | Done（pm 2026-12-27，qa 8352c2a1：差異是網頁載入的波動，這次新版較快，不是程式）。原紀錄：等 qa（不佔名額；低優先，一般，lead `lead-971-qa2.md`；不佔 cargo 與 py 名額） | #1147 | 無 |
| 317 | DOC-FRAMESTEP-WORDING | py | `docs/usage.md`（按鍵表逐格那 1 列） | Done（pm 2026-12-27，03a37c0f，PR #1159，只改文件，不用 qa-p）。`swe_run.py` 的第 1 個任務，review 1 次 PASS | #1148 | 無 |
| 318 | UX-PAGEKEY-ROW-SNAP-FOLLOW | design | `docs/design/Y-BROWSE-PAGEKEYS.md` 第 4 節、`src/browse_youtube.rs` 的 `Scroll::halt` 與 `yscroll` 測試 | Done（pm 2026-12-27，728f170c，PR #1170；驗收由單元測試與 CI 確認，不用另外實測） | #1149 | 第 314 列合併（已達成）、第 319 列 PASS（已達成） |
| 319 | DEF-YT-HALT-ALIGN | design | `src/browse_youtube.rs`（`Scroll::halt`）與測試 | Done（pm 2026-12-27，50de7f6d，PR #1164；qa-p PASS：滾輪與對齊動畫途中離開，回來沒有動畫） | #1150 | 第 314 列合併（已達成，100c6354） |
| 320 | TD-QAP-SCRIPT-DOC | py | `docs/usage.md` 第 9 節、`tools/qa_run.py`（只改 `PROMPT`）、`tools/test_qa_run.py` | Done（pm 2026-12-27，1373cfdc，PR #1169；驗收由單元測試與 CI 確認，不用另外實測） | #1151 | 第 315 列合併（已達成，b6edf27a） |
| 321 | DEF-CSD-BAR-DOUBLE | design | `src/app_window.rs`（`BarFrame`、`Chrome::bar_input`）、`src/browse.rs`（只改 `chrome_bar` 與測試） | Done（pm 2026-12-27，b4a93dcc，PR #1162；qa-p PASS：設定檔按鈕雙擊不最大化，空白處雙擊最大化與還原，REQ-UX-101 (5) 通過） | #1152 | 無 |
| 322 | TD-FIXTURE-YT-PLAYLIST-LONG | py（測試資料） | `tests/fixtures/browse/gen-youtube.py`、`youtube-playlist-PLfake3.json` | 取消（pm 2026-12-27：PLfake3 已有 24 項、約 3.2 個畫面高，qa 測的 5 項清單是 PLfake2，前提錯了）。原紀錄：進行中（swe-p slot-1，`swe_run.py`，執行目錄 TD-FIXTURE-YT-PLAYLIST-LONG-20261227-121956，基底 origin/main；`scope:` 只有 `gen-youtube.py`，產生的 JSON 可能被當成 Scope 外，py，低優先，一般，#863 互動 qa 第 3 節，REQ-YT-110 驗收要 3 個畫面高；下一個 `swe_run.py` 任務） NEEDS_WORK 只因 JSON 時不 `--resume`，改由同 1 個 worktree 的 swe tab 接手；記 1 次接手（檔案類型），不算門檻（lead）。 2026-12-27 `swe_run.py` NEEDS_WORK（JSON 不在工具算的 Scope），改由同 1 個 worktree 的 swe tab 接手。 | #1153 | 無 |
| 323 | TD-ATV-UPNEXT-FIXTURE | swe | `src/appletv_catalog/tests.rs`（必要時 `src/appletv_catalog.rs` 的判斷） | Done（pm 2026-12-27，5ee7d91a，PR #1165；驗收由 `cargo test` 與 CI 確認，不用另外實測） | #1154 | 無 |
| 324 | DEF-ATV-LEAD-SHIFT | swe | `src/engine.rs`（`region_shift`、`HlsSegs`）與測試 | Done（pm 2026-12-27，505d1843，qa `docs/qa/DEF-ATV-LEAD-SHIFT.md` 8079a292：Apple TV 6 項 PASS，Disney+ region 0 的 `shift` 都是 0.000s。未測：開頭有片頭區段的 Disney+ 片、第 1 句字幕和網頁版的比對，lead `lead-1156-qa.md` 接受，不用補測） | #1156 | lead 技術段落（已達成） |
| 325 | DEF-DSN-GRID-TEXT | swe | `src/browse_grid.rs`（失敗文字 1 處）、`src/browse.rs`（只移動 1 個測試） | Done（pm 2026-12-27，f27b0b48，PR #1166；驗收由單元測試與 CI（含 windows）確認，不用 qa-p） | #1157 | PR #1077 合併（已達成，fab27aec） |
| 326 | TD-SWE-RUN-FOLLOWUP | py | `tools/swe_run.py`、`tools/test_swe_run.py`、`docs/process/autoflow.md`、`docs/workflow/hooks.md`、`tools/hooks/roles.json`（只加 architect） | Done（pm 2026-12-27，0a19b7b1，PR #1161；驗收都由測試與 CI 確認，不用 qa-p） | #1158 | 第 311 列合併（已達成，887fd927） |
| 327 | DEF-SPECIALS-NEXT | swe | `src/browse_details.rs`、`src/browse.rs`（只改 `next_season` 與下一季文字）與測試 | Done（pm 2026-12-27，9723287a，PR #1172；驗收由單元測試與 CI 確認，不用另外實測） | #1168 | 第 323 列合併（已達成，5ee7d91a） |
| 328 | TD-QAP-SCRIPT-DOC2 | py | `docs/usage.md` 第 9 節、`tools/qa_run.py`（只改 `PROMPT` 1 句）、`docs/process/autoflow.md`（只改第 4.6 節的觀察期） | Done（pm 2026-12-27，ad12a10d，PR #1175；驗收由單元測試與 CI 確認，不用另外實測） | #1174 | 第 320 列 PASS（已達成，PR #1169） |
| 329 | DEF-ATV-LOWRES-ALT | swe | `src/appletv_play.rs` 與測試（必要時 `src/hls.rs` 的開清單函式） | 擱置（lead `lead-1177-park.md`，做法 A，2026-12-27；不佔名額）：engine 的 plan A 只看 HLS 的第 1 個 init，只改 Apple TV 會讓 seek 到加密段用錯 init。swe-573 已關，沒有開 PR，分支沒有 push。worktree `../wt/DEF-ATV-LOWRES-ALT-swe-573/` 有未提交的改動（`src/appletv_play.rs`、`src/appletv_play/tests.rs`、`src/hls.rs`），不要刪。engine 的部分由 architect 和 TD-1、TD-5 合成 1 項技術債。觸發條件：使用者回報 Apple TV 或 Disney+ 的 seek 慢，或有其他 HLS 服務要用 plan A；到時先做 engine 任務再做本任務，2 個 PR，不可以只合併 Apple TV 的部分 | #1177 | lead 技術段落（已達成） |
| 330 | APPLETV-PROGRESS-OBS3 | qa | —（網頁版觀察，文件） | Done（pm 2026-12-27，qa `docs/qa/APPLETV-PROGRESS-OBS3.md` 605ba535，#1178） | #1178 | — |
| 331 | DEF-ATV-RESUME-LEAD | swe | `src/appletv_progress.rs`、`src/appletv_play.rs`、`src/browse.rs`（Apple TV 從 bookmark 開始的 seek）與測試；lead 選 A 加 `src/playreport.rs`（只加 1 個欄位與方法）、`commands/browse.rs`、`commands/play.rs`（只加 `..`） | 等 qa（不佔名額；merged 73e57415，PR #1182，regress pass=16 diff=0；實測驗收 2 和第 258 列 #1179 的重做 (17) 用同 1 次 Apple TV 租約，等第 333 列 #1184 合併後使用者登入結果是 `user=yes`，pm 再交 qa）；lead `lead-1181-bookmark.md`：#1179 (17) 與 #1181 驗收 2 合併成 2 次 omniplay 播放，相隔 5 分鐘（第 1 次第 4 集約 90 s 做出 bookmark 兼 (17)，第 2 次從繼續觀看開始約 20 s），lead 預先同意這 2 次租約（條件：PR #1185 合併、登入結果 `user=yes`、合併後 main 的 release build 與 regress 和 main 相同；任 1 項不通過就停止並回報 lead） | #1181 | 第 333 列合併且使用者登入結果是 user=yes |
| 332 | DEF-ATV-NOUSER-OBS | qa | —（登入觀察，文件） | 擱置（lead 2026-12-27：使用者沒辦法在無頭瀏覽器登入；先做第 333 列，合併後使用者登入 1 次，結果 `user=no` 才恢復，lead 再寫登入方式與租約） | #1183 | 第 333 列合併後的登入結果是 user=no |
| 333 | DEF-ATV-NOUSER | swe | `src/appletv_login.rs`（含 mod tests） | Merged（ed47efc1，PR #1185）。等使用者執行 1 次 `omniplay login appletv`（coordinator 安排，`pm-1184-login.md`），最後 1 行交 lead：`user=yes` 時第 258、331 列交 qa；`user=no` 時恢復第 332 列 | #1184 | — |
| 334 | UX-MOCKUP-OVERLAY | designer（只有文件） | `docs/design/UX-MOCKUP-OVERLAY.html`、`.md` | merged（PR #1216 合併 b72be72c，designer-577；使用者確認「用這一套」）。REQ-YT-230～234（bf6a85a6、76e5e675）；展開卡與進度條跳轉等使用者決定| #1186 | — |
| 335 | UX-FULLSCREEN-DRAG | swe | `src/ui.rs`、`src/browse.rs`（含測試） | 等使用者確認（不佔名額；merged 1918f13e，PR #1188；驗收 2 qa 通過 `docs/qa/UX-FULLSCREEN-DRAG.md`）：驗收 3 由使用者在桌面確認 1 次（coordinator 轉，`pm-1187-user-check.md`），通過時判 Done；Windows 實測排 queue-home 第 36 列 | #1187 | — |
| 336 | DEF-HEADLESS-STOP | py（swe tab：Scope 有 .sh） | `tools/headless.sh`、`docs/workflow/hooks.md`、`docs/workflow/measure.md` | done（qa 合併後的檢查 3 項通過，docs/qa/DEF-HEADLESS-STOP.md） | #1189 | — |
| 337 | DOC-USAGE-DRAG-ATV | py（swe tab） | `docs/usage.md` | Done（42baa25e，PR #1192；pm 用驗收的 rg 指令核對） | #1191 | — |
| 338 | Y-SHORTS-SHELF | design | `src/youtube_catalog.rs`、`src/browse_youtube.rs`、`docs/design/Y-SHORTS-SHELF.md`（新） | done（qa 驗收 2、3 通過；位置由 #1197 修正，docs/qa/Y-SHORTS-SHELF.md 第 3 節） | #1193 | — |
| 339 | DEF-YT-WATCH-CHANNEL | swe | `src/youtube_catalog.rs`、`src/browse_youtube_watch.rs` | done（qa 驗收 3、4 通過，docs/qa/DEF-YT-WATCH-CHANNEL.md） | #1195 | — |
| 340 | DEF-YT-SHORTS-ROW | swe | `src/youtube_catalog.rs`、`src/browse_youtube.rs` | done（qa 驗收 3、4 通過，row_index=none 3 次，docs/qa/Y-SHORTS-SHELF.md 第 3 節） | #1197 | — |
| 341 | DOC-SHORTS-DESIGN-ROW | py（swe tab） | `docs/design/Y-SHORTS-SHELF.md` | done（merged 150b8e56，PR #1201；pm 核對第 3 節照 REQ-YT-201 (b)、不用 rowIndex） | #1199 | — |
| 342 | TD-MERGE-BASE-MAIN | py（swe tab） | `tools/issue.py`、`tools/test_issue.py` | done（merged 50fc3970，PR #1202；驗收都是單元測試，看 CI；驗證指令 python3 -I tools/test_issue.py） | #1200 | — |
| 186 | Y-ADS-BREAKS | swe | `src/youtube_play.rs`、`src/youtube_ads.rs` | Done（97f2c83a；Redo 由第 189、190 列完成，重驗 3 PASS，main 9972c0d6，`docs/qa/Y-ADS-BREAKS.md`） | #932 | — |
| 185 | Y-ADS-SLOT-CONFIG | swe | `src/youtube_ads.rs`（`parse_ad` 讀 `playerVars`）、`src/youtube_play.rs`（拿掉廣告的 `player` 請求）、`src/youtube_media.rs`（每個串流各自的狀態）、`src/youtube_sabr.rs`（需要時） | Done（6f16d97a，PR #931；qa `docs/qa/Y-ADS-SLOT-CONFIG.md`）：驗收 4 PASS。驗收 3：20 次中 1 次有片頭廣告，廣告播放成功（`ad1` itag 140、160，210942 bytes，`ad stage over via=ended`），正片接著播，結束碼 0；`has no player_response` 0 次。另 2 項交 lead：(1) 其他 19 次 `forecast_only=1 real=0` 時 `ads stop: preroll is empty`，停在 `ADS_MSG`，結束碼 1；(2) `ad2` 仍是 no video id | #930 | — |
| 179 | Y-ADS-RELOAD | swe | `src/youtube_play.rs`（`player` 請求與重取）、`src/youtube_sabr.rs`、`src/youtube_media.rs`、`src/youtube_ads.rs`、失敗訊息那處 |Done（Redo 由第 185 列 Y-ADS-SLOT-CONFIG #930 處理，lead 決定 230）。Redo（qa 驗收 6 FAIL，`docs/qa/Y-ADS-RELOAD.md`，lead 決定 227：程式保留不 revert，Redo 內容等第 184 列 OBS10 的結果由 lead 寫，決定 229）：合併在 8bc85294（PR #927），只在 `OMNIPLAY_YT_ADS=1` 時生效，決定 222 檢查 PASS，不擋出版。100 次都重取 1 次（`playabilityStatus=OK`，換了網址），重取後第 1 個請求收到 `sabr.media_serving_enforcement_id_error` code 2，沒有再收到 part 46；廣告 0 bytes，正片沒有開始，`ADS_MSG`，結束碼 1。`ad2` 都是 not sent（項目沒有影片 id）。第 86 列 #869 照舊 hold| #925 | — |
| 181 | Y-ADS-OBS8 | qa | —（網頁版觀察，文件） | Done（qa，`docs/qa/Y-ADS-OBS8.md`）：網頁的廣告階段沒有 part 46，也沒有重取 `player`。第 1 個 SABR 請求用正片的 config（回應 part 35、57、67），第 2 個換成廣告的 config 才有廣告的媒體。第 1、2 個請求都沒有 f16。等 lead 依結果寫 #925 的 Redo | #925 | — |
| 182 | Y-ADS-OBS9 | qa | —（網頁版觀察，文件） | Done（第 3 輪，qa `docs/qa/Y-ADS-OBS9.md`）：9337 看到 2 次片頭廣告。廣告的資料在 `ytInitialPlayerResponse.adSlots[]` 的 `instreamVideoAdRenderer.playerVars`；S2 的 config 不在 part 57、67。qa 建議下一輪拆 `playerVars`。9337 已歸還。等 lead 決定下一輪或寫 #925 的 Redo | #925 | — |
| 184 | Y-ADS-OBS10 | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/Y-ADS-OBS10.md`）：S2 的廣告 config 在 `adSlots[]` 的 `playerVars` 裡 `player_response`（JSON）的 `videoPlaybackUstreamerConfig`（標準 base64），網址是同一個 JSON 的 `serverAbrStreamingUrl`。`ad_break` 的回應沒有 config。9337 已歸還。等 lead 寫 #925 的 Redo | #925 | — |
| 183 | TD-SABR-REQ-LOG | swe | `src/youtube_media.rs`、`src/youtube_sabr.rs`（log 與單一測試） | Done（7f58f917，PR #929）：驗收 1～3 由 CI 與審查確認；決定 222 播放檢查 PASS（登入 shown=1156、未登入 shown=1155，結束碼 0） | #928 | — |
| 151 | Y-ADS-REQ4 | swe | `src/youtube_play.rs`（廣告的 `player` 請求）、`src/youtube_ads.rs`、`src/youtube_media.rs`、`src/youtube_sabr.rs`（需要時） | Done（Redo 由第 179 列 Y-ADS-RELOAD #925 取代，lead 決定 226。qa 驗收 5 FAIL，`docs/qa/Y-ADS-REQ4.md`）：200 次載入沒有廣告的 media header。廣告階段每個回應都是 part 46（`reload_player_response`），`media 0 bytes`，`none` 與 `viewport,f72` 相同，沒有欄位 38。預告 `real=2` 但只送 1 個廣告 `player` 請求（`ad1`），f16 只有 1 個 140。失敗時的畫面訊息是「無法開始下載影片。」加網路提示。qa 暫停出版。合併在 b340a2f6（PR #899） | #874 | 第 155 列合併（合併前） |
| 86 | Y-ADS-PLAY-2B | design | `src/player_bar.rs`、`src/player_skip.rs`、`src/theme.rs`、`src/youtube_open.rs`、`PingSender` 所在的檔（另拿掉停止規則與 `OMNIPLAY_YT_ADS`、片中 `ad_break`） | Done（f80684d9，PR #869，0.23.0）。qa 合併後 3 項都 PASS（#759） | #759 | — |
| 148 | Y-ADS-UNLISTED | swe | `src/youtube_media.rs`、`src/youtube_ads.rs`、`src/youtube_play.rs`、`src/youtube_open.rs` | Done（3561ec6a，PR #959）。qa PASS（`docs/qa/Y-ADS-UNLISTED.md`）：決定 222 檢查通過；12 次載入都沒有清單外的廣告（依條件不算 FAIL，路徑沒實測到）；開播到第 1 個畫格比 v0.23.0 慢，已登入 0.613 s、未登入 0.706 s（未登入的差和輪與輪的變動差不多大）。保留程式與開播時間交 lead 判斷 | #871 | — |
| 145 | Y-ADS-MIDROLL | swe | `src/youtube_ads.rs`、`src/youtube_play.rs`、`src/youtube_media.rs`、`src/bin/omniplay/commands/yt_play.rs`（和第 86 列同檔） | Merged（57dfbc13，PR #955，0.23.1）：第 2 項重驗片中路徑 PASS（97a7add4：停 204.501 s，從 204.500 s 接著播）；222 PASS。lead `lead-864-qa.md`：還差 2 項才判 Done：已登入上限 300 s，接著播之後至少 60 s 沒有錯誤（最多 5 次）；未登入同一部 300 s（最多 5 次，都沒有片中廣告時不算 FAIL，lead 判斷） | #864 | 第 206 列合併 |
| 161 | DEF-YT-HOME-MORE | swe | `src/youtube_catalog.rs`、`src/browse_youtube.rs` | Done（qa PASS，`docs/qa/DEF-YT-HOME-MORE.md`）：首頁續載 13 次、搜尋續載 4 次，每次都有卡片 | #888 | — |
| 154 | DEF-YT-REVERT-855 | swe | 只有 revert commit（`git revert -m 1 530a630b`） | Done（qa PASS：`yt-play aqz-KE-bpKQ 20` 登入與未登入都結束碼 0、有畫面）。可以出 v0.21.1 | #880 | — |
| 152 | Y-ADS-2B-FOLLOW | swe | `src/youtube_play.rs`、`src/youtube_ads.rs`、`src/bin/omniplay/ui.rs`、`src/browse.rs`（暫停與決定 242 的測試）、`src/bin/omniplay/commands/yt_play.rs`（1 處） | Done（pm 2026-12-27；第 3 項結束碼 1 目前沒有答案是停止的影片，之後遇到再確認）。Merged（PR #975，20b28701，0.23.1）：qa 做決定 222 檢查與 2 項補實測。模型的 `StopAtBreak` 改 TRUE 由下一個改到 `docs/formal/ads*` 的任務做（決定 242 第 5 點） | #878 | — |
| 153 | TD-YT-YTBG-PREWARM | swe | `src/browse_youtube.rs`、`src/bin/omniplay-ytbg/main.rs` | Merged（5a7b3ad9，PR #881）。等 qa 量測：3 s 與 10 s 點 YouTube 分頁，到 first-card 都在 2.5 s 以內，各 3 次 | #879 | — |
| 147 | DEF-WATCHDOG-REBOOT | py | — | Merged（306692cc，PR #870）。CI 的單元測試是驗收；下次重開機時確認 `REBOOT <btime> prompted=<n>` | #868 | — |
| 137 | Y-ADS-REQ3 | swe | — | Done（lead 決定 224）：由第 155 列 Y-ADS-REQ3B #884 取代。f38 不送（會觸發 part 46），viewport、f72 不設成預設值 | #854 | — |
| 149 | Y-ADS-OBS7 | qa | — | Done（qa，`docs/qa/Y-ADS-OBS7.md`，#759 留言）：3 部各 5 次，共 15 次都沒有片頭廣告，廣告階段的 f16、網址、media header 都沒有資料。lead 決定第 137 列的下一步 | #759 | — |
| 146 | Y-ADS-OBS6 | qa | — | Done（qa 0aec4ec7，`docs/qa/Y-ADS-OBS6.md`，#759 留言）：試 5 部，都沒有播出片中廣告。每部在廣告位置 T 前約 10 s 送 1 次 `player/ad_break`，回應只有 `adPlacementRenderer` 加 `clientForecastingAdRenderer`；SABR 路徑不變，沒有 `SABR_SEEK`。廣告影音怎麼送來仍未觀察到。lead 決定第 145 列的做法 | #759 | — |
| 114 | Y-ANON | swe | — | Done（第 2 次 Redo，7e81a36a，PR #867）。qa：背景更新、首頁 3 項 PASS；播放與回首頁重新載入在 revert 後補驗 PASS（`docs/qa/Y-ANON.md`） | #803 | — |
| 144 | WIN-V0202-ACCEPT | qa | —（winni 實機，經 ssh） | Done（qa PASS，`docs/qa/v0.20.2-windows.md`，2026-12-25 23:46～23:49）：SHA256 相同，`--version` 是 `0.20.2 (446d18c0)`，`browse --fake` 開得起來。lead 把可用記憶體條件放寬到 2 GB | — | winni 22:00 以後 |
| 138 | Y-ANON-OBS | qa | — | Done（qa 1e81ed8b，`docs/qa/Y-ANON-OBS.md`，#803 留言）：全新未登入訪客第 1 次首頁只有提示（0 部）；播 1 部 30 s 後首頁約 40 部（richItem 43、44），重新載入也有；首頁 3 次都沒有 `/youtubei/v1/browse` 請求，內容在頁面的 `ytInitialData`。lead 判斷播過影片後要不要重新載入首頁 | #803 | — |
| 139 | DEF-NF-NO-LOGIN-EXIT | swe | — | Done（c96be206，PR #857，qa 7ae1de89） | #856 | — |
| 136 | Y-ADS-OBS5 | qa | — | Done（qa 6b5d8c2d，`docs/qa/Y-ADS-OBS5.md`，#759 留言）：影片代號 2=avc1、4=VP9、8=AV1，音訊 1=AAC、3=Opus。只宣告 avc1 與 AAC 時仍有片頭廣告，格式 135 加 140（omniplay 能解）；加宣告 AV1 時廣告是 397 或 396 加 140。lead 寫 Y-ADS-REQ3 | #759 | — |
| 132 | Y-ADS-REQ2 | swe | — | Redo 併進第 137 列：qa（`docs/qa/Y-ADS-REQ3.md`）的 f18、f19 從第 1 個請求起就有，這項 PASS。第 137 列整體 FAIL | #846 | 第 137 列 |
| 133 | TD-SABR-REQ-FIELDS3 | py | — | Merged（b09481f3，PR #848） | #847 | — |
| 134 | Y-ADS-OBS4 | qa | — | Done（qa 6687b80a，`docs/qa/Y-ADS-OBS4.md`，#759 留言）：f38 是每個影片編碼 1 項（代號 2、4、8 加最大高寬與 fps）、2 項音訊、f4（249、350）、f5=3；送出廣告的請求上限是 1080p30，其他請求是正片最高畫質；f72 的 f2、f5 是同一個高度上限；f79 固定。lead 決定 #846 的 f38 | #759 | — |
| 129 | TD-SABR-REQ-FIELDS2 | py | — | Merged（1770623e，PR #841） | #840 | — |
| 130 | Y-ADS-OBS3 | qa | — | Done（qa 0e3ece8c，`docs/qa/Y-ADS-OBS3.md`，#759 留言）：廣告中網頁請求的 f2 是廣告的格式（251、397），`player_time_ms` 照廣告位置遞增；f1 有 20～22 個子欄位（f59=1080、f18、f19 是視窗大小）；f16 的 20 個不是正片格式；正片 f2 選 251 的 DRC 版。lead 寫修正任務 | #759 | — |
| 124 | DEF-YT-SEARCH-IME | design | — | Merged（c9e0755a，PR #832）。lead 依使用者開著輸入法跑的 log 判 Done 或另開修正 | #825 | — |
| 126 | Y-ADS-REQ | swe | — | Merged（856b8809，PR #831）。qa 用 `OMNIPLAY_YT_ADS=1` 重跑 3 部影片，結果在 #759 留言 | #829 | — |
| 106 | Y-LOGIN-BROWSER | swe | — | Merged（a3401fda） | #816 | — |
| 96 | DEF-YT-RELOGIN | swe | — | Merged（da5633fa，PR #821） | #781 | — |
| 140 | TD-YT-LOAD-TIME | swe | — | Done（qa 量測 `docs/qa/TD-YT-LOAD-TIME.md`，lead 判 Done）。後續第 153 列 TD-YT-YTBG-PREWARM | #859 | — |
| 141 | Y-PROGRESSIVE-LOAD-GRID | design | — | Merged（8f5f11fc，PR #865）。design 文件 `docs/design/Y-PROGRESSIVE-LOAD-GRID.md` 是第 142 列的樣式依據 | #860 | — |
| 142 | Y-PROGRESSIVE-LOAD-WATCH | design | `src/browse_youtube_watch.rs`、`docs/design/Y-PROGRESSIVE-LOAD-WATCH.md` | Merged（37fecf65，PR #866）。等 qa 驗收 | #861 | — |
| 143 | Y-SCROLL-PARITY | design | `src/browse_youtube.rs`、`src/browse_youtube_watch.rs` 的捲動處理、`src/browse_scroll.rs`（只加 `Scroller` 的 enum 值） | Done（pm 2026-12-27；條件 1 由 #1150 的 qa-p 通過，條件 2 播放清單 PLfake3 的互動 qa 已通過） | #863 | 第 142 列合併（合併前） |
| 156 | DEF-YT-TITLE-GLYPH | design | browse 字型設定所在的檔（PR 內文寫出） | Done（qa PASS，`docs/qa/DEF-YT-TITLE-GLYPH.md`）：缺的字是 emoji（💥），補 fallback 後沒有方框（v0.21.1 有）。RSS 多約 16.7 MiB | #887 | — |
| 157 | Y-WINDOWED-PLAY | design | YouTube 播放視窗的狀態與按鍵處理（設計文件列出） | Done（qa：REQ-YT-120～122 PASS，`docs/qa/Y-WINDOWED-PLAY.md`）。review N1 在 XWayland FAIL，Netflix 離開全螢幕後記的大小和舊版不同，登錄第 171 列 DEF-WINDOW-FS-SIZE #909。真實影片的丟幀檢查 qa 之後補 | #889 | — |
| 158 | Y-SCROLL-MOMENTUM | design | `src/browse_scroll.rs`（參數與曲線，Netflix 與 YouTube 一起生效） | Done（pm 2026-12-27，qa-p 驗收 6 通過，驗收 1～5 看 PR #907 的 CI）。Merged（15a857e7，PR #907）。等 qa：REQ-UX-099 捲動的慣性與兩端 | #904 | — |
| 159 | Y-HOME-CHIPS-OBS | qa | —（網頁版觀察，文件） | Done（qa，`docs/qa/Y-HOME-CHIPS-OBS.md`）：已登入時標籤列在 `richGridRenderer.header.feedFilterChipBarRenderer`，18～21 個；點標籤是用標籤的 token 送續載（`reloadContinuationItemsCommand`）。未登入的全新設定檔沒有標籤列。含 DEF-YT-HOME-MORE 的記錄項目 | — | — |
| 160 | Y-HOME-CHIPS | design | `src/youtube_catalog.rs`、`src/browse_youtube.rs` | Done（qa PASS，`docs/qa/Y-HOME-CHIPS.md`）：驗收 1～5 的單元測試由 review 與 CI 驗過，6、7 qa PASS。決定 222 的播放檢查：登入 PASS；未登入 2 次在 SABR 前逾時（負載約 110），#901 沒有改 SABR，不擋 Done，qa 負載降下後補跑。未登入補跑 PASS（`docs/qa/DEF-YT-AUTOPLAY-BROWSE.md` 第 4 節） | #892 | 第 143 列合併（合併前） |
| 162 | UX-CSD-TITLEBAR | design | `src/app_window.rs`、`src/window_state.rs`、`src/browse_nav.rs`、`src/platform/windows.rs`、`src/browse.rs`、`src/browse_home.rs`、`src/theme.rs`、`docs/usage.md`（lead 在 #898 同意，不改 `src/ui.rs`） | Done（pm 2026-12-27，c9fe19db，PR #900；互動 qa `docs/qa/UX-CSD-TITLEBAR-qa.md` 其他項目通過，REQ-UX-101 (5) 由 #1152 修正並經 qa-p 通過） | #898 | 第 157 列合併（合併前） |
| 163 | Y-HOTKEYS | design | 播放器的按鍵處理（REQ 後由 lead 定）、`docs/usage.md` 第 6 節 | Done（pm 2026-12-27，qa Netflix 逐格通過，60000901，license released）。Merged（6d83fac3，PR #896）。等 qa：逐格與影音同步（Netflix 要租約，暫停時前後各 3 次、播完 `license released`），YouTube 做 1 次；用低負載的機器量時間；決定 222 播放檢查 2026-12-27 qa：YouTube 與 Sintel 的部分通過；Netflix 逐格由 qa 依第 6.1 節自己領 Netflix 租約做（lead `lead-891-lease.md`，不併進 #1136）。 | #891 | 第 157 列合併（合併前） |
| 164 | Y-BROWSE-PAGEKEYS | design | 選片畫面的按鍵處理（REQ 後由 lead 定） | Done（qa-p 2026-12-27：Netflix、YouTube 搜尋、推薦清單、搜尋框通過；YouTube 首頁 `Page Down` 往回對齊是 REQ 衝突，改由第 314 列）。Merged（fc911442，PR #918）。等 qa：REQ-PLAY-079 選片畫面的 Page Up、Page Down、Home、End | #893 | — |
| 165 | DEF-YT-AUTOPLAY-BROWSE | swe | `src/ui.rs`（`end_step`、`end_play`、`cancel_start`、`play_failed`） | Done（qa，`docs/qa/DEF-YT-AUTOPLAY-BROWSE.md`）：驗收 1～3、5 的單元測試由 review 與 CI 驗過；4、5 qa PASS；決定 222 播放檢查 PASS。驗收 6 原記「不能驗證」，2026-12-26 由 #920 的 qa 補做 PASS（lead #897 留言：帳號播放清單頁 `playlists=0`，依驗收 1～5 判定）；`playlists=0` 由第 174 列觀察 | #897 | #896 合併（合併前） |
| 166 | FORMAL-WORKFLOW | py（文件） | `docs/formal/workflow.tla`、`workflow.cfg`、`workflow.md` | Done（986abd1e，PR #908）：只有文件，驗收是 CI 的 TLC（`docs/formal/workflow.cfg`，含 REQ-FML-011 的 `HeldMax = 1`） | #902 | — |
| 167 | TD-LOWLOAD-LOAD-FIRST | py（工具） | `tools/lowload.sh`、它的測試 | Done（15a1c254，PR #914）：只有工具，review 與 CI 驗過（#908 已先合併） | #911 | 第 166 列合併（合併前） |
| 168 | FORMAL-ADS | py（文件） | `docs/formal/ads.tla`、`ads.cfg`、`ads.md`（CI 的 TLC 段） | Done（7ed6cb16，PR #953）：只有文件，CI 的 TLC 驗過。反例交第 197 列 #954 與第 152 列 #878（決定 240）。片中廣告的模型在 #864 合併後另開 FORMAL-ADS-MIDROLL | #952 | — |
| 169 | FORMAL-PLAYER | py（文件） | `docs/formal/player.tla`、`player.cfg`、`player.md` | Done（6d970b87，PR #915）：只有文件，CI 的 TLC 驗過。反例交第 172 列 #912，租約交第 173 列 #913 | #905 | — |
| 170 | TD-CI-TLC | py（CI） | `.github/workflows/build.yml` | Done（1e17c6f1，PR #906）。只改 CI，驗收由 review 用 CI run 確認，pm 判 Done | #903 | — |
| 171 | DEF-WINDOW-FS-SIZE | swe | `src/window_state.rs` | Done（2e44c3a6，PR #917；qa PASS，`docs/qa/DEF-WINDOW-FS-SIZE.md`）：XWayland N1 與 Netflix `Esc` 後的 `player` 大小 2 個問題都修好 | #909 | #900 合併（合併前） |
| 172 | DEF-YT-CONT-REPEAT | swe | `src/browse_youtube.rs`（`SecState::take_next`、`mod tests`） | Done（006e1ac5，PR #919；qa PASS，`docs/qa/DEF-YT-CONT-REPEAT.md`）：決定 222 檢查登入與未登入 PASS，首頁續載 10 次 222 張沒有重複頁。驗收 1、2、4 由 CI 與審查確認 | #912 | 第 158 列合併（合併前） |
| 173 | TD-NFLEASE-RETURN-CHECK | py（工具） | `tools/nflease.py`、它的測試 | Done（afd9bfe7，PR #916）：只有工具，review 與 CI 驗過 | #913 | — |
| 174 | Y-PLAYLISTS-OBS | qa | —（網頁版觀察，文件） | Done（qa 7d700020，`docs/qa/Y-PLAYLISTS-OBS.md`）：網頁版 `/feed/playlists` 有 19 個（`lockupViewModel`，含 `WL`、`LL`），omniplay `playlists=0`（`playlists_of` 只找 `gridPlaylistRenderer`、`playlistRenderer`）。解析缺陷已交 triage（DEF-YT-PLAYLISTS-LOCKUP，第 175 列），修好後補做 #897 驗收 6。9337 已歸還 | — | — |
| 175 | DEF-YT-PLAYLISTS-LOCKUP | swe | `src/youtube_catalog.rs`（`playlists_of`、`PlaylistInfo`、測試）、`src/browse_youtube.rs`（影片數的顯示、播放清單頁的空白文字） | Done（27a9dcd4，PR #922；qa PASS，`docs/qa/DEF-YT-PLAYLISTS-LOCKUP.md`）：`playlists=14`，`PL` 清單播完接著播下一部；#897 驗收 6 也通過；決定 222 檢查 PASS。驗收 1～5 由 CI 與審查確認 | #920 | 第 172 列合併（合併前） |
| 176 | Y-PLAYLISTS-OBS2 | qa | —（網頁版觀察，文件） | Done（qa，`docs/qa/Y-PLAYLISTS-OBS2.md`）：id 用 `contentId`（和 `watchEndpoint.playlistId` 相同；`YS` 是 `reelWatchEndpoint`，`contentId` 只有 2 個字元）；影片數在 `thumbnailBadgeViewModel.text`（`RD` 沒有）；`PLAYLIST` 18 個（`WL` 1、`LL` 1、`PL` 11、`RD` 3、`FL` 1、`YS` 1），課程 1 個。lead：`YS` 不列、`FL` 照列。9337 已歸還 | — | — |
| 177 | TD-FLAKY-WATCH-FIRST-FRAME | swe | `src/browse_youtube_watch.rs`（只有 `mod tests`） | Done（ee1fe915，PR #923）：只有測試，review 與 CI 驗過 | #921 | — |
| 178 | TD-FLAKY-YPLAY-TMP | swe | `src/youtube_play.rs`（只有 `mod tests` 的 `tmp`） | Done（836ae19b，PR #926）：只有測試，review 與 CI 驗過 | #924 | — |
| 180 | Y-SHORTS-OBS | qa | —（網頁版觀察，文件） | Done（qa `docs/qa/Y-SHORTS-OBS.md`，2026-12-29，9337 已關）：交 sa 寫 Y-SHORTS-SHELF 的 REQ（`pm-shorts-req.md`） | — | — |
| 150 | TD-VERSION-RULE | py（文件） | `docs/workflow/release.md`、`AGENTS.md`（「出版」節 1 行） | Merged（d83634a6，PR #883）。只有文件，pm 判 Done | #873 | 決定 220 commit |
| 107 | DSN-LOGIN-PROFILE | swe | — | Merged（9492d543） | #818 | — |
| 105 | NF-LOGIN-BROWSER | swe | — | Merged（4fbeeb8d，PR #833）。Netflix 實測要租約（qa） | #817 | — |
| 125 | DSN-LOGIN-REFRESH | swe | — | Done（00617be5，PR #842，qa 676eff2e） | #828 | — |
| 120 | DEF-RELEASE-ARCH | py | — | Merged（ab76983b，PR #812）。v0.20.2 第 1 次附 Arch 版 | #811 | — |
| 115 | DEF-YT-CATALOG-AUTH | swe | — | Merged（90442f70，PR #809）。qa 在 #784 留言 4 個值 | #804 | — |
| 113 | DEF-YT-SEARCH-HIDDEN | design | — | Done（lead：原因是輸入法開著時欄位收不到字），由第 124 列接手 | #802 | — |
| 112 | DEF-YT-ADS-ROUTE | swe | — | Merged（8e8ab2be，PR #806） | #801 | — |
| 117 | TD-SABR-REQ-FIELDS | py | — | Merged（68ea5bb3，PR #808） | #807 | — |
| 118 | Y-ADS-OBS2 | qa | — | Done（qa `docs/qa/Y-ADS-OBS2.md`，#759 留言）：廣告中的請求大多沒有 f2、f3，f16 只列音訊 251、250，f21、f24 都沒有，`player_time_ms` 都是 0，網址相同，f19.f5 從第 3 個請求起都帶著。第 86 列 2b 等 lead 決定 | #759 | — |
| 100 | DEF-RELEASE-YTBG | py | — | Merged（51dacab4），v0.20.1 已出版 | #783 | — |
| 110 | DEF-PATROL-LOGIN-RE | py | — | Merged（c27177a9） | #791 | — |
| 101 | DEF-YT-HOME-EMPTY | swe | — | Merged（caabc9d9）。3 個不擋項目（Shorts 算略過、播放清單 network 的根因）等 qa 的真實帳號 log 後由 lead 合成 1 個後續任務 | #784 | — |
| 102 | UX-MOCKUP-LOGIN | designer（只有文件） | — | Merged（c381ca0e）。使用者選方式 1 加帳號中心（決定 208） | #786 | — |
| 104 | TD-LOGIN-BROWSER | swe | — | Merged（f127d46c，PR #796）。Windows 的 Edge 實機在 queue-home 第 30 列 | #792 | — |
| 108 | UX-ACCOUNT-HUB | design | — | Merged（5a22a33e，PR #834） | #819 | — |
| 127 | TD-LOGIN-LASTOK | swe | — | Done（1c9165d1，PR #845，qa dba043b7） | #835 | — |
| 131 | TD-LOGIN-LASTOK-YT | swe | — | Done（61c52c21，PR #852，qa dba043b7） | #843 | — |
| 94 | Y-JSC-WORKER-LOG | swe | — | Merged（cf1729c2） | #777 | — |
| 93 | TD-WATCHDOG-READY | py | — | Merged（380d3152） | #776 | — |
| 109 | TD-PATROL-FOLLOWUP | py | — | Merged（25b45e6a，PR #800） | #789 | — |
| 116 | DOC-HOOKS-REFILL | py | — | Merged（f9faedf1） | #805 | — |
| 121 | DEF-PATROL-TEST | py | — | Closed（不用改：TD-PATROL-FOLLOWUP 的 4efd584b 已修好，swe-396 在 main 驗證 43 個測試通過） | #822 | — |
| 128 | DEF-PATROL-PANE-GONE | py | — | Merged（45520291，PR #838） | #837 | — |
| 122 | TD-FMT-CLEANUP | py | — | Merged（6464954d） | #824 | — |
| 123 | DOC-YT-LOGIN-USAGE | py | — | Merged（7468ddca，PR #839） | #823 | — |
| 89 | DEF-YT-ADS-SABR-CTX | swe | — | Done（7b7bfb67，lead 判定） | #768 | — |
| 95 | Y-FORMATS | swe | — | Merged（a38804f7，PR #794） | #780 | — |
| 119 | TD-YT-REQ-UNIFY | swe | — | Merged（4aca5b66，PR #853） | #810 | — |
| 92 | DEF-FLAKY-YT-TESTS | swe | — | Merged（ecbec949） | #774 | — |
| 103 | DEF-FLAKY-DSN-WAIT | swe | — | Merged（998b5d51） | #787 | — |
| 97 | Y-QUALITY-MENU | design（加 swe，lead 定） | — | Done（swe 部分 a4cb21c4 PR #830，design 部分 84426f65 PR #836）。qa 驗收 4 PASS（`docs/qa/Y-QUALITY-MENU.md`） | #782 | — |
| 98 | Y-AUTOPLAY-NEXT | swe | — | Merged（c855f64e） | #797 | — |
| 99 | Y-RESUME | swe | — | Merged（15268fd3，PR #851）。PR 內文沒有查真實帳號首頁與訂閱有沒有 `startTimeSeconds`，交 qa 驗收時記錄；都沒有時 pm 另開觀看紀錄頁（先做示意稿，決定 198） | #798 | — |
| 135 | TD-YT-PLAY-DEAD | swe | `src/youtube_login.rs`、`src/browse_youtube.rs`（`RealYt`）、`src/youtube_play.rs`（`load_cookies_or_anon`、`Stats` 的續播 watchtime） | Done（qa PASS，`docs/qa/TD-YT-PLAY-DEAD.md`；869179a6，PR #872） | #850 | — |
| 91 | DEF-RELEASE-GH-R | py | — | Merged（9c8bdc96），v0.20.0 已出版 | #772 | — |
| 90 | TD-CLOSED-AGENTS-LOCAL | py | — | Merged（fbb5b593） | #770 | — |
| 76 | DEF-WIN-APPEND-QUOTA | swe | `src/platform/windows/mfbrowse.rs`、`mfdash.rs`、`mfplay.rs`（lead 擴大） | Merged（d8be40ad，PR #764） | #625 | #643 已合併 |
| 77 | TD-WIN-SWITCH-AUDIO | swe | — | 移回 `tasks/queue-home.md` 第 27 列（home 恢復，win-lead 派） | #732 | — |
| 78 | X1-WIN-NF-SUBS | swe | `src/msl.rs`（`WINDOWS_PROFILES`） | Merged（ef0721cd，PR #754） | #747 | X1-WIN-NF-AUDIO（PASS） |
| 88 | TD-MERGE-HOLD | py | — | Merged（b6b433ff） | #766 | — |
| 87 | DEF-MAIN-WIN-CLIPPY | py（名額） | — | Merged（70ecefbd） | #760 | — |
| 84 | DEF-WATCHDOG-HERDR-SOCK | py | — | Merged（35577f61） | #755 | TD-AUTOFLOW-WATCHDOG 已合併 |
| 75 | TD-AUTOFLOW-WATCHDOG | py | — | Merged（acf8d3fa）。安裝後失敗通知測試失敗，修正見第 84 列 | #745 | — |
| 79 | DOC-0200-USAGE（修正） | py（文件） | — | Merged（77a4b8d0，PR #681） | #674 | — |
| 80 | DOC-WIN-REFRESH | py（文件） | — | Merged（7e202df9） | #739 | — |
| 81 | X1-WIN-NF-AUDIO（合併 main） | swe | — | Merged（7029520c，PR #643）。實機 REQ-XPL-035 (3) 等 home 恢復 | #640 | — |
| 82 | UX-DETAIL-DSN（CI 修正） | design | — | Merged（fb24451b，PR #697） | #686 | — |
| 83 | TD-LINUX-DESKTOP | py | — | Merged（9319df1a） | #752 | — |
| 0 | UX-MOCKUP-MERGED | py（design） | — | Done（7f41ebe5） | #608 | — |
| 1 | UX-NAV-GENRE-R3 | swe | — | Merged（ed96e02d），已 pick 043bc511，v0.19.0-rc.4 | #545 | — |
| 2 | UX-NAV-SVC-SWITCH | design | — | Merged（e6a5e406） | #581 | — |
| 3 | TD-AUTOFLOW-TOOLS | py | — | Merged（f5ce1736） | #582 | — |
| 4 | TD-HOOK-RM-VAR-FIX | py | — | Merged（8cbf21a1） | #584 | — |
| 5 | TD-NF-MANIFEST-LOG | swe | — | Merged（4ac3de72） | #586 | — |
| 6 | UX-NAV-LANG | design | — | Merged（2188b27e） | #574 | — |
| 7 | TD-DEV-PROFILE-SIZE | swe | — | Merged（1c5a97db） | #596 | — |
| 8 | DEF-DSN-EXTXMAP-LIMIT | swe | — | Merged（04ceecee） | #591 | — |
| 9 | DEF-PLAY-ERRMSG-CAUSE | swe | — | Merged（b3e1f54f） | #592 | — |
| 10 | UX-RATING-NF | swe | — | Merged（ed10a463） | #589 | — |
| 11 | UX-REMIND-BILLBOARD | design | — | Merged（6fa3392a） | #588 | #554 |
| 12 | TD-AGENTCLOSE-FAILHEAD | py | — | Merged（9129feb3） | #598 | — |
| 13 | TD-HOOK-RMDIR | py | — | Merged（ba084e4b） | #599 | — |
| 14 | DEF-DSN-PASSWORD-LOGIN | swe | — | Merged（f3040676） | #602 | — |
| 15 | TD-DSN-TOKEN-SELFWRITE | swe | — | Merged（68ba359d） | #607 | — |
| 111 | TD-AV1-NITS | swe | — | Merged（fce0b5ff） | #799 | — |

2026-12-24 pm：backlog 沒有 pm 能直接寫成 ready 的 swe／design 任務，剩下的都要 lead 的技術段落。請 lead 依序補：TD-NF-MANIFEST-LOG（解開 UX-SKIP-NF）→ UX-RATING-NF → UX-REMIND-BILLBOARD。
2026-12-24 lead 開 issue：TD-NF-MANIFEST-LOG #586（ready）、UX-REMIND-BILLBOARD #588（等 PR #554）。UX-RATING-NF 仍需 lead。
2026-12-24 lead：UX-RATING-NF 開 issue #589（ready）；UX-NAV-LANG 不等 #563，改 ready。
2026-12-24 pm：backlog 沒有 `py` 角色（只改 Python 或文件）的 Pending 任務，py 名額先空著。有新的工具或文件任務時補進來。
2026-12-24 lead 開 issue：DEF-DSN-EXTXMAP-LIMIT #591、DEF-PLAY-ERRMSG-CAUSE #592（改同檔，先後派）。pm 排序：#591 排第 1 個 ready。
2026-12-24 lead 決定 185：TD-DEV-PROFILE-SIZE #596（`Cargo.toml` 縮小 dev profile 的 debug info），排在 ready 的最前面。
2026-12-24 lead：新 py 任務 TD-AGENTCLOSE-FAILHEAD #598（`tools/agent_close.py` 的缺口），內文已齊，ready。
2026-12-24 lead：新 py 任務 TD-HOOK-RMDIR #599（rm_guard 涵蓋 rmdir），等 PR #587 合併。
2026-12-24 pm：本機沒有 ready。3 項等 PR（#597、#554、#587），platform 合併佇列有 16 個 PR。已請 lead 判斷能否像 UX-NAV-LANG 一樣，以前提分支為基底先開工（#592 基於 DEF-DSN-EXTXMAP-LIMIT、#588 基於 UX-REMIND、#599 基於 TD-HOOK-RM-VAR-FIX）。
2026-12-24 lead：DEF-DSN-PASSWORD-LOGIN 開 issue #602（技術段落已齊），從 home 佇列移來本機，等 PR #579。本機沒有其他無前提的任務；UX-SKIP-NF 等 #593 合併與 qa 的 `[nfmanifest]` 結果。
2026-12-24 lead 決定 186（autoflow 4.3）：4 項以前提分支或 origin/main 為基底先開工，改 ready。cargo 優先序：#592 → #602 → #588；py：#599。
2026-12-24 coordinator：cargo 2/2（swe-279、design-256 修 #554 衝突）。本機沒有 ready；#588 等 #554 更新。
2026-12-24 pm：cargo 1/2、py 0/2，沒有 ready。可以補的只有 TD-DSN-TOKEN-SELFWRITE（home 佇列，等 DEF-DSN-PASSWORD-LOGIN）：已問 lead 能否移來本機，以 origin/DEF-DSN-PASSWORD-LOGIN 為基底，並寫技術段落（改到登入資料，需 lead）。
2026-12-24 lead：UX-MOCKUP-MERGED（使用者要求優先，design-N，py 名額）排第 1，pm 開 issue #608；TD-DSN-TOKEN-SELFWRITE 移來本機，issue #607，基底 origin/main，已派 swe-281。
2026-12-24 pm：沒有 ready。下一個候選是 UX-SKIP-NF：TD-NF-MANIFEST-LOG 已合併（4ac3de72），等 qa 用 main 播 1 集取得 `[nfmanifest]` 結果，lead 再寫技術段落。
| 16 | TD-PLAY-HISTORY | swe | — | Merged（65aaa1de） | #612 | — |
| 24 | X1-WIN-PKG | swe | — | Merged（133bce37） | #624 | — |
| 25 | X1-WIN-INSTALL-DOC | py | — | Merged（ac6d23ec） | #638 | #624 |
| 26 | X1-WIN-DSN-FEAS（第 1 步） | py | — | 第 1 步 Merged（c43252d4）。第 2 步在 home 佇列第 10 列 | #627 | — |
| 27 | X1-WIN-RELEASE-EXE | py | — | Merged（afaf612e） | #628 | #624 |
| 28 | TD-LINUX-PKG | py | — | Done（bf2304b5，PR #648；v0.20.0 的 Release 有 4 個檔，platform-merge 在 #645 確認） | #645 | #641 PASS |
| 29 | TD-CI-MERGE-FLOW | py | — | Closed（決定 193，被 merge queue 取代；PR #639 關閉） | #632 | — |
| 30 | TD-CI-ARCH-BUILD | py | — | Merged（e5d672b3） | #633 | — |
| 31 | TD-REREVIEW-WARN | py | — | Merged（a3f06b62） | #636 | #590 PASS |
| 32 | TD-CI-REGRESS-NOCDM | py | — | Merged（f0a638f4），只有文件，Done | #634 | — |
| 46 | DEF-HOME-UPDATEPAGE-2 | swe | — | Merged（0a5b894f），qa main 實測 PASS（b2ada377），0.20.0 rc 時判定 | #676 | — |
| 47 | DEF-CARD-RELOGIN | swe | — | Merged（5acdbb10） | #677 | — |
| 48 | DEF-SEARCH-RELOGIN-MSG | swe | — | Merged（3473013a） | #678 | #677 PASS |
| 51 | DEF-VERSION-SOURCE | swe | — | Merged（75693495）。rc 時檢查 --version 印 0.20.0 | #691 | — |
| 49 | DEF-WIN-PKG-DEMO | py | — | Merged（cb761d43）。條件 5 待 win-lead 在 winni 驗 | #687 | — |
| 50 | UX-WINDOW-STATE | swe | — | Merged（6e3785a3） | #688 | #710 PASS |
| 52 | Y-LOGIN | swe | — | Merged（4d248c11） | #698 | — |
| 53 | Y-PLAY | swe | — | Merged（c0922a8b） | #702 | Y-LOGIN |
| 54 | Y-CATALOG | swe | — | Merged（e0d693e3） | #700 | Y-LOGIN |
| 55 | Y-ADS-PLAY | swe | `src/youtube_play.rs`、`src/youtube_media.rs`、新 `src/youtube_ads.rs`、播放器控制列的檔 | Done（3 部分都合併，2b #759 Done，0.23.0）。片中廣告在第 145 列 | #737 | 第 71、72、73 列已合併 |
| 85 | Y-ADS-PLAY-2A | swe | — | Done（c2033b7d，PR #765）。backoff 由後續 Y-ADS-* 修好，片頭廣告 0.23.0 端到端 PASS | #758 | 第 55 列第 1 部分（#757 分支） |
| 56 | Y-SUBS | swe | — | Merged（a73218f3） | #746 | Y-PLAY 已合併、#735 PASS |
| 57 | UX-MOCKUP-YT | design（py） | — | Done（5c1d58da） | #699 | — |
| 58 | Y-UI | design | — | Merged（cab2358e） | #715 | — |
| 59 | Y-PLAY-SABR | swe | — | Merged（50b89ecc） | #703 | — |
| 60 | DEF-CARD-RELOGIN-LATE | swe | — | Merged（392cb9ee） | #704 | #678 PASS |
| 61 | Y-PLAY-WIRE | swe | — | Merged（67f4c454） | #709 | #707、#708 PASS |
| 62 | Y-UI-WATCH | design | — | Merged（c75411cd） | #721 | #716、#718 PASS |
| 63 | Y-CATALOG-NEXT | swe | — | Merged（47361a0a） | #714 | Y-CATALOG（PASS） |
| 64 | Y-CLIENT-INFO | swe | — | Merged（162e759f，PR #725） | #717 | #718、#720 PASS |
| 65 | DEF-YTBG-BINDINGS | swe | — | Merged（4e76054e） | #719 | Y-PLAY-WIRE（PASS） |
| 66 | Y-JSC-EJS | swe | — | Merged（ad4902b4） | #722 | #720 第 3 輪 push |
| 67 | Y-JSC-ISOLATE | swe | — | Done（9733aec1，qa 驗收 6 PASS，`docs/qa/Y-JSC-ISOLATE.md`） | #750 | YT-FIRST PASS、Y-JSC-EJS |
| 68 | TD-PR-QUEUE | py | — | Merged（6064d2d1） | #726 | — |
| 69 | TD-RELEASE-CONTINUOUS | py | — | Merged（709dbab5） | #727 | — |
| 70 | Y-UI-WATCH-PLAY | swe | — | Merged（6fae4156） | #730 | Y-UI-WATCH（PASS）、#724 FAIL 修好 |
| 71 | DEF-YT-SEEK-SABR | swe | — | Merged（d883aa65） | #733 | Y-JSC-EJS（FAIL 已修） |
| 72 | DEF-YT-AD-FORECAST | swe | — | Merged（1c61868a） | #734 | Y-JSC-EJS（FAIL 已修） |
| 73 | Y-ADS-PLAY-DSN | design（只有文件） | — | Merged（5238be8c） | #736 | — |
| 74 | TD-PR-QUEUE-RISK | py | — | Merged（10c5ba59） | #740 | TD-PR-QUEUE（PASS） |
| 44 | TD-AGENT-TAB-MACHINE | py | — | Cancelled（決定 194 補充 2，mxl、x1 不使用） | #671 | — |
| 33 | TD-CI-RELEASE-LINUX | py | — | 移到 `tasks/queue-home.md` 第 16 列（決定 194 補充 2） | #655 | #650、#648 PASS、#661 |
| 38 | TD-CI-REGRESS-INDEX-JOB | py | — | Merged（7a736333） | #654 | #652 合併 |
| 34 | X1-WIN-AUTOUPDATE | swe | — | Merged（f0afdef5） | #644 | — |
| 35 | TD-RELEASE-WIN-LEGACY | py | — | Merged（05696e41） | #647 | — |
| 36 | UX-SKIP-RECAP-NF | design | — | Merged（00b61331） | #649 | — |
| 37 | DEF-TEST-RELOGIN-WATCH | swe | — | Merged（2399f44f） | #653 | — |
| 39 | TD-ROLES-PLATFORM-MERGE | py | — | Merged（c9329faf） | #656 | — |
| 42 | TD-MERGE-GROUP | py | — | Merged（3c7ad86b） | #661 | — |
| 40 | TD-ORG-PATHS | py | — | Merged（d8ff05fc） | #659 | — |
| 41 | TD-MERGE-QUEUE | py | — | 移到 `tasks/queue-home.md` 第 17 列（決定 194 補充 2） | #666 | 移轉、ruleset |
| 45 | TD-ISSUE-NOTIFY-NONE | py | — | Cancelled（決定 194 補充，mxl 不做 GitHub 操作） | #670 | — |
| 43 | DEF-RELOGIN-POLL-RACE | swe | — | Merged（8051e2ab） | #668 | #658 PASS |
| 17 | UX-MERGED-MODE | design | — | Merged（6b7ff487），0.20.0 | #613 | — |
| 18 | UX-MERGED-HOME | design | — | Merged（2d9b193c） | #614 | #613、#612 |
| 19 | UX-MERGED-LIST | design | — | Merged（81cd26e9） | #615 | #613、#614 |
| 20 | UX-MERGED-PAGES | design | — | Merged（0b204379） | #616 | #613 |
| 21 | TD-TEST-TWTERMS-SPEED | swe | — | Merged（d68b28c7） | #617 | — |
| 22 | UX-SKIP-NF | swe | — | Merged（53810fce） | #619 | — |
| 23 | UX-RELOGIN-VISIBLE-R2 | design | — | Merged（63dc754e） | #565 | — |
2026-12-24 pm：本機 cargo 0/2、py 0/2 全空，沒有 ready。已請 lead 先寫 TD-PLAY-HISTORY 的技術段落（和 sa 的 REQ 並行）。
2026-12-24 lead 開 TD-PLAY-HISTORY issue #612，ready。
2026-12-24 pm 依決定 188 拆 UX-MERGED-MODE #613、HOME #614、LIST #615、PAGES #616（0.21.0），內文的行為與驗收已寫，Scope 等 lead 補。lead 補完 #613 後改 ready。
2026-12-24 lead 補 #613 技術段落，UX-MERGED-MODE ready。#614～#616 的 Scope 與假資料 lead 接著補。
2026-12-24 lead 補 #614～#616 技術段落（issue 留言）。前提都是 review PASS，不是合併；PASS 後改 ready。
2026-12-24 lead：TD-TEST-TWTERMS-SPEED #617（platform 回報的不穩定測試），ready，0.20.0。
2026-12-24 TD-NF-MANIFEST-LOG qa PASS。UX-SKIP-NF 的前提滿足，等 lead 寫技術段落、開 issue 後排進來。
2026-12-24 lead 開 UX-SKIP-NF #619，ready，0.20.0。
2026-12-24 pm：沒有 ready。PR #620（UX-MERGED-MODE）review PASS 後，PAGES 馬上 ready；#618（TD-PLAY-HISTORY）也 PASS 後 HOME ready。已請 platform 先審 #620、#618。
2026-12-24 UX-RELOGIN-VISIBLE qa FAIL，pm 判定 Redo，修正 R2 等 lead 的技術段落。
2026-12-24 lead：UX-RELOGIN-VISIBLE 開回原作者，ready。和 UX-MERGED-MODE（PR #620）都改 `src/browse_home.rs`，後合併的一方解衝突（決定 186）。
2026-12-24 pm（決定 189）：Windows 項目排在 UI 候補前面。派工順序：X1-WIN-PKG（24）→ UX-MERGED-*（17～20）。X1-WIN-INSTALL-DOC（25，py）在 #624 review PASS 後 ready。
2026-12-24 pm：py 名額新增 X1-WIN-DSN-FEAS 第 1 步（26，ready）與 X1-WIN-RELEASE-EXE（27，blocked）。派工順序：X1-WIN-DSN-FEAS（26）先於 UX-MERGED-*。
2026-12-24 pm：py 0/2，沒有 ready。X1-WIN-INSTALL-DOC（25）與 X1-WIN-RELEASE-EXE（27）都等 #624（PR #626）review PASS，PASS 後立即 ready。
2026-12-24 pm（決定 191）：py 名額的派工順序：X1-WIN-INSTALL-DOC（25）、X1-WIN-RELEASE-EXE（27）ready 時先派；之後 TD-CI-MERGE-FLOW（29）→ TD-CI-ARCH-BUILD（30）→ TD-REREVIEW-WARN（31）→ TD-CI-REGRESS-NOCDM（32）。cargo 名額照舊：Windows 項目先於 UX-MERGED-*。
2026-12-24 pm：#626 review PASS。py 的下 2 個：X1-WIN-RELEASE-EXE（27）→ X1-WIN-INSTALL-DOC（25），都從 `origin/X1-WIN-PKG` 開工；之後 TD-REREVIEW-WARN（31）→ TD-CI-REGRESS-NOCDM（32）。
2026-12-24 pm：py 只剩 1 個 ready（TD-CI-REGRESS-NOCDM #634），cargo 沒有 ready（UX-MERGED-* 等 #620，Windows 項目都要實機）。已請 lead 判斷能否把不需要 Windows 實機的項目（例如 X1-WIN-NF-AUDIO 的診斷 log）排本機，或補新任務。
2026-12-24 lead 補本機佇列（`wt/lead-build/local-queue-fill.md`）：X1-WIN-AUTOUPDATE #644（cargo，34，排在 UX-MERGED-* 前面）、TD-LINUX-PKG #645（py，28）ready。X1-WIN-NF-AUDIO 不移：win-lead 已在 home 做完，PR #643 審查中。py 順序：TD-LINUX-PKG（28）→ TD-CI-REGRESS-NOCDM（32）。
2026-12-24 pm：cargo 1/2 空出，沒有 ready。候選都缺前提：UX-MERGED-*（#620 重審）、X1-WIN-NF-SUBS（#643 合併與實機數量）、UX-SKIP-RECAP-NF（sa 的 REQ、lead 確認種類值）。已請 lead 補 cargo 任務，並請 sa 評估 UX-SKIP-RECAP-NF 的 REQ。
2026-12-24 pm：TD-RELEASE-WIN-LEGACY #647（35）排 py 第 1 個（lead，v0.19.0 promote 的前提）。UX-SKIP-RECAP-NF（36）等 sa 的 REQ，之後是 cargo 的下一個。
2026-12-24 pm：py 1/2 空出，沒有 ready。TD-CI-RELEASE-LINUX 的 rc 流程已請 lead 決定。
2026-12-24 lead：DEF-TEST-RELOGIN-WATCH #653（cargo，37）ready；TD-CI-REGRESS-INDEX-JOB #654（py，38）等 #652 合併。py 仍沒有 ready（TD-CI-RELEASE-LINUX 等 lead 定 rc 流程）。
2026-12-24 pm（決定 192 第 4 點，autoflow 第 4.5 節）：同一個主要檔案的項目不同時派。目前 `tools/release.py`：#650、#648 審查中，TD-CI-RELEASE-LINUX（#655）排在它們後面。`src/browse.rs` 系列：UX-SKIP-RECAP-NF（design-297）進行中，UX-MERGED-* 解開時要避開同一區。
2026-12-24 pm：cargo 1/2 空出，沒有 ready。UX-MERGED-HOME、LIST、PAGES 等 #620 重審：判定 FAIL（06:40）後作者 07:07 用說明回覆、沒有改程式，到現在沒有重審，已請 platform 先審 #620。也已請 lead 補 cargo 任務。
2026-12-24 lead（`wt/lead-build/slot-fill-2.md`）：cargo 這次不補，空 1 個到 #620 重審或 #643 合併（合併因 repo 移轉暫停）為止，不為填名額開新任務。py：移轉後 TD-ORG-PATHS（40）ready，TD-MERGE-QUEUE（41）等 lead 的技術段落。
2026-12-24 lead 決定 193：repo 移到 `omniplay-player/omniplay`，改用 merge queue。py 順序：TD-MERGE-GROUP（42）→ TD-ORG-PATHS（40）。#632 關閉。
2026-12-24 lead：本機負載高。py、文件、CI workflow 任務改排 home：TD-MERGE-GROUP、TD-ORG-PATHS、TD-CI-RELEASE-LINUX、TD-MERGE-QUEUE 移到 queue-home。已派的 swe-300（#656）、swe-301（#654）照舊做完。本機 py 名額不再補，cargo 照 lead 不補。
2026-12-24 #620 重審 PASS：cargo ready 2 個，HOME（18）→ PAGES（20）；LIST（19）等 HOME PASS。3 項都是 0.21.0，合併等 0.20.0 切線。`src/browse.rs` 的接線和 UX-SKIP-RECAP-NF（design-297）不同區。
2026-12-24 pm：UX-MERGED-MODE 移進 0.20.0（#651 X1-WIN-AUTOUPDATE 的開關在它的設定畫面）。HOME、LIST、PAGES 仍是 0.21.0，合併等 0.20.0 切線；從 `origin/UX-MERGED-MODE` 開工不變。
2026-12-24 pm：cargo 1/2 空出。照 lead（`wt/lead-build/slot-fill-2.md`）不為填名額開新任務。下一個是 UX-MERGED-LIST（#615），等 #665 review PASS 後從 UX-MERGED-HOME 分支開工；X1-WIN-NF-SUBS 等 #643（還沒有審查判定）；DEF-WIN-APPEND-QUOTA 等 #575。
2026-12-24 pm（autoflow 第 9 節第 4 點）：本機佇列沒有 ready 的跨平台任務可以移。UX-MERGED-LIST（blocked）移到 home。UX-MERGED-HOME 由 design-304 在本機修改中，不移。
2026-12-24 pm（決定 195）：加「主要檔案」欄。本機線 ready 0 項（名額 cargo 2、py 2），需要 Linux 的候補都要 lead 的技術段落；已請 lead 補。
2026-12-24 pm（lead `local-fill-195.md`）：本機線 ready 1 項（46 DEF-HOME-UPDATEPAGE-2，cargo）。47、48 是跨平台，同改 `src/browse.rs`，排在 home 線的 UX-MERGED-LIST 之後。DOC-0200-USAGE 留在 home 線（ready）；本機 py 名額空時可以依第 9 節第 6 點拿。
2026-12-24 pm（lead `local-fill-195b.md`）：UX-MERGED-LIST 改回本機線。cargo 2 個：DEF-HOME-UPDATEPAGE-2（進行中）與 UX-MERGED-LIST（ready）。`src/browse.rs` 只給本機線，依序 19 → 47 → 48。本機 py 名額沒有本機專屬任務，空著（lead：不為填名額開任務）。
2026-12-24 pm：本機線 cargo 0/2、py 0/2，沒有 ready。Linux 專屬只有 DEF-HOME-UPDATEPAGE-2（PR #682）。跨平台的 ready 都已由 home 開工（#679、#675、#681、#683）；#677 等 #684 PASS。照 lead `local-fill-195b.md` 不為填名額開任務，已請 lead 判斷。
2026-12-24 本機線暫時空，lead 同意：Linux 專屬已做完，跨平台都在 home 開工，本機 load 高，資源留給 qa 實測與 platform。#684 PASS 後 #677 接本機；DEF-HOME-UPDATEPAGE-2 合併後 qa 實測；新的 Linux 需求（qa 報告、使用者回報、REQ）進來再排。
2026-12-25 pm（lead 決定 197，`yt-start.md` 第 1、2 節）：YouTube 7 項排本機線第 52～58 列。ready 2 項：Y-LOGIN #698（cargo，先派）、UX-MOCKUP-YT #699（決定 198 專用 designer tab，不佔 cargo）。Y-PLAY、Y-ADS-PLAY 需 lead；Y-CATALOG、Y-UI 等 sa 的 REQ。
2026-12-25 pm：sa 寫 Y-CATALOG 的 REQ-YT-040～047（c3d25540）。第 54 列改成等 Y-LOGIN 合併與 lead 確認 6 處預設。
2026-12-25 pm：Y-CATALOG REQ 定案（7d883eef），開 issue #700。Y-LOGIN 合併後 ready；Y-PLAY 和 Y-CATALOG 同改 `src/youtube_bg.rs`，先 ready 的先派，另一個等它 PASS 後從它的分支開工。
2026-12-25 pm（lead `y-play-tech.md`）：Y-PLAY 拆成 Y-PLAY #702（第 53 列，等 Y-LOGIN 合併）與 Y-PLAY-SABR #703（第 59 列，ready）。`--user-agent` 模式歸 Y-PLAY，Y-CATALOG 不改 `src/youtube_bg.rs`。#696 PASS，第 48 列 DEF-SEARCH-RELOGIN-MSG ready（基底 `origin/DEF-CARD-RELOGIN`）。本機 cargo ready 2 項：48、59。
2026-12-25 pm（`platform-to-merge-9.md`）：#705、#706 PASS，都等 0.20.0 切線合併。依決定 186 解開：Y-PLAY #702、Y-CATALOG #700 從 `origin/Y-LOGIN`，DEF-CARD-RELOGIN-LATE #704 從 `origin/DEF-SEARCH-RELOGIN-MSG`。本機 cargo 1 個空：順序 53 → 60 → 54。
2026-12-25 pm（lead `wt/lead-build/yt-catalog-708-lead.md`）：Y-CATALOG #700 可以派，已派 swe-339。新增第 61 列 Y-PLAY-WIRE #709（等 #707、#708 合併與 U2）。T 觀察加第 84 項。
2026-12-25 pm：#710 PASS。本機 cargo 0/2：Y-PLAY-SABR #707、Y-CATALOG #711 審查中，Y-PLAY-WIRE #709 等 #707、#708 合併與 U2。本機沒有 ready 的 cargo 項目；py 只有 UX-MOCKUP-YT #699（ready，未派）。
2026-12-25 pm：補正上一行。UX-WINDOW-STATE #688（第 50 列）的前提已滿足，ready，基底 `origin/DEF-CARD-RELOGIN-LATE`。本機 cargo ready 1 項。
2026-12-25 pm（lead `yt-next-steps.md` 第 1 節）：#707 PASS，Y-PLAY-WIRE #709 ready（基底 origin/Y-PLAY 加 merge origin/Y-PLAY-SABR）。UX-WINDOW-STATE 派 swe-340。本機 cargo 1/2，ready 1 項（第 61 列）。
2026-12-25 pm：#711 PASS。本機 cargo 的 Linux 專屬 ready 0 項。等切線合併的 Y 系列：#705 → #708、#711；#707；#713 審查中。
2026-12-25 pm（決定 199）：Y-UI 改成 V2 格狀與獨立分頁，另拆 Y-UI-WATCH（第 62 列）與 Y-CATALOG-NEXT（第 63 列）。3 項都等 sa 的 REQ；Y-CATALOG-NEXT 另等 lead 的技術段落。
2026-12-25 pm（lead `wt/lead-build/y-catalog-next-tech.md`）：Y-CATALOG-NEXT #714 ready（本機 cargo，基底 origin/Y-CATALOG）。Y-UI-WATCH 的開工分支規則記在第 62 列。
2026-12-25 pm（sa REQ（c830741c，`multi-service.md` 第 12.6 節））：Y-UI 060～065、Y-UI-WATCH 066～070、Y-CATALOG-NEXT 071、072。lead 確認完（bd07cb05）。Y-UI #715 ready（design，基底 origin/Y-CATALOG）。Y-CATALOG-NEXT 派 swe-342。061 的「稍後觀看」「紀錄」第 1 版不做（pm）。
2026-12-25 pm（lead `wt/lead-build/r716.md`）：新增第 64 列 Y-CLIENT-INFO #717。規則補充：`src/browse.rs` 的任務，開工分支要含當時鏈的最後 1 個分支（現在是 `origin/UX-WINDOW-STATE`，Y-UI 合併它之後是 `origin/Y-UI`）。派 Y-UI 時漏查，是 pm 的疏失。
2026-12-25 pm：示意稿 PR 只有文件，切線前可以合併（`docs/releases/next.md`）。示意稿的選擇結果檔一律隨 PR 進 `docs/design/confirmations/`。
2026-12-25 pm：#716 PASS，#718 審查中。#718 PASS 後：Y-UI-WATCH（第 62 列，開工分支要含 `src/browse.rs` 鏈的最後，現在是 `origin/Y-UI`）與 Y-CLIENT-INFO（第 64 列，等 lead 確認開工分支）都可以派。
2026-12-25 pm（lead `def-ytbg-bindings.md`）：第 65 列 DEF-YTBG-BINDINGS #719 急，本機 cargo 下一個先派它。Y-CLIENT-INFO 改成也等它 PASS（同改 `src/bin/omniplay-ytbg/main.rs`）。YT-OBS（T1～T6、第 82～85 項）lead 已交 qa。
2026-12-25 pm：#718 PASS。Y-UI-WATCH #721 ready（design，本機 cargo）。Y-CLIENT-INFO 只剩等 #720 PASS 與 lead 確認開工分支。
2026-12-25 pm（決定 200）：第 66 列 Y-JSC-EJS #722（急，需 lead，技術段落已寫）。#720 push 第 3 輪第 1～4 點後就派，排在所有本機 cargo 之前。
2026-12-25 pm（決定 201）：第 67 列 Y-JSC-ISOLATE（需 lead），YT-FIRST 播出後才排。Y-UI-WATCH PR #723 審查中。
2026-12-25 pm：#720 PASS，#724 審查中。Y-CLIENT-INFO #717 ready（本機 cargo，worktree 從 origin/DEF-YTBG-BINDINGS 建，再 merge origin/Y-CATALOG-NEXT）。
2026-12-25 pm（lead 決定 203（e37d2e5c）、202）：review PASS 就合併，不再等切線；本檔各列的「等切線」「等 0.20.0 切線」都改讀成「PASS 就照相依順序合併」。新增第 68 列 TD-PR-QUEUE #726、第 69 列 TD-RELEASE-CONTINUOUS #727（py，急，排最前面）、第 70 列 Y-UI-WATCH-PLAY（等 lead）。
2026-12-25 pm：第 70 列 Y-UI-WATCH-PLAY 收到 lead 技術段落（`wt/lead-build/y-ui-watch-play.md`），改派 swe，開 #730。#724 的 FAIL 修好後改 ready。
2026-12-25 pm：第 70 列 Y-UI-WATCH-PLAY #730 改 ready（#724 FAIL 已修，head 3a6d2691，coordinator 通知）。
2026-12-25 pm：第 70 列 Y-UI-WATCH-PLAY #730 派 swe-350（pm 確認 worktree 含 origin/Y-UI-WATCH 與 origin/Y-JSC-EJS）。
2026-12-25 pm：新增第 71 列 DEF-YT-SEEK-SABR #733（lead `def-yt-seek-sabr.md`，急，YouTube 第 1 版最後 1 個問題），本機 cargo 排最前面。
2026-12-25 pm：第 71 列 DEF-YT-SEEK-SABR #733 派 swe-351（pm 確認 worktree 含 origin/Y-JSC-EJS）。
2026-12-25 pm（lead 決定 204，c63cb073，`y-ads-play.md`）：新增第 72 列 DEF-YT-AD-FORECAST #734（急）、第 73 列 Y-ADS-PLAY-DSN #736（design 只有文件）。第 55 列 Y-ADS-PLAY 開 #737，等第 71、72、73 列。
2026-12-25 pm：第 72 列 DEF-YT-AD-FORECAST #734 派 swe-352（pm 確認 worktree 含 origin/Y-JSC-EJS）。
2026-12-25 pm：第 73 列 Y-ADS-PLAY-DSN #736 派 design-353。新增第 74 列 TD-PR-QUEUE-RISK #740（lead `pr-queue-risk.md`，PR #728 review 備註，py，不急）。
2026-12-25 pm（platform-to-merge-23）：#728 PASS，第 74 列 TD-PR-QUEUE-RISK #740 改 ready。#724 第 2 次 FAIL（只差內文）、#729 FAIL，都退回作者。
2026-12-25 pm：第 74 列 TD-PR-QUEUE-RISK #740 派 swe-354（pm 確認 worktree 含 origin/TD-PR-QUEUE）。
2026-12-25 pm：#724 PASS（head 3a6d2691）。第 70、71、72 列已經從這個 head 開工，pm 確認 3 個 worktree 都含它，作者不用再 merge。
2026-12-25 pm：第 20 列 UX-MERGED-PAGES #667 和 main 衝突，platform-merge 退回作者（main 已合併 #684、#696、#706、#710、#712，都改 `src/browse.rs`）。
2026-12-25 pm：第 71 列 DEF-YT-SEEK-SABR PR #738 FAIL，退回 swe-351，根因等 qa 的 log。Y-ADS-PLAY（第 55 列）照舊等本列 PASS。
2026-12-25 pm（platform-to-merge-24）：#724 第 3 次審查 PASS（head 3a6d2691），合併後 qa 做 YT-FIRST。
2026-12-25 pm（lead）：#741 Y-ADS-PLAY-DSN PASS 可以合併；設計文件的廣告文字由 Y-ADS-PLAY 同 PR 補改（#737 已留言）。#743 TD-PR-QUEUE-RISK PASS，排在 #728 之後合併。
2026-12-25 pm（platform-to-merge-25）：#729 TD-RELEASE-CONTINUOUS 第 2 次 PASS。#738 DEF-YT-SEEK-SABR 已收到 lead 的根因與修法，swe-351 修正中。
2026-12-25 pm（platform-to-merge-26）：#742、#741、#743 PASS。#741 第 7 節第 1 點 pm 定案：「（廣告後開始）」只加在播放頁的標題（REQ-YT-070），控制列不寫。#735 衝突退回 swe-350。Y-ADS-PLAY 只差 #738。
2026-12-25 pm（platform-to-merge-27）：#667 UX-MERGED-PAGES 重審 PASS；#738 第 2 次審查中。
2026-12-25 pm：本機線第 16、18～20、47、48、50、52～54、58、60、63、68、69、73、74 列改 Merged（main 已合併）。第 56 列 Y-SUBS 等 lead 定主要檔案。本機線目前沒有 ready 項目，已請 lead 補任務。
2026-12-25 pm（lead 決定 205）：新增第 75 列 TD-AUTOFLOW-WATCHDOG #745，排本機最前面。
2026-12-25 pm：#707、#735、#742 PASS 交 platform-merge。#725 退回 swe-347 合併 main。
2026-12-25 pm（lead `y-subs-lead.md` 第 2 節）：Y-SUBS 開 #746，ready。home 第 9、27、13 列改排本機第 76、77、78 列（X1-WIN-NF-SUBS 開 #747）。本機 ready：第 56、76、78 列，加上進行中的第 75 列。第 28 列 TD-LINUX-PKG 照 lead `release-prs-205.md` 改寫。
2026-12-25 pm（lead）：home 恢復，第 76、77、78 列移回 queue-home 第 9、27、13 列，沒有在本機派出。
2026-12-25 pm（lead `y-jsc-isolate.md`）：第 67 列 Y-JSC-ISOLATE 開 #750，ready。第 59 列 Y-PLAY-SABR 已合併。
2026-12-25 pm（lead 急）：home 全部暫停。只靠 CI 驗收的項目改排本機：第 76～78 列恢復（#625、#732、#747），新增第 79 列（#681 的修正）、第 80 列（#739）。實機驗收留在 home 恢復後。
2026-12-25 pm（lead 判斷）：新增第 81 列（#643 合併 main）、第 82 列（#697 CI 修正）。第 76 列 #625 改等 #643 合併。本機 ready：第 78、79、81、82 列。
2026-12-25 pm：第 79 列不用派（#681 head a3625e59 已修）。coordinator 空出 cargo 名額依序派第 81、82、78 列。
2026-12-25 pm（lead 決定 206）：新增第 83 列 TD-LINUX-DESKTOP #752，等 #648 合併。
2026-12-25 pm（lead）：#754 PASS 後保留不合併，等 home 恢復後 win-lead 用租約實機驗收。
2026-12-25 pm：第 61、62、65、66、70、72 列已合併。#648 PASS（lead），合併後第 83 列改 ready。Y-ADS-PLAY 只差 #738。
2026-12-25 pm（lead 急）：新增第 84 列 DEF-WATCHDOG-HERDR-SOCK #755，排本機 py 最前面。第 75、71 列已合併；第 55 列 Y-ADS-PLAY 改 ready（從 origin/main）。
2026-12-25 pm（lead `y-ads-play-2.md`）：Y-ADS-PLAY 拆 3 部分。新增第 85 列 2a #758（ready，resume swe-363）、第 86 列 2b #759（等 2a PASS）。
2026-12-25 pm（lead 急）：新增第 87 列 DEF-MAIN-WIN-CLIPPY #760，排最前面，用 py 名額。
2026-12-25 pm：Y-JSC-ISOLATE Done（qa 驗收 6 PASS）。#643、#697、#648、#681 已合併。第 76、80、83 列改 ready。
2026-12-25 pm（lead）：第 76 列 #625 Scope 加 `mfdash.rs`、`mfplay.rs`，高風險；PASS 後保留，等 home 實測再合併。
2026-12-25 pm（lead `r765.md`）：第 86 列 2b 加 2 項（選片畫面的廣告階段、片中 ad_break），開工前提加 qa phase 觀察。
2026-12-25 pm：#754 review PASS，保留不合併，等 home 實機驗收。
2026-12-25 pm（lead `td-merge-hold.md`）：新增第 88 列 TD-MERGE-HOLD #766。第 56、80、83、84、87 列與 Y-ADS-PLAY 第 1 部分已合併。#754、#764 加 `merge:hold`。
2026-12-25 pm：2a（#765）已合併。qa phase 觀察碰到 backoff，第 86 列 2b 等 lead 決定。
2026-12-25 pm（lead `def-yt-ads-sabr-ctx.md`）：新增第 89 列 DEF-YT-ADS-SABR-CTX #768，排在 2b 之前。2b 維持 blocked。
2026-12-25 pm（lead `td-closed-agents-local.md`）：新增第 90 列 TD-CLOSED-AGENTS-LOCAL #770。
2026-12-25 pm（lead 急）：新增第 91 列 DEF-RELEASE-GH-R #772，本機 py 最前面，v0.20.0 等它。platform-merge 送「出版開始」到「出版完成」之間，pm 不在主 tree commit。
2026-12-25 pm（lead `def-flaky-yt-tests.md`）：新增第 92 列 DEF-FLAKY-YT-TESTS #774。
2026-12-25 pm（lead `yt-fill-local.md`）：新增第 93、94 列（ready）與第 95～99 列（等 REQ）。Y-CLIENT-INFO 已合併。
2026-12-25 pm（使用者決定，lead 轉達）：home 暫停期間本機線以 Linux YouTube 為主，空出的名額先給 YouTube。表頭的順序（加 lead `yt-fill-local.md` 第 3 節）：第 94、93 列 → 2b 鏈（第 89、86 列）→ 第 95、96 列 → 其他 YouTube（第 92、97～99 列）→ 出版與工具（第 91、90 列）→ Windows 跨平台（第 76、77、78 列）。YouTube 的順序：#769 合併 → qa 重跑 3 部影片 → 2b（#759）。
2026-12-25 pm（sa 06ec0ca2）：REQ-YT-090～094 已寫。開 #780（Y-FORMATS）、#781（DEF-YT-RELOGIN）、#782（Y-QUALITY-MENU），都等 lead。第 98、99 列等 qa 觀察。
2026-12-25 pm（lead 決定 207）：新增第 100 列 DEF-RELEASE-YTBG #783、第 101 列 DEF-YT-HOME-EMPTY #784，排最前面。第 95 列 Y-FORMATS 改 ready；第 96 列等 #784 PASS；第 97 列等 #780 合併。
2026-12-25 pm：新增第 102 列 UX-MOCKUP-LOGIN #786（lead `ux-mockup-login.md`）。第 95 列 Y-FORMATS 派 swe-377。
2026-12-25 pm（lead `def-flaky-dsn-wait.md`）：新增第 103 列 DEF-FLAKY-DSN-WAIT #787。
2026-12-25 pm（決定 208，lead `login-profile.md`）：登入改用專用瀏覽器設定檔，新增第 104～108 列，等 sa 的 REQ 後開 issue。Windows 的 Edge 實測等 home 恢復。
2026-12-25 pm：#778 review 的 2 項不擋合成第 109 列 TD-PATROL-FOLLOWUP #789（pm 決定：refill-local 分開算 cargo 2、py 2）。
2026-12-25 pm（lead `def-patrol-login-re.md`）：新增第 110 列 DEF-PATROL-LOGIN-RE #791。同改 `patrol.py` 的順序：#778 → 第 110 列 → 第 109 列。
2026-12-25 pm：REQ-MSV-080～087 已寫（46059939），lead 確認。backlog 的 REQ 欄已填。TD-LOGIN-BROWSER 等 sa 補 2 句後開 issue。
2026-12-25 pm：REQ-MSV-080～087 定案（96f473e7）。第 104 列 TD-LOGIN-BROWSER 開 #792，ready。第 110 列派 swe-379。
2026-12-25 pm（lead `yt-fill-obs-lead.md`、`yt-094-093-lead.md`，sa 3bdd3402、2b49365c）：第 98 列開 #797，第 99 列開 #798。第 86 列 2b 改在第 98 列合併後開工（同改 `youtube_open.rs`）。#781 留言 lead 的 094 決定：`loggedOut=true` 且 `status` 是 `OK` 時照播，顯示登入失效列。
2026-12-25 pm（lead `r796.md` 第 1 點）：第 107 列 DSN-LOGIN-PROFILE 範圍加 1 項：第 1 次用新目錄時刪除舊的 `~/.cache/omniplay/login-chrome/`，log 寫 `removed old profile`。#796 不搬也不刪舊目錄。
2026-12-25 pm（lead `td-av1-nits.md`）：新增第 111 列 TD-AV1-NITS #799（低優先，排在最後）。
2026-12-25 pm：第 109 列 TD-PATROL-FOLLOWUP #789 改成 ready（第 110 列已合併 c27177a9），派 swe-382（py）。v0.20.1 出版期間沒有 commit，出版完成後補。
2026-12-25 pm：#790 合併（caabc9d9），第 96 列 DEF-YT-RELOGIN ready，從 `origin/main` 開工。第 99 列只剩等第 96 列 PASS。
2026-12-25 pm（qa #759）：用 `OMNIPLAY_YT_ADS=1` 重跑 3 部：context 帶回後服務開始送分段，但分段沒有進軌，廣告階段失敗後程式沒有結束（結束碼 124）。第 86 列 2b 維持 blocked，等 lead 判斷。
2026-12-25 pm（lead `def-yt-ads-route.md`）：新增第 112 列 DEF-YT-ADS-ROUTE #801（高優先），放在最前面。DEF-YT-ADS-SABR-CTX 判 Done（lead），驗收第 2 點的結束碼移到本列第 1 部分。第 86 列 2b 等本列合併與 qa 重跑。第 96 列派 swe-383。
2026-12-25 pm（lead `def-yt-search-hidden.md`，使用者回報）：新增第 113 列 DEF-YT-SEARCH-HIDDEN #802（design，急件），放在最前面。修好後出 v0.20.2。changelog v0.20.1 的已知問題加這項。
2026-12-25 pm（lead）：第 113 列 #802 急件優先，暫停第 96 列 #781（同改 `browse_youtube.rs`），名額給 #802。第 112 列 #801 照常做。
2026-12-25 pm（lead 決定 209，`y-anon.md`）：新增第 114 列 Y-ANON #803，排在第 96 列之後。#781 恢復時驗收照決定 209 第 3 點改。第 113 列派 design-385。
2026-12-25 pm（lead `def-yt-catalog-auth.md`）：新增第 115 列 DEF-YT-CATALOG-AUTH #804（急件），放在最前面。PR #800 審查的不擋項目登錄第 116 列 DOC-HOOKS-REFILL #805（py，只改文件）。
2026-12-25 pm（lead `y-ads-obs2.md`，#806 第 3 部分的結論不清楚）：新增第 117 列 TD-SABR-REQ-FIELDS #807（py）與第 118 列 Y-ADS-OBS2（qa，第 117 列合併後）。不照 `SsapPlaybackInfo` 直接實驗。第 86 列 2b 等觀察結果。v0.20.1 出版期間開的 issue，出版完成後才 commit。
2026-12-25 pm（lead 選 a，PR #809）：新增第 119 列 TD-YT-REQ-UNIFY #810，排在第 114 列之後。
2026-12-25 pm（lead 決定 211，`def-release-arch.md`）：v0.20.1 出版驗收 FAIL（libav 62）。新增第 120 列 DEF-RELEASE-ARCH #811（py，高優先），放在最前面。v0.20.1 不重出，qa 用 83482e46 的 CI arch artifact 實播驗收。首頁 cards=0 由 #804、#810、#803 處理。
2026-12-25 pm：#794 Y-FORMATS 合併（a38804f7）。第 98 列 #797、第 111 列 #799 ready。第 97 列 #782 改等 #806 合併（同改 `youtube_media.rs`）。v0.20.1 出版驗收 PASS（qa 347bef2f，CI arch artifact）。
2026-12-25 pm：#800（25b45e6a）、#809（90442f70）合併。第 116 列 #805 ready（py）。py 名額空 2 個，ready 只有這 1 項，沒有其他 py 任務可以補。
2026-12-25 pm（qa #804）：DEF-YT-CATALOG-AUTH 判 Done。4 個值都是未登入，照驗收第 4 點是 cookie 失效，交 lead 處理重新登入。
2026-12-25 pm（lead，#796 合併 f127d46c，REQ-MSV-081～087 已定）：第 106 列 Y-LOGIN-BROWSER #816 急件，移到最前面（#804 判定 cookie 失效，這是根本修正）。第 105 列 #817、第 107 列 #818、第 108 列 #819 ready。cargo 名額空出來依序派 106 → 105 → 107，design 派 108。v0.20.2 不為 #809 單獨出。
2026-12-25 pm（lead）：第 113 列 #802 改 blocked，等 qa 重現與使用者回報，名額已還。空出的 cargo 名額先派第 106 列 #816。第 96 列 #781 是否現在恢復，已問 lead。
2026-12-25 pm（lead）：第 96 列 #781 現在恢復，不等 #802（#802 沒有改 `browse_youtube.rs` 的 commit）。順序：第 106 列 #816（已派 swe-392）→ 第 96 列 #781 → 第 114 列 #803，3 列移到最前面。
2026-12-25 pm：第 105 列 #817 派 swe-393（coordinator 在 #781 恢復的通知前派出）。cargo 名額是 #816、#817。下一個 cargo 名額是第 96 列 #781，再來第 114 列 #803，第 107 列 #818 排在後面。
2026-12-25 pm（coordinator #817）：swe-393 開工前停止，沒有 commit。第 105 列回到 ready。順序照 lead：第 106 列 → 第 96 列 → 第 114 列 → 第 107 列 → 第 105 列。第 114 列等第 96 列合併，期間的名額依序給第 107、105 列。
2026-12-25 pm：#806（8e8ab2be）、#808（68ea5bb3）、#812（ab76983b）合併。第 118 列 Y-ADS-OBS2 交 qa，第 97 列 #782 ready。changelog v0.20.2 已寫。
2026-12-25 pm：第 96 列 #781 接續後已開 PR，審查中。第 107 列 #818 派 swe-394。v0.20.2 出版期間的修改，出版完成後才 commit。
2026-12-25 pm（lead `py-fill.md`）：新增 py 第 121 列 DEF-PATROL-TEST #822、第 122 列 TD-FMT-CLEANUP #824（ready），第 123 列 DOC-YT-LOGIN-USAGE #823（等 #820 合併）。
2026-12-25 pm：第 121 列 #822 關閉（已由 4efd584b 修好）。第 122 列 #824 派 swe-397。
2026-12-25 pm（lead `def-yt-search-ime.md`）：第 113 列 #802 判 Done，新增第 124 列 DEF-YT-SEARCH-IME #825（急件，design），放在最前面。
2026-12-25 pm（lead `r827.md`）：新增第 125 列 DSN-LOGIN-REFRESH #828（#818 做法第 3 點移出）。第 123 列 #823 範圍加 Disney+ 段的 `login-chrome`，前提加 #827 合併。
2026-12-25 pm（qa）：第 118 列 Y-ADS-OBS2 完成，判 Done。結果交 lead 決定 2b 的做法。
2026-12-25 pm（lead 決定 212，`y-ads-req.md`）：新增第 126 列 Y-ADS-REQ #829（高優先）。第 86 列 2b 前提改成第 126 列合併與 qa 重跑。
2026-12-25 pm（lead）：第 126 列 #829 例外，可以和第 97 列 #782 同時改 `youtube_media.rs`，改成 ready，有名額就派。
2026-12-25 pm：清理已結束的列：第 100、110、102、94、93、89、92、103、90 列改成 Merged 或 Done。第 86 列的狀態改寫成目前的前提。
2026-12-25 pm（lead `pm-834-td.md`）：新增第 127 列 TD-LOGIN-LASTOK #835（低優先）。
2026-12-25 pm（lead `def-patrol-pane-gone.md`）：新增第 128 列 DEF-PATROL-PANE-GONE #837（py，ready）。
2026-12-25 pm：#820（a3401fda）、#813（c855f64e）、#827（9492d543）、TD-AV1-NITS（fce0b5ff）、#805（f9faedf1）、#824（6464954d）合併。cargo 補第 96 列 #781（`--resume` swe-383，補 3 項）。py 補第 123 列 #823。
2026-12-25 pm（qa）：v0.20.2 出版驗收 PASS（Arch 實播、Ubuntu 容器檢查）。DEF-RELEASE-ARCH 判 Done。
2026-12-25 pm（qa #780）：Y-FORMATS 判 Done。提高預設畫質上限與否交 lead。
2026-12-25 pm：#831 Y-ADS-REQ（856b8809）、#830 Y-QUALITY-MENU 的 swe 部分（a4cb21c4）合併。第 96 列改成審查中。cargo、py 都沒有 ready 的項目。
2026-12-25 pm：lead 決定名額先空著，不另開任務（pm-idle-slots.md）。#821 PASS 後第 99 列 #798 改成 ready，從 `origin/DEF-YT-RELOGIN` 開工。
2026-12-25 pm：qa 重跑 #759（a4cb21c4）沒有收到廣告分段，結束碼 1。第 86 列等 lead 判斷。
2026-12-25 pm（lead `y-ads-obs3.md`）：2b 不開工。新增第 129 列 TD-SABR-REQ-FIELDS2 #840（py，ready）與第 130 列 Y-ADS-OBS3（qa，第 129 列合併後）。V9Z1TM9x560 沒有片頭廣告，不當樣本。
2026-12-25 pm：第 129 列 #840 派 swe-404（py）。
2026-12-25 pm：#833 NF-LOGIN-BROWSER 合併（4fbeeb8d）。第 125 列 #828 改成 ready。
2026-12-25 pm：第 125 列 #828 派 swe-405（cargo）。
2026-12-25 pm：#821 DEF-YT-RELOGIN（da5633fa）、#834 UX-ACCOUNT-HUB（5a22a33e）、#838（45520291）、#839（7468ddca）合併。第 114 列 Y-ANON #803 改成 ready。第 99、127 列和它同檔，等它 PASS。py 沒有 ready 的項目。
2026-12-25 pm：第 114 列 #803 派 swe-406。lead `pm-835-split.md`：第 127 列 #835 範圍改成 Netflix 與 Disney+，改成 ready；YouTube 部分另開第 131 列 TD-LOGIN-LASTOK-YT #843。#798 不並行。
2026-12-25 pm：第 127 列 #835 派 swe-407（cargo）。
2026-12-25 pm：#841 TD-SABR-REQ-FIELDS2（1770623e）合併。第 130 列 Y-ADS-OBS3 完成（0e3ece8c），判 Done，結果交 lead 寫修正任務。
2026-12-25 pm（lead 決定 213，`y-ads-req2.md`）：新增第 132 列 Y-ADS-REQ2 #846（cargo，ready）、第 133 列 TD-SABR-REQ-FIELDS3 #847（py，ready）、第 134 列 Y-ADS-OBS4（qa，第 133 列合併後）。lead 的任務 1 拆成 py 工具（第 133 列）與 qa 觀察（第 134 列）。#842 DSN-LOGIN-REFRESH 合併（00617be5）。#844、#845 審查中。
2026-12-25 pm：第 132 列 #846 派 swe-408（cargo）。
2026-12-25 pm：第 133 列 #847 派 swe-409（py）。
2026-12-25 pm（qa 676eff2e）：第 125 列 DSN-LOGIN-REFRESH qa PASS，判 Done。
2026-12-25 pm（platform-merge face570d）：#832 DEF-YT-SEARCH-IME 合併（c9e0755a），等 lead 判定。TD-LINUX-PKG 驗收 3 已確認，判 Done。
2026-12-25 pm（platform `platform-844-pm.md`）：PR #844 Y-ANON PASS。第 99 列 #798 改成 ready，從 `origin/Y-ANON` 開工。review 建議的後續開成第 135 列 TD-YT-PLAY-DEAD #850（需 lead）。
2026-12-25 pm：第 99 列 #798 派 swe-410（cargo，基底 origin/Y-ANON）。
2026-12-25 pm（lead）：第 135 列 #850 技術段落已確認，第 99 列 PASS 後 ready。第 132 列 PR #849 退回補 f18、f19 的接線。
2026-12-25 pm（platform-merge）：#844 Y-ANON（5624ef82）、#845 TD-LOGIN-LASTOK（1c9165d1）、#848 TD-SABR-REQ-FIELDS3（b09481f3）合併。第 131 列 #843 改成 ready，基底 origin/main，加 Mutex 的 nit。第 134 列 Y-ADS-OBS4 交 qa。
2026-12-25 pm：第 131 列 #843 派 swe-411（cargo）。
2026-12-25 pm（qa 6687b80a）：第 134 列 Y-ADS-OBS4 完成，判 Done。結果交 lead 決定第 132 列 #846 的 f38。9337 已歸還。
2026-12-25 pm：補單檢查：cargo、py 都沒有 ready 的項目。第 119 列 #810、第 135 列 #850 和第 99 列 #798（PR #851 退回 swe-410）同改 `youtube_play.rs`，等它 PASS。第 76、77 列等 #625。已問 lead。
2026-12-25 pm（lead `pm-obs5-810.md`，決定 214）：PR #849 不加 f38。新增第 136 列 Y-ADS-OBS5（qa，ready）。第 119 列 #810 改成 ready，和 #798 並行。py 沒有任務。
2026-12-25 pm：第 119 列 #810 派 swe-412（cargo）。
2026-12-25 pm（lead #850 留言）：第 135 列補 1 項：續播時位置未到開始位置前不送 watchtime。PR #851 照現在的範圍審查。
2026-12-25 pm（qa 6b5d8c2d）：第 136 列 Y-ADS-OBS5 完成，判 Done。結果交 lead 寫 Y-ADS-REQ3 的技術段落。9337 已歸還。
2026-12-25 pm（platform-merge）：#849 Y-ADS-REQ2（525751ca）、#852 TD-LOGIN-LASTOK-YT（61c52c21）合併。Y-ADS-REQ2 交 qa 驗收。
2026-12-25 pm（lead 決定 215，`y-ads-req3.md`）：新增第 137 列 Y-ADS-REQ3 #854（cargo，ready，高優先）。第 86 列 2b 等它的 qa 結果。
2026-12-25 pm：第 137 列 #854 派 swe-413（cargo）。
2026-12-25 pm：補單檢查：cargo、py 都沒有 ready 的項目。第 99 列 PR #851、第 119 列 PR #853 審查中。第 135 列 #850 等 #851 PASS。lead 先前決定不另補任務（`pm-idle-slots.md`、`pm-obs5-810.md`）。
2026-12-25 pm（qa 0b07d7b1）：第 114 列 Y-ANON qa FAIL 2 項，判 Redo。做法交 lead。
2026-12-25 pm（lead `y-anon-redo.md`）：第 114 列 Y-ANON Redo 改成 ready（2 項修正合成 1 個）。新增第 138 列 Y-ANON-OBS（qa）與第 139 列 DEF-NF-NO-LOGIN-EXIT #856（cargo）。3 項可以同時做。
2026-12-25 pm：第 139 列 #856 派 swe-414（cargo）。
2026-12-25 pm（platform-merge）：#853 TD-YT-REQ-UNIFY 合併（4aca5b66）。
2026-12-25 pm：第 114 列 Y-ANON Redo 由 swe-406 用 `--resume` 接續。
2026-12-25 pm（qa 1e81ed8b）：第 138 列 Y-ANON-OBS 完成，判 Done。結果交 lead。9338 已歸還。
2026-12-25 pm（lead `y-anon-obs-lead.md`）：第 114 列 Y-ANON Redo 加第 3 點：播放後首頁是提示時重讀 1 次。REQ-YT-095 的首頁驗收交 sa。
2026-12-25 pm（qa e0e1d10e）：第 132 列 Y-ADS-REQ2 qa FAIL，判 Redo，做法交 lead。lead 補充：Y-ANON Redo 的重讀首頁維持 `browse` 請求。
2026-12-25 pm（sa 9e13fff3）：REQ-YT-095 的首頁驗收已照 lead 判斷改好，第 114 列 Y-ANON Redo 的驗收照新版。#846 重新開啟（Redo）。
2026-12-25 pm（lead）：第 132 列 Y-ADS-REQ2 的 Redo 併進第 137 列 #854，不另開工。
2026-12-25 pm（qa #804 驗收 5）：真實 cookie 的 browse，首頁 cards=18、訂閱 cards=95、播放清單 200（之前 401），沒有背景更新。v0.20.2 的已知問題「播放清單 401」在 0.20.3 拿掉。
2026-12-25 pm（lead `y-progressive-load.md`、`pm-784-followup.md`）：新增第 140 列 TD-YT-LOAD-TIME #859（等第 114 列 PASS）。Y-PROGRESSIVE-LOAD 與 Y-SHORTS-SHELF 只登 backlog（Pending）。#784 的播放清單已解決，不開後續任務。
2026-12-25 pm（lead）：第 140 列 #859 改成 ready，從 origin/main 和 Y-ANON Redo 並行。
2026-12-25 pm：第 140 列 #859 派 swe-415（cargo）。
2026-12-25 pm：TD-LOGIN-LASTOK 與 -YT qa PASS（dba043b7），判 Done。Y-PROGRESSIVE-LOAD 分 2 個 design 任務：第 141 列 GRID #860、第 142 列 WATCH #861，#859 開 PR 後 ready。REQ 定案（sa d4b73ef1、97073a59）。
2026-12-25 pm（lead `y-scroll-parity.md`，使用者需求）：新增第 143 列 Y-SCROLL-PARITY（design），排在第 141、142 列之後。等 sa 的 REQ 再開 issue。
2026-12-25 pm：補單檢查：cargo 名額已滿；py 沒有任務（lead 決定不補，`pm-obs5-810.md`）。第 141、142 列等 #859 開 PR。
2026-12-25 pm：第 143 列 Y-SCROLL-PARITY 開 issue #863（REQ-YT-110～112，sa a57ba55c）。仍等第 141、142 列 PASS。
2026-12-25 pm（lead `win-v0202-accept.md`）：新增第 144 列 WIN-V0202-ACCEPT（qa，本機經 ssh 用 winni，home 仍暫停）。
2026-12-25 pm（lead `reply-862.md`）：#859 的量測改成合併後由 qa 做。PR #862 已開，第 141 列 #860、第 142 列 #861 改成 ready（design，可以同時做）。
2026-12-25 pm：第 141 列 #860 派 design-416。
2026-12-25 pm（platform-merge）：#851 Y-RESUME 合併（15268fd3）。第 135 列 #850 改成 ready，基底 origin/main。
2026-12-25 pm（使用者決定，lead `y-ads-priority.md`）：Y-ADS-PLAY 優先。第 137 列 #855 移到最前，platform 先審。第 86 列 2b 改成 #855 PASS 後從它的分支開工，不等 qa。新增第 145 列 Y-ADS-MIDROLL（等 sa）。第 141～143 列排在後面，#860 照常做完。2b 合併且 qa 片頭廣告 PASS（含未登入）後立刻出版。
2026-12-25 pm（sa bfbc2a6e）：第 145 列 Y-ADS-MIDROLL 開 issue #864，等 lead 技術段落與第 86 列 PASS。
2026-12-25 pm（lead `reply-855-priority.md`）：PR #855 等 swe-413 補 viewport 後再優先審。第 86 列 2b 在新 head PASS 後開工。
2026-12-25 pm（lead 決定 216，`y-ads-obs6.md`）：新增第 146 列 Y-ADS-OBS6（qa，高優先，已交 qa）。第 145 列 #864 等它與 2b PASS。
2026-12-25 pm（platform-merge）：#857 DEF-NF-NO-LOGIN-EXIT 合併（c96be206）。
2026-12-25 pm：第 142 列 #861 派 design-417（第 86 列 2b 還沒 ready）。
2026-12-25 pm（platform-merge）：#858 Y-ANON Redo 合併（7e56971b），交 qa 驗收後判 Done 或 Redo。
2026-12-25 pm（qa 7ae1de89）：第 114 列 Y-ANON 第 2 次 Redo（播放端仍背景更新），做法交 lead。第 139 列 DEF-NF-NO-LOGIN-EXIT qa PASS，判 Done。
2026-12-25 pm（lead #803 留言）：第 114 列 Y-ANON 第 2 次 Redo 改成 ready，只改 `youtube_login.rs`，排在 Y-ADS 各列之後、2b 還沒 ready 時先派。第 135 列 #850 排在它之後。
2026-12-25 pm（lead `pm-anon-redo2.md`）：第 114 列不併 #850。第 135 列 #850 改成等第 114 列 PASS。
2026-12-25 pm：第 114 列 Y-ANON 第 2 次 Redo 由 swe-406 用 `--resume` 接續。
2026-12-25 pm：第 97 列 #782 的 design 部分 PR #836 衝突，退回 design-401。
2026-12-25 pm：PR #855 Y-ADS-REQ3 PASS（head 3ce0ee84）。第 86 列 2b 改成 ready，從 `origin/Y-ADS-REQ3` 開工，下一個名額先派。
2026-12-25 pm：第 86 列 2b #759 派 design-418（基底 origin/Y-ADS-REQ3）。
2026-12-25 pm（platform-merge）：#865 Y-PROGRESSIVE-LOAD-GRID 合併（8f5f11fc）。第 142 列 PR #866 審查中，樣式照 GRID 的 design 文件。
2026-12-25 pm：補單檢查：cargo、py 都沒有 ready 的項目（watchdog 算到的 1 項是第 144 列 qa 的 WIN-V0202-ACCEPT，不佔 cargo）。審查或待合併：#855、#862、#866、#867、#836。第 135 列等 #867 PASS，第 143 列等 #866 PASS，第 145 列等 OBS6 與 2b PASS。lead 決定不補 py。
2026-12-25 pm（home 恢復）：第 77 列移回 home 第 27 列。第 76、78 列的實機驗收交 win-lead。
2026-12-25 pm（platform-merge）：#855 Y-ADS-REQ3 合併（530a630b），交 qa 驗收。v0.20.3 等 2b 合併與 qa 片頭廣告 PASS（含未登入）後出版，pm 屆時寫 changelog。
2026-12-25 pm（qa 0aec4ec7）：第 146 列 Y-ADS-OBS6 結束，判 Done（5 部都沒有實際的片中廣告）。第 145 列 #864 的做法交 lead。
2026-12-25 pm（lead 決定 218）：第 145 列 #864 暫緩。2b 補 1 條規則在 #759 留言。
2026-12-25 pm（sa c9884754）：REQ-YT-080 照決定 218 改好，第 86 列 2b 驗收照新版。REQ-YT-083 記 Y-ADS-MIDROLL blocked。
2026-12-25 pm（platform-merge）：#862 TD-YT-LOAD-TIME 合併（c7bbd12c），交 qa 量測。
2026-12-25 pm：補單檢查：cargo、py 都沒有 ready 的項目。第 144 列狀態改成「已交 qa」，不再被算成 ready 的 cargo。審查中：#866、#867、#836。
2026-12-25 pm（lead `def-watchdog-reboot.md`）：新增第 147 列 DEF-WATCHDOG-REBOOT #868（py，ready，高優先）。
2026-12-25 pm：第 147 列 #868 派 swe-419（py）。
2026-12-25 pm（lead `pm-ads-unlisted.md`）：PR #869（2b）沒有實作決定 218，新增第 148 列 Y-ADS-UNLISTED #871（cargo，高優先，#869 PASS 後從它的分支開工）。
2026-12-25 pm（platform-merge）：#867 Y-ANON 第 2 次 Redo（7e81a36a）、#836 Y-QUALITY-MENU design 部分（84426f65）合併，都交 qa。第 135 列 #850 照 lead `pm-anon-redo2.md`（#803 合併後從 origin/main）改成 ready。
2026-12-25 pm：第 135 列 #850 派 swe-420（cargo）。
2026-12-25 pm（qa `docs/qa/Y-ADS-REQ3.md`）：第 137 列 Y-ADS-REQ3 FAIL，判 Redo。#846 的 f18、f19 符合。做法交 lead。2b（PR #869）與第 148 列建在本列上，lead 一起判斷。
2026-12-25 pm（lead 決定 219）：不接受 298。新增第 149 列 Y-ADS-OBS7（qa）。第 86 列 PR #869 PASS 後 `merge:hold`，第 148 列 #871 `agent:hold`。v0.20.3 出版暫時達不到。
2026-12-25 pm（platform-merge）：#870 DEF-WATCHDOG-REBOOT 合併（306692cc）。
2026-12-25 pm（lead `td-version-rule.md`，決定 220）：新增第 150 列 TD-VERSION-RULE #873（py，只改文件）。v0.21.0 出版期間開的 issue，出版完成後才 commit。
2026-12-25 pm（qa）：第 149 列 Y-ADS-OBS7 結束，15 次都沒有片頭廣告，判 Done。結果交 lead。v0.21.0 出版期間收到，出版完成後才 commit。
2026-12-25 pm：第 140 列 Done，新增第 153 列 TD-YT-YTBG-PREWARM #879（lead `td-yt-client-info-fast.md`）。PR #869 PASS 的不擋項目登錄第 152 列 Y-ADS-2B-FOLLOW #878（pending），`ad_break` 提前送歸 #864，未知廣告項目歸 #871。
2026-12-25 pm（coordinator）：第 153 列 #879 派給 swe-422。
2026-12-25 pm（lead 決定 221，`y-ads-req4.md`）：新增第 151 列 Y-ADS-REQ4 #874（cargo，最優先）。第 137 列的 Redo 改由它處理。v0.21.0 出版期間開的 issue，出版完成後才 commit。
2026-12-25 pm（coordinator）：第 151 列 #874 派給 swe-421。
2026-12-25 pm（qa）：#803 第 2 次 Redo 背景更新 PASS，播放項目與 #782 驗收 4 因 #855 之後的 YouTube 播放失敗暫停，不判 Redo。v0.21.0 已發布，含這個問題，changelog 補已知問題。修正合併後出 v0.21.1。
2026-12-25 pm（lead 決定 222）：新增第 154 列 DEF-YT-REVERT-855 #880（cargo，最優先）。第 151 列 #874 加 `agent:hold`，第 137 列 #854 Redo（hold，等 lead 技術段落）。v0.21.0 保持 Draft，revert 合併、qa 確認可以播之後出 v0.21.1。
2026-12-25 pm（coordinator）：第 154 列 #880 派給 swe-423。
2026-12-25 pm（coordinator）：第 150 列 #873 派給 swe-424。第 152 列的狀態文字改掉「ready」，避免補單統計算進去。
2026-12-25 pm（qa）：第 144 列 WIN-V0202-ACCEPT PASS，判 Done。
2026-12-25 pm（lead `pm-863-early.md`）：第 143 列 Y-SCROLL-PARITY #863 改 ready，從 `origin/Y-PROGRESSIVE-LOAD-WATCH` 先開工，PR `merge:hold` 等 #866。
2026-12-25 pm（coordinator）：第 143 列 #863 派給 design-425，基底 origin/Y-PROGRESSIVE-LOAD-WATCH。
2026-12-25 pm（platform-merge）：第 154 列 #880 合併（54045310）。changelog 的 v0.21.0 段落改成 v0.21.1，backlog 版本欄 0.21.0 改成 0.21.1。qa PASS 後出版。
2026-12-25 pm（qa）：第 154 列 #880 PASS，判 Done。通知 platform-merge 出 v0.21.1。#803 的播放項目、#782 驗收 4 可以補驗。
2026-12-25 pm（lead 決定 223）：新增第 155 列 Y-ADS-REQ3B #884（cargo，高優先）。第 137 列 Redo 改由它處理；第 151 列 #874 等它的 qa 結果。
2026-12-25 pm（coordinator）：第 155 列 #884 派給 swe-426。
2026-12-26 pm（qa）：第 114 列 Y-ANON（#803）與第 97 列 Y-QUALITY-MENU（#782）PASS，判 Done。qa 另報：播放中按 `q` 後 browse 停在 `[browse] stopping`，已交 lead。
2026-12-26 pm（lead `yt-windowed-play.md`，使用者需求）：新增第 156 列 DEF-YT-TITLE-GLYPH #887（design，一般）與第 157 列 Y-WINDOWED-PLAY（等 sa REQ，排在 v0.21.1 與廣告之後）。
2026-12-26 pm（lead `scroll-momentum.md`，使用者補充）：新增第 158 列 Y-SCROLL-MOMENTUM（design，等 sa 改 REQ-UX-068、069 與 #863 合併）。
2026-12-26 pm（coordinator）：第 156 列 #887 派給 design-427。
2026-12-26 pm（lead、triage）：DEF-BROWSE-QUIT-HANG 不是缺陷，backlog 改 Closed，不開任務。
2026-12-26 pm（lead `y-home-chips.md`，使用者需求）：新增第 159 列 Y-HOME-CHIPS-OBS（qa）與第 160 列 Y-HOME-CHIPS（design，blocked）。
2026-12-26 pm（lead `def-yt-home-more.md`，使用者回報）：新增第 161 列 DEF-YT-HOME-MORE（高優先，等 triage）。
2026-12-26 pm（lead `ux-csd-titlebar.md`，使用者需求）：新增第 162 列 UX-CSD-TITLEBAR（design，blocked，排在 Y-WINDOWED-PLAY 之後）。
2026-12-26 pm（lead `pm-yt-home-more-fix.md`）：第 161 列 DEF-YT-HOME-MORE 開修正 issue #888，改 ready。
2026-12-26 pm（sa 460bb723、1d031cc1）：第 157 列 Y-WINDOWED-PLAY 開 issue #889，改 ready。第 158 列 REQ-UX-099 已定，等 #863 合併。第 162 列 REQ-UX-100～102 已定，等第 157 列。
2026-12-26 pm（coordinator）：第 161 列 #888 派給 swe-428。
2026-12-26 pm（lead `y-hotkeys.md`，使用者需求）：新增第 163 列 Y-HOTKEYS（blocked，等 sa REQ，排在 Y-WINDOWED-PLAY 之後）。
2026-12-26 pm（qa）：第 159 列 Y-HOME-CHIPS-OBS 判 Done，結果交 sa 寫 Y-HOME-CHIPS 的 REQ。
2026-12-26 pm（coordinator）：第 157 列 #889 派給 design-429。
2026-12-26 pm（sa 3445680e、5d0b1b84）：第 163 列 Y-HOTKEYS REQ-PLAY-072～078、第 160 列 Y-HOME-CHIPS REQ-YT-130～132 已寫，等 lead 確認 sa 的預設。
2026-12-26 pm（使用者重申）：Y-ADS-PLAY 第 1 優先。表格最前依序是第 155 列 #884、第 151 列 #874、第 86 列 #869、第 148 列 #871、第 145 列 #864。第 161 列 DEF-YT-HOME-MORE 與其他 YouTube 項目在後，名額不夠時廣告先派。
2026-12-26 pm（lead `reply-hotkeys-chips.md`）：第 163 列 Y-HOTKEYS 開 #891、第 160 列 Y-HOME-CHIPS 開 #892（都 blocked 在前提）。選片畫面的 Page Up、Page Down、Home、End 另開第 164 列 Y-BROWSE-PAGEKEYS（等 sa REQ），和播放畫面的按鍵分開，避免和 #888、#863 同檔。
2026-12-26 pm（sa 10156430、603a51ca）：第 164 列 Y-BROWSE-PAGEKEYS REQ-PLAY-079 已定，開 #893（blocked 在前提）。
2026-12-26 pm：補單檢查：沒有可派的項目。第 155、161、153、156、150 列已開 PR，狀態改成審查中。#891 等 #889 PASS，#892、#893 等 #888 與 #863 合併，#874、#871 hold，#864 暫緩。py 照 lead 決定空著。
2026-12-26 pm：補單檢查：合併了 #881（第 153 列）、#883（第 150 列 Done）、#866（第 142 列）、#764、#754。第 143 列 #863 的 hold 條件滿足。本機 cargo 仍沒有可派的項目（#892、#893 等 #888 與 #863 合併）。home 第 31、32 列改 ready。
2026-12-26 pm：補單檢查：沒有可派的項目。第 135 列 #850 合併（869179a6），第 157 列 #889 開 PR #895。已問 lead 第 163 列 #891 能不能先從 origin/Y-WINDOWED-PLAY 開工。
2026-12-26 pm（lead `pm-891-early.md`）：第 163 列 Y-HOTKEYS #891 改 ready，從 `origin/Y-WINDOWED-PLAY` 先開工，PR `merge:hold` 等 #895。
2026-12-26 pm（coordinator）：第 163 列 #891 派給 design-430，基底 origin/Y-WINDOWED-PLAY。
2026-12-26 pm：PR #895 Y-WINDOWED-PLAY PASS。review 的 N2 與 4 個設計選擇照 PR 的做法接受，sa 在 REQ-YT-120、121 補 3 句（`pm-895-choices.md`）。
2026-12-26 pm（design-430，PR #896）：第 163 列開 PR #896（merge:hold）。新增第 165 列 DEF-YT-AUTOPLAY-BROWSE #897（既有缺陷，等 #895、#896 合併）。
2026-12-26 pm（coordinator，看門狗 UNDERUSED）：第 162 列 UX-CSD-TITLEBAR 開 #898，改 ready，從 `origin/Y-WINDOWED-PLAY` 開工（#895 已 PASS，決定 186）。主要檔案由 pm 依 REQ 列出，已請 lead 確認。
2026-12-26 pm（coordinator）：第 162 列 #898 派給 design-431，基底 origin/Y-WINDOWED-PLAY。
2026-12-26 pm（lead `pm-ads-unhold-898.md`）：第 151 列 #874 解除 hold，改 ready，從 `origin/Y-ADS-REQ3B` 開工。#871、#864、#854 維持。第 162 列主要檔案 lead 確認並補 `src/browse.rs`。
2026-12-26 pm（coordinator）：第 151 列 #874 派給 swe-432（分支 Y-ADS-REQ4B），基底 origin/Y-ADS-REQ3B。swe-421 的舊 worktree 不再使用。
2026-12-26 pm（lead #898 留言、sa 13efb1bc）：第 162 列主要檔案加 `browse_home.rs`、`theme.rs`、`docs/usage.md`。REQ-UX-101 (h) 改成全螢幕照畫導覽列（不畫 3 個按鈕），選片畫面 `F` 切換。
2026-12-26 pm：PR #896 Y-HOTKEYS PASS。review 建議 1（全螢幕 Shift+N 後 Esc 或開始失敗不離開全螢幕）同改 `src/ui.rs`，併進第 165 列 #897。建議 2 不開任務。
2026-12-26 pm（qa）：第 135 列 #850 PASS，判 Done。決定 222 的播放檢查（main 0347e5d7，登入與未登入）PASS。
2026-12-26 pm：補單：#886、#894、#890 合併（第 155、161、156 列等 qa）。第 151 列 #874 開 PR #899。第 160 列 #892 Y-HOME-CHIPS 改 ready，從 `origin/Y-SCROLL-PARITY`（PR #885 PASS）開工並合併 origin/main（決定 186）。第 164 列 #893 和 #892 同檔，排在它之後。
2026-12-26 pm（coordinator）：第 160 列 #892 派給 design-433，基底 origin/Y-SCROLL-PARITY。
2026-12-26 pm（qa）：第 155 列 #884 PASS，判 Done。結果交 lead：part 46 只由 f38 觸發。
2026-12-26 pm（lead 決定 224）：第 137 列 #854 由 #884 取代，判 Done。第 151 列 #874 不補預設值，qa 用有廣告的影片比較 2 種設定。
2026-12-26 pm（qa）：第 156 列 #887 PASS，判 Done。RSS 多約 16.7 MiB，記在 backlog。
2026-12-26 pm（qa）：第 161 列 #888 PASS，判 Done。
2026-12-26 pm（lead 決定 225，`formal-tla.md`，使用者要求）：新增第 166～170 列 FORMAL-WORKFLOW、TD-LOWLOAD-LOAD-FIRST、FORMAL-ADS、FORMAL-PLAYER、TD-CI-TLC（都是 py，不佔 cargo），等 sa 的 REQ。廣告實作仍是第 1 優先。
2026-12-26 pm（sa 473d9e98）：第 166 列 FORMAL-WORKFLOW #902、第 170 列 TD-CI-TLC #903 改 ready（py）。第 168、169 列的 REQ（第 3、4 節）有 sa 預設，等 lead 確認。
2026-12-26 pm：#885 合併（第 143 列），#863 重新開啟等 qa。第 158 列 Y-SCROLL-MOMENTUM 開 #904 改 ready。第 164 列 #893 等 PR #901 PASS。FORMAL REQ 定案（23d460fc）：第 169 列 FORMAL-PLAYER 開 #905 改 ready；第 168 列等 #874、#869 合併。
2026-12-26 pm（coordinator）：第 166 列 #902 派給 swe-434，第 170 列 #903 派給 swe-435。py 2 個名額用滿，第 169 列 #905 排在後面。
2026-12-26 pm（coordinator）：第 158 列 #904 派給 design-436。
2026-12-26 pm（platform-merge）：第 151 列 #874 合併（b340a2f6），交 qa 最優先驗收。
2026-12-26 pm：補單：#895 合併（88d9d587，第 157 列等 qa）。#896、#900 的 `merge:hold` 條件已滿足。第 165 列 #897 改 ready，從 `origin/Y-HOTKEYS` 開工。第 170 列開 PR #906。第 164 列 #893 仍等 PR #901 PASS。
2026-12-26 pm（coordinator）：第 165 列 #897 派給 swe-437，基底 origin/Y-HOTKEYS。
2026-12-26 pm（platform-merge）：第 163 列 #891 合併（6d83fac3），等 qa。review 建議 1 已併進 #897，建議 2 不開任務，DEF-YT-PLAYLIST-NEXT 就是 #897。
2026-12-26 pm（coordinator）：第 169 列 #905 派給 swe-438。
2026-12-26 pm（qa）：第 157 列 #889 判 Done（REQ PASS）。視窗大小的 2 個問題登錄第 171 列 DEF-WINDOW-FS-SIZE #909。
2026-12-26 pm：第 171 列 #909 改 ready（PR #900 已 PASS），從 `origin/UX-CSD-TITLEBAR` 開工。
2026-12-26 pm（coordinator）：第 171 列 #909 派給 swe-439，基底 origin/UX-CSD-TITLEBAR。
2026-12-26 pm（platform-merge）：第 160 列 #892 合併（60af0cac），等 qa。第 164 列 #893 改 ready，從 origin/main 開工。
2026-12-26 pm（coordinator）：第 164 列 #893 派給 design-440。
2026-12-26 pm：補單：第 170 列 #903 合併（1e17c6f1），判 Done。第 166 列 #902 開 PR #908。py 空 1 個：第 167 列等 #908 驗過協定，已問 lead 能不能先從 origin/FORMAL-WORKFLOW 開工。
2026-12-26 pm（lead 准許）：第 167 列 TD-LOWLOAD-LOAD-FIRST 開 #911，改 ready，從 `origin/FORMAL-WORKFLOW` 開工，PR `merge:hold` 等 #908。
2026-12-26 pm：第 167 列 #911 派給 swe-441，改進行中（基底 origin/FORMAL-WORKFLOW 已確認）。
2026-12-26 pm（lead，#905 留言）：新增第 172 列 DEF-YT-CONT-REPEAT #912（cargo，等 #907 合併）與第 173 列 TD-NFLEASE-RETURN-CHECK #913（py，ready）。
2026-12-26 pm：第 160 列 Y-HOME-CHIPS #892 Done（qa 驗收 6、7 PASS）。未登入播放檢查待 qa 低負載補跑。
2026-12-26 pm：第 173 列 #913 派給 swe-442，改進行中。
2026-12-26 pm（sa f313e400）：REQ-FML-011 補上限（持有鎖時不等外部條件，HeldMax = 1）。第 166 列 #908 照新版改，第 167 列 #914 確認持有鎖時沒有等待。
2026-12-26 pm：第 166 列 #902、第 167 列 #911、第 169 列 #905 Done（只有文件或工具，CI 驗過）。第 165 列 #897 Merged（503ba7d0），等 qa。第 172 列 #912 問 lead 能否從 origin/Y-SCROLL-MOMENTUM 先開工。
2026-12-26 pm（lead 准許）：第 172 列 #912 改 ready，從 origin/Y-SCROLL-MOMENTUM 開工，PR merge:hold 等 #907。
2026-12-26 pm：第 172 列 #912 派給 swe-443，改進行中（基底 origin/Y-SCROLL-MOMENTUM 已確認）。
2026-12-26 pm（platform-merge）：#916 合併（afd9bfe7），第 173 列 #913 Done。#900（第 162 列）與 #907（第 158 列）退回作者；第 171 列 PR #917 `merge:hold` 等 #900；第 172 列 #912 仍等 #907。
2026-12-26 pm（qa）：第 165 列 #897 Done，驗收 6 移到新增的第 174 列 Y-PLAYLISTS-OBS。第 160 列 Y-HOME-CHIPS 未登入補跑 PASS。
2026-12-26 pm（lead #897 留言）：#897 驗收 6 記「不能驗證」；第 174 列改用 9337 觀察，缺陷交 triage。
2026-12-26 pm（qa）：第 174 列 Y-PLAYLISTS-OBS Done，播放清單解析缺陷交 triage，backlog 登錄 DEF-YT-PLAYLISTS-EMPTY（等 triage 交接單後由 lead 派工）。
2026-12-26 pm（triage）：新增第 175 列 DEF-YT-PLAYLISTS-LOCKUP（cargo，需 lead），backlog 暫名 DEF-YT-PLAYLISTS-EMPTY 改名。
2026-12-26 pm（lead `def-yt-playlists-lockup.md`）：第 175 列開 #920（cargo），等 #912 PASS 與第 176 列 OBS2；併進「沒有播放清單」文字（pm 決定，lead 建議）。新增第 176 列 Y-PLAYLISTS-OBS2（qa）。
2026-12-26 pm（qa）：第 176 列 Y-PLAYLISTS-OBS2 Done。第 175 列 #920 只剩等第 172 列 PASS；`YS` 是否列出問 lead。
2026-12-26 pm（lead #920 留言）：#920 內文補 id 路徑、影片數、FL 照列、YS 不列；驗收 6 清單數 14。
2026-12-26 pm（lead 准許）：第 175 列 #920 改 ready，從 origin/DEF-YT-CONT-REPEAT 開工，PR merge:hold 等 #919。
2026-12-26 pm（lead）：新增第 177 列 TD-FLAKY-WATCH-FIRST-FRAME #921（cargo，ready，只改測試）。
2026-12-26 pm：第 175 列 #920 派給 swe-444，改進行中（基底 origin/DEF-YT-CONT-REPEAT 已確認）。
2026-12-26 pm：第 177 列 #921 派給 swe-445，改進行中。
2026-12-26 pm（main）：#907（第 158 列）、#900（第 162 列）、#918（第 164 列）合併，等 qa。第 171 列 #917、第 172 列 #919 的 hold 條件已滿足。
2026-12-26 pm（lead）：新增第 178 列 TD-FLAKY-YPLAY-TMP #924（cargo，ready，只改測試）。
2026-12-26 pm（qa）：第 171 列 DEF-WINDOW-FS-SIZE #909 Done。
2026-12-26 pm：第 178 列 #924 派給 swe-446，改進行中。
2026-12-26 pm（qa）：第 151 列 Y-ADS-REQ4 #874 驗收 5 FAIL，改 Redo，等 lead。第 86 列 #869 的 `merge:hold` 不解除；第 152、168 列照舊等。qa 暫停出版。
2026-12-26 pm（lead 決定 226）：新增第 179 列 Y-ADS-RELOAD #925（cargo，最優先，ready），取代第 151 列 #874 的 Redo。出版不等。
2026-12-26 pm（決定 226）：第 86 列 #869 的 hold 改成等第 179 列 #925 的 qa 看到廣告分段；第 168 列 FORMAL-ADS 只等 #869 合併。
2026-12-26 pm：第 179 列 #925 派給 swe-447，改進行中。
2026-12-26 pm（qa）：第 172 列 DEF-YT-CONT-REPEAT #912 Done。第 175 列 PR #922 的 hold 條件已滿足。
2026-12-26 pm：第 177 列 #921、第 178 列 #924 Done（只有測試）。補單：cargo 與 py 都沒有可派的項目。
2026-12-26 pm（qa）：第 175 列 DEF-YT-PLAYLISTS-LOCKUP #920 Done；#897 驗收 6 補做 PASS。
2026-12-26 pm：補單檢查：cargo、py 都沒有可派的項目。為 backlog 的 Y-SHORTS-SHELF 新增第 180 列 Y-SHORTS-OBS（qa，低優先），觀察後交 sa 寫 REQ。
2026-12-26 pm（coordinator）：第 179 列 PR #927 FAIL 已修（72ce7b78），等 platform 再審。
2026-12-26 pm（main）：第 179 列 Y-ADS-RELOAD #925 合併（8bc85294），qa 最優先。補單：cargo、py 都沒有可派的項目。
2026-12-26 pm（qa）：第 179 列 Y-ADS-RELOAD #925 驗收 6 FAIL，改 Redo，等 lead。不擋出版。
2026-12-26 pm（lead 決定 227）：新增第 181 列 Y-ADS-OBS8（qa，高優先）。第 179 列 #925 的 Redo 內容等 OBS8。出版不等，#869 照舊 hold，FORMAL-ADS 照舊排後面。
2026-12-26 pm（qa）：第 181 列 Y-ADS-OBS8 Done，等 lead 寫第 179 列 #925 的 Redo。
2026-12-26 pm（lead 決定 228）：新增第 182 列 Y-ADS-OBS9（qa，進行中）與第 183 列 TD-SABR-REQ-LOG #928（cargo，低優先，ready）。#925 的 Redo 等 OBS9。出版不等，#869 照舊 hold。
2026-12-26 pm：第 183 列 #928 派給 swe-448，改進行中。#925 的 Redo 開單時和本列同檔，開工基底問 lead。
2026-12-26 pm（qa）：第 182 列 Y-ADS-OBS9 沒有片頭廣告，未得結論，等 lead 決定重跑。
2026-12-26 pm（lead）：第 182 列 Y-ADS-OBS9 第 2 輪（9338，最多 20 次；沒有廣告時 08:00 後 9337 再 1 輪）。
2026-12-26 pm（qa）：第 182 列 OBS9 第 2 輪 20 次沒有片頭廣告，照計畫 08:00 後用 9337 第 3 輪。
2026-12-26 pm（lead）：第 182 列 OBS9 第 3 輪：9337，每次隔 ≥90 秒，最多 20 次。
2026-12-26 pm（main）：第 183 列 TD-SABR-REQ-LOG #928 合併（7f58f917），等 qa 的決定 222 檢查。
2026-12-26 pm（qa）：第 183 列 TD-SABR-REQ-LOG #928 Done。
2026-12-26 pm（qa）：第 182 列 Y-ADS-OBS9 第 3 輪有 2 次片頭廣告，廣告資料在 adSlots[] 的 playerVars。等 lead。
2026-12-26 pm（lead 決定 229）：新增第 184 列 Y-ADS-OBS10（qa，進行中）。第 179 列 #925 的 Redo 等 OBS10。
2026-12-26 pm（qa）：第 184 列 Y-ADS-OBS10 Done，等 lead 寫第 179 列 #925 的 Redo。
2026-12-26 pm（lead 決定 230）：新增第 185 列 Y-ADS-SLOT-CONFIG #930（cargo，最優先，ready），是第 179 列 #925 的 Redo。
2026-12-26 pm：第 185 列 #930 派給 swe-449，改進行中。
2026-12-26 pm（main）：第 185 列 Y-ADS-SLOT-CONFIG #930 合併（6f16d97a），qa 最優先。補單：cargo、py 都沒有可派的項目。
2026-12-26 pm（qa）：第 185 列 Y-ADS-SLOT-CONFIG #930 Done，第 1 次播出片頭廣告。forecast_only=1 停止與 ad2 沒有影片 id 交 lead；#869 的 hold 先不解除，問 lead。
2026-12-26 pm（lead 決定 231）：新增第 186 列 Y-ADS-BREAKS #932（cargo，最優先，ready）。第 86 列 #869 的 hold 條件改成第 186 列驗收 PASS。
2026-12-26 pm：第 186 列 #932 派給 swe-450，改進行中。
2026-12-26 pm（lead 決定 232）：新增第 187 列 TD-ADS-BREAK-KEYS #934（cargo，ready，從 origin/Y-ADS-BREAKS），#869 的 hold 條件加上它合併。
2026-12-26 pm：第 187 列 #934 派給 swe-451，改進行中（基底 origin/Y-ADS-BREAKS 已確認）。
2026-12-26 pm（qa）：第 186 列 Y-ADS-BREAKS #932 驗收 3 FAIL，改 Redo，等 lead。#869 照舊 hold。第 187 列 #934 的 hold 條件（#933 合併）已滿足。
2026-12-26 pm（lead 決定 233）：#932 Redo 分 2 件：第 188 列 Y-ADS-OBS11（qa，進行中）、第 189 列 Y-ADS-AD-FORMAT #936（cargo，等第 187 列 PASS）。#869 照舊 hold。
2026-12-26 pm（lead 准許）：第 189 列 #936 改 ready，從 origin/TD-ADS-BREAK-KEYS 開工，PR merge:hold 等 #935。
2026-12-26 pm：第 189 列 #936 派給 swe-452，改進行中（基底 origin/TD-ADS-BREAK-KEYS 已確認）。
2026-12-26 pm（qa）：第 188 列 Y-ADS-OBS11 Done，等 lead 寫 HTTP 500 的修正。
2026-12-26 pm（lead 決定 234）：新增第 190 列 Y-ADS-BREAK-PARAMS #938（cargo，ready，從 origin/Y-ADS-AD-FORMAT），#932 Redo 第 1 件。第 187 列 #935 已合併。
2026-12-26 pm：第 190 列 #938 派給 swe-453，改進行中（基底 origin/Y-ADS-AD-FORMAT 已確認）。
2026-12-26 pm（qa）：第 187 列 TD-ADS-BREAK-KEYS #934 Done。
2026-12-26 pm（lead）：新增第 191 列 TD-PATROL-X1 #939（py，ready）。
2026-12-26 pm：第 191 列 #939 派給 swe-454，改進行中。
2026-12-26 pm（lead 決定 250，`appletv-plan.md` 與它的更新）：新增第 224 列 APPLETV-OBS1（qa，進行中）、第 225 列 TD-LEASE-APPLETV #1006（py，派給 swe-490，進行中）、第 226 列 APPLETV-OBS2（qa，已登入，等第 224 列、第 225 列）、第 227 列 R-APPLETV（py，等第 226 列）。
2026-12-26 pm（platform-merge）：第 223 列 TD-WATCH-LAYOUT-LOG #1003 Done（67202910）。請 qa 補第 214 列 #981 的第 2、3 項。
2026-12-26 pm（qa）：第 224 列 APPLETV-OBS1 Done。第 226 列 OBS2 等第 225 列 #1006（PR #1007）合併與使用者登入。
2026-12-26 pm（lead `ux-seek-feedback.md`）：新增第 228 列 UX-SEEK-OBS（qa，ready）與第 229 列 UX-SEEK-FEEDBACK（design，等第 228 列與 sa 的 REQ）。
2026-12-26 pm（決定 251，lead `y-overlay-play.md`）：新增第 230 列 Y-OVERLAY-PLAY（design，高優先，等 sa 改寫 REQ-YT-140～145）。第 229 列 UX-SEEK-FEEDBACK 同檔 `src/ui.rs`，排在第 230 列合併後。
2026-12-26 pm（qa）：第 228 列 UX-SEEK-OBS Done，轉 sa 寫 REQ（沒有確認的項目標 [待觀察]）。
2026-12-26 pm（sa REQ-YT-150～154）：第 230 列 Y-OVERLAY-PLAY 開 #1008，ready（design，cargo，高優先）。REQ-YT-152 (g) 範圍 pm 確認。
2026-12-26 pm（sa REQ-UX-103～105）：第 229 列 pm 確認 103 (c)、104 (b) 的範圍；105 (b)(d) 等 lead。
2026-12-26 pm：第 230 列 #1008 派給 design-491，改進行中（基底 origin/main 已確認）。
2026-12-26 pm（lead `y-overlay-card.md`、`lead-ux-seek-req.md`、`yt-resume.md`）：第 209 列 #976 Done（CPU 不量）。第 230 列 #1008 改展開卡。第 229 列開 #1009（pending，等 #1008 合併）。新增第 231 列 YT-RESUME-OBS（qa，ready）與第 232 列 Y-RESUME（等第 231 列與 sa）。
2026-12-26 pm（決定 253，lead `y-channel.md`）：新增第 233 列 Y-CHANNEL-OBS（qa，ready，接在第 231 列後）與第 234 列 Y-CHANNEL（等第 233 列與 sa）。
2026-12-26 pm（platform-merge）：第 225 列 #1006 Done（746bb465）。第 226 列 APPLETV-OBS2 只剩使用者登入。
2026-12-26 pm（lead）：第 226 列 APPLETV-OBS2 前提齊了（使用者已登入），qa 排在第 231、233 列後，之後是第 227 列 R-APPLETV。
2026-12-26 pm（qa）：第 231 列 YT-RESUME-OBS、第 233 列 Y-CHANNEL-OBS Done（bfdf1a77）。第 232、234 列等 sa 的 REQ。qa 接著做第 226 列 APPLETV-OBS2。
2026-12-26 pm：第 232 列改名 Y-RESUME-POS（Y-RESUME 是第 99 列 #851 的 ID）。
2026-12-26 pm（決定 252 補充 1、253 補充 1，lead `lead-resume-channel-obs.md`）：第 232 列 Y-RESUME-POS（swe）與第 234 列 Y-CHANNEL（swe 加 design）定主要檔案，都排在 #1008 合併後，等 sa 的 REQ。2 列同檔，第 234 列排在第 232 列後。
2026-12-26 pm（sa REQ-YT-160～164、170～174）：第 232 列 Y-RESUME-POS 開 #1010，第 234 列 Y-CHANNEL 開 #1011，都 pending，等 #1008 合併。
2026-12-26 pm（qa）：第 226 列 APPLETV-OBS2 Done（license 被拒，`-1002`），第 227 列 R-APPLETV 等 lead 判定。第 214 列 #981 第 2 項通過，第 3 項待做。
2026-12-26 pm（決定 254）：第 227 列 R-APPLETV 取消。新增第 235 列 APPLETV-OBS2B（qa，ready）。
2026-12-26 pm（lead `y-home-style-mock.md`）：新增第 236 列 Y-HOME-STYLE-MOCK #1012（designer，ready）與第 237 列 Y-HOME-LOOK-QA（qa，ready）。
2026-12-26 pm：第 236 列 #1012 派給 designer-492，改進行中（基底 origin/main 已確認）。
2026-12-26 pm（qa）：第 235 列 APPLETV-OBS2B Done（非無頭也是 -1002）。Apple TV 在 Linux 不可行，等 lead 的最後判定。
2026-12-26 pm（決定 254 補充 1）：Apple TV 在 Linux 判定不可行。第 227 列 R-APPLETV 取消，階段 3 不開。本機佇列沒有 Apple TV 的項目了。
2026-12-26 pm（qa）：第 237 列 Y-HOME-LOOK-QA Done，3 點都不是缺陷。標籤列下緣交第 236 列示意稿。
2026-12-26 pm（qa）：第 214 列 #981 第 2 項、第 3 項跳轉通過；第 3 項的廣告部分服務沒送廣告，等 lead 判斷。
2026-12-26 pm（qa、lead）：第 214 列 #981 Done。
2026-12-26 pm（lead `lead-1010-early.md`）：第 232 列 #1010 第 1 段 ready（`youtube_catalog.rs`、新檔 `youtube_resume.rs`），PR 加 merge:hold；第 2 段等 #1008。第 234 列 #1011 和第 1 段同檔，照舊等。
2026-12-26 pm：第 232 列 #1010 第 1 段派給 swe-493，改進行中（基底 origin/main 已確認）。
2026-12-26 pm（lead `lead-1013-obs.md`）：PR #1013 的觀察 1、2 寫進第 232 列 #1010 第 2 段；3 開第 238 列 TD-OVERLAY-MENU-CLOSE #1015（design，低優先，等 #1009）。
2026-12-26 pm（platform-merge）：第 230 列 #1008 合併（7a5416cd），等 qa。第 229 列 #1009 ready。第 232 列 #1010 第 2 段可以開工（PR #1014，--resume swe-493）。第 234 列 #1011 等第 232 列（同檔）。第 236 列示意稿的實作與第 238 列照舊等。
2026-12-26 pm：第 229 列 #1009 派給 design-494，改進行中（基底含 #1008 已確認）。
2026-12-26 pm（qa）：第 230 列 #1008 Done。
2026-12-26 pm（platform-merge）：第 229 列 #1009 合併（361bbe4d），等 qa。第 238 列 #1015 ready。
2026-12-26 pm：第 238 列 #1015 派給 design-495，改進行中（基底含 #1009 已確認）。
2026-12-26 pm（lead、sa）：第 229 列 #1009 Done。
2026-12-26 pm（platform-merge）：第 232 列 #1010 合併（7a425a03），等 qa。第 234 列 #1011 ready。
2026-12-26 pm：第 234 列 #1011 派給 design-496（解析加版面），改進行中（基底含 #1010 已確認）。
2026-12-26 pm（lead `lead-1017-obs.md`）：第 238 列 #1015 修 FAIL 時一起做標題列按鈕；新增第 239 列 TD-MENU-OUTSIDE-CLICK #1018（design，低優先，等第 238 列）。
2026-12-27 pm（lead `lead-1018-early.md`）：第 239 列 #1018 ready（先開工，PR 等 #1017 合併後開）。
2026-12-27 pm：第 239 列 #1018 派給 design-497，改進行中（基底 origin/main 已確認）。
2026-12-27 pm（lead、qa）：第 232 列 #1010 Done。
2026-12-27 pm（platform-merge）：第 238 列 #1015 合併（8b7baeb8），等 qa。第 239 列 #1018 可以開 PR。
2026-12-27 pm（qa）：第 238 列 #1015 Done。
2026-12-27 pm（lead `lead-1019-obs.md`）：新增第 240 列 DEF-YT-CHANNEL-TABS #1021（swe，中優先，ready）。
2026-12-27 pm（lead `lead-home-style-v3.md`）：第 236 列使用者選第 3 版。新增第 241 列 Y-HOME-AVATAR-OBS（qa，ready）與第 242 列 Y-HOME-STYLE（design，等 sa 的 REQ）。
2026-12-27 pm：第 240 列 #1021 派給 swe-498，改進行中（基底 origin/Y-CHANNEL 已確認，決定 186）。
2026-12-27 pm（qa）：第 241 列 Y-HOME-AVATAR-OBS Done（影片卡片 36/36 有頭像）。第 242 列等 sa 的 REQ 與第 236 列 PR。
2026-12-27 pm（sa REQ-YT-180～183，lead `lead-home-style-req.md`）：第 242 列 Y-HOME-STYLE 開 #1023（pending，等 #1021 與 PR #1022 合併）。
2026-12-27 pm（決定 254 補充 2）：撤回 Apple TV 在 Linux 不可行。第 227 列仍不派 swe。新增第 243 列 APPLETV-OBS3（qa，hold，等 lead）。
2026-12-27 pm（platform-merge）：第 234 列 #1011 合併（57e1a5ca），等 qa。第 240 列 #1021 的前提達成。
2026-12-27 pm（決定 254 補充 3）：Apple TV 在 Linux 可以播（上限約 SD）。第 243 列 OBS3 改 ready（縮小）。第 227 列 R-APPLETV 恢復，開 #1024（py，等第 243 列）。
2026-12-27 pm（qa）：第 234 列 #1011 Done。
2026-12-27 pm（lead 決定 255）：home 恢復，`tasks/queue-x1.md` 分回 `tasks/queue-home.md`。新增第 244 列 TD-WATCHDOG-TIMEOUT #1026（py，ready）。
2026-12-27 pm（lead `lead-1020-obs.md`）：新增第 245 列 TD-MENU-CLOSE-ON-RESIZE #1027（design，低優先，等第 239 列）。
2026-12-27 pm：第 244 列 #1026 派給 swe-499，改進行中（基底 origin/main 已確認）。
2026-12-27 pm（platform-merge）：第 239 列 #1018 合併（ed0ba06d），等 qa。第 245 列 #1027 ready。
2026-12-27 pm：第 245 列 #1027 派給 design-500，改進行中（基底含 #1018 已確認）。
2026-12-27 pm（決定 254 補充 4）：第 243 列 APPLETV-OBS3 Done（/tw 能拿到 license）。第 227 列 R-APPLETV #1024 ready（py）。
2026-12-27 pm：第 227 列 #1024 派給 swe-501，改進行中（基底 origin/main 已確認）。
2026-12-27 pm（platform-merge）：第 236 列 #1012 Done（0601f58a）。第 242 列 #1023 只剩等 PR #1025。
2026-12-27 pm（qa）：第 239 列 #1018 Done。
2026-12-27 pm（lead `r1024.md`）：新增第 246 列 TD-CDM-MULTISESSION #1031（需 lead，高風險）。Apple TV 的登入與播放任務、T1～T4 等使用者回答條款 U1。
2026-12-27 pm（lead）：第 246 列 #1031 ready（技術段落已寫）。
2026-12-27 pm（platform-merge）：第 240 列 #1021 合併（79f130ef），qa 待測；第 242 列 #1023 改 ready。
2026-12-27 pm（coordinator）：第 246 列 #1031 派 swe-502。
2026-12-27 pm（coordinator）：第 242 列 #1023 派 design-503。
2026-12-27 pm（qa）：第 240 列 #1021 qa 通過，Done。
2026-12-27 pm（platform-merge）：第 244 列 #1026 合併（4af03c3b），只有工具，Done。
2026-12-27 pm（lead 決定 256）：登錄第 247～254 列（Apple TV 觀察 OBS4、REQ-ATV、登入、第 1 個播放任務、目錄、詳細頁、搜尋、繼續觀看）。OBS4 ready。
2026-12-27 pm（platform-merge）：第 227 列 #1024 合併（edb1ae98），只有文件，Done。
2026-12-27 pm（lead 決定 257）：登錄第 255 列 TD-REVIEW-CLAUDE-P #1034，ready，高優先。
2026-12-27 pm（lead 決定 257 補充 1）：第 255 列 #1034 加 API key 與費用上限，issue 內文已更新。
2026-12-27 pm（coordinator）：第 255 列 #1034 派 swe-504。
2026-12-27 pm（qa）：第 247 列 APPLETV-OBS4 完成，Done；第 248 列 REQ-ATV 改 ready。
2026-12-27 pm（lead `lead-appletv-obs4.md`）：第 250 列改 L2（送 stop）與選軌（`HDCP-LEVEL=NONE` 的 `avc1`），加驗收。
2026-12-27 pm（lead 決定 257 補充 2、3）：第 255 列 #1034 key 改讀使用者已有的檔，不設費用上限，issue 內文已更新。
2026-12-27 pm（platform-merge）：第 245 列 #1027 合併（bb178868），qa 待測。登錄第 256 列 TD-FLAKY-EVENTS-PARAMS（需 lead）。
2026-12-27 pm（sa）：第 248 列 REQ-ATV 完成；第 249 列開 #1035、第 250 列開 #1036（需 lead）。
2026-12-27 pm（lead）：第 256 列 TD-FLAKY-EVENTS-PARAMS 開 #1038，ready。
2026-12-27 pm（coordinator）：第 256 列 #1038 派 swe-505。
2026-12-27 pm（sa、lead `lead-atv-003-030.md`）：登錄第 257 列 APPLETV-PROGRESS-OBS（ready）、第 258 列 APPLETV-PROGRESS；第 249～251 列的 REQ 分配照新的 REQ-ATV；#1035、#1036 內文已更新。
2026-12-27 pm（qa）：第 245 列 #1027 qa 通過，Done。
2026-12-27 pm（lead `lead-atv-ready.md`）：第 249 列 #1035 ready；第 250 列 #1036 主要檔案與前提更新（#1031 已合併 2ff33772）；第 257 列加 APPLETV-OBS5；登錄第 259 列 TD-THEME-CHIP-CLEANUP #1039。
2026-12-27 pm（platform-merge）：第 246 列 #1031 合併（2ff33772），regress pass=16 diff=0，qa 待測。
2026-12-27 pm（coordinator）：第 249 列 #1035 派 swe-506。
2026-12-27 pm（platform-merge）：第 242 列 #1023 合併（4fb81f0c），qa 待測；第 259 列 #1039 改 ready。
2026-12-27 pm（coordinator）：第 259 列 #1039 派 design-507。
2026-12-27 pm（qa）：第 257 列 APPLETV-PROGRESS-OBS（含 OBS5）完成，Done。第 250 列只剩 #1035 合併；第 258 列等 sa 補 REQ-ATV-030 與 lead 技術段落。
2026-12-27 pm（lead `lead-progress-obs-decision.md`）：第 250 列加補充 1（只接受電影網址）；第 252 列加集的播放；登錄第 260 列 APPLETV-PROGRESS-OBS2（ready，低優先）；第 258 列等 OBS2。
2026-12-27 pm（lead `lead-1042-reply.md`）：登錄第 261 列 APPLETV-OBS6（ready，PR #1042 合併前的前提）。
2026-12-27 pm（sa、lead）：第 250 列加「也不送 `player-tabs`」（REQ-ATV-030 ③）；REQ-ATV-030 驗收 (5)～(7) 改，給第 258 列。
2026-12-27 pm（qa）：第 261 列 APPLETV-OBS6 完成，Done。
2026-12-28 pm（lead 決定 259、260、261、262）：第 251～254 列改一般，開 #1043～#1046；登錄第 262 列 DOC-NEED-LEAD-SCOPE #1047（3 個決定併 1 個 PR）、第 263 列 TD-QA-CLAUDE-P #1048、第 264 列 TD-CRED-BROWSER #1049。
2026-12-28 pm（qa）：第 246 列 #1031 qa PASS，Done。
2026-12-28 pm（qa）：第 242 列 #1023 qa PASS，Done。
2026-12-28 pm：第 256 列 #1038 合併（PR #1040，db1bf8d7），只改測試，Done；第 240 列修欄位裡的 |。
2026-12-28 pm（lead `lead-1037-guard-followup.md`）：登錄第 265 列 TD-REVIEW-GUARD-PR #1050，ready，本機 py 最優先。
2026-12-28 pm（platform-merge）：第 259 列 #1039 合併（PR #1041，3a098beb），Done。
2026-12-28 pm（coordinator）：第 265 列 #1050 派 swe-508。
2026-12-28 pm（lead `lead-1042-obs-reply.md`）：登錄第 266 列 DEF-UA-PER-OS #1052（高風險，等 #1035 合併）；第 249 列記 REQ-ATV-001 (c) 的改動；`accept-language` 維持 `en-US`。
2026-12-28 pm（platform-merge）：第 255 列 #1034 合併（e9814c1d）；第 262 列 #1047 改 ready；第 264 列 #1049 排在 #1036 後（display_guard 同檔）；第 265 列 #1050 不用 merge:hold。
2026-12-28 pm（coordinator）：第 262 列 #1047 派 swe-509。
2026-12-28 pm（triage，唯讀分頁轉交）：登錄第 267 列 DEF-NF-205000（需 lead，高風險，高優先）。
2026-12-28 pm（lead `lead-nf-205000.md`）：第 267 列 DEF-NF-205000 開 #1054，ready，本機 cargo 最優先。
2026-12-28 pm（coordinator）：第 267 列 #1054 派 swe-510。
2026-12-28 pm（platform-merge）：第 249 列 #1035 合併（d7ce2714），qa 待測；第 250 列 #1036、第 266 列 #1052 改 ready。
2026-12-28 pm（coordinator）：第 250 列 #1036 派 swe-511。
2026-12-28 pm（qa）：第 249 列 #1035 qa PASS，Done。
2026-12-28 pm（coordinator）：第 266 列 #1052 派 swe-512。
2026-12-28 pm（lead `r1054.md` 第 0 節）：登錄第 268 列 DEF-NF-MIDPLAY-RELOGIN（需 lead，低優先）。
2026-12-28 pm（lead `lead-midplay-relogin.md`）：第 268 列開 #1056（pending），#1054 合併後改 ready。
2026-12-28 pm（platform-merge）：第 265 列 #1050 合併（PR #1051，e3715df2），等 platform 用 `review_run.py` 驗收。
2026-12-28 pm（lead `lead-1053-followup.md`）：登錄第 269 列 TD-PRQUEUE-DEP-SOURCE #1057（等 PR #1053 PASS）。
2026-12-28 pm：PR #1053 PASS，第 269 列 #1057 改 ready（從它的分支開工，`merge:hold`）。
2026-12-28 pm（coordinator）：第 269 列 #1057 派 swe-513。
2026-12-28 pm（lead `r1036.md` 第 12 節）：第 251、252 列加 `release_with` 轉送與共用請求程式；第 251 列前提加 #1054。
2026-12-28 pm（platform-merge）：第 262 列 #1047 合併（PR #1053，e1e7de4e），Done；第 269 列不用 merge:hold；第 263 列的同檔前提達成。
2026-12-28 pm（platform）：第 265 列 #1050 驗收第 5 點通過，Done；第 255 列 #1034 驗收第 7 點 1/3。
2026-12-28 pm（lead `lead-midplay-relogin.md` 補充）：第 268 列 #1056 併進 PR #1055 review 的 2 點。
2026-12-28 pm（lead `lead-atv-start-release.md`）：登錄第 270 列 DEF-ATV-START-RELEASE #1062（等 PR #1058 合併，本機 cargo 優先）。PR #1058 已 PASS，第 264 列 #1049 改 ready（從它的分支開工，`merge:hold`）。
2026-12-28 pm（coordinator）：第 264 列 #1049 派 swe-514。
2026-12-28 pm（platform-merge）：第 267 列 #1054 合併（PR #1055，bd04747b），qa 待測；第 268 列 #1056 改 ready；第 251 列的 #1054 前提達成。
2026-12-28 pm（coordinator）：第 268 列 #1056 派 swe-515。
2026-12-28 pm（lead 決定 263）：登錄第 271 列 TD-REVIEW-RUN-BUDGET-FLOOR #1063，ready；第 263 列 #1048 加預算下限。
2026-12-28 pm（coordinator）：第 271 列 #1063 派 swe-516。
2026-12-28 pm（platform-merge）：第 250 列 #1036 合併（PR #1058，e480e0ba），qa 待測（要租約）；第 270 列 #1062、第 251 列 #1043 改 ready；第 264 列 #1049 不用 merge:hold。
2026-12-28 pm（qa）：第 267 列 #1054 qa PASS，Done；set-cookie 與 Disney+ 失效列位置交 lead。
2026-12-28 pm（lead `lead-nf-cookie-rotate.md`）：第 272 列 DEF-NF-COOKIE-ROTATE #1066 登錄（高風險，本機 cargo 優先，等 #1056 PASS）；第 273 列 UX-EXPIRED-ROW-TOP 登錄（design，等 sa 的 REQ）。
2026-12-28 pm（sa 7c1b3de8）：第 273 列 UX-EXPIRED-ROW-TOP 開 #1067，ready；範圍確認只有合併模式的首頁。第 274 列 Y-MEMBERS-OBS（qa）、第 275 列 Y-MEMBERS-ONLY 登錄（使用者的功能需求，唯讀分頁轉交）。
2026-12-28 pm（coordinator）：第 270 列 DEF-ATV-START-RELEASE #1062 派 swe-517（基底 origin/main）。
2026-12-28 pm（qa APPLETV-OBS7）：第 276 列 OBS7 Done。第 250 列 #1036 改 Redo（等 lead 修正段落）。第 251 列 #1043 改回 pending：和 #1062、#1036 Redo 同改 `src/appletv_play.rs`。
2026-12-28 pm：第 250 列 #1036 Redo 加 lead 補充 3，等 #1062 PASS（同檔），本機 cargo 優先。第 273 列 #1067 派 design-518（基底 origin/main）。
2026-12-28 pm（lead 補充 4）：第 250 列 #1036 Redo 的基底改成 #1062 合併後的 origin/main。
2026-12-28 pm（qa）：第 274 列 Y-MEMBERS-OBS Done，第 275 列 Y-MEMBERS-ONLY 等 sa 的 REQ。
2026-12-28 pm（sa REQ-YT-190～194）：第 275 列 Y-MEMBERS-ONLY 開 #1070，ready。變暗顯示的畫面拆成第 277 列 UX-MEMBERS-DIM（design，等第 275 列合併）。
2026-12-28 pm（sa b975c930）：第 275 列 #1070 的設定鍵改照 REQ（`yt_members_only`，lead 確認）。
2026-12-28 pm（platform）：第 255 列 #1034 驗收第 7 點通過，判 Done。第 263 列 #1048 的觀察期是 5 個 PR，現在 3 個，等第 4、5 個。
2026-12-28 pm（platform-merge）：第 269 列 #1057 合併（52005662），判 Done。
2026-12-28 pm（lead `lead-1064-followup.md`）：第 278 列 TD-REVIEW-RUN-BUDGET-NOTES #1071 登錄（py，等 #1063 合併）。第 273 列 #1067 照決定 186 等 PR #1068 PASS。
2026-12-28 pm（coordinator）：第 275 列 Y-MEMBERS-ONLY #1070 派 swe-519（基底 origin/main）。
2026-12-28 pm（platform-merge）：第 271 列 #1063 合併（cf65c1a1），判 Done。第 278 列 #1071 改 ready（py）。
2026-12-28 pm（coordinator）：第 278 列 #1071 派 swe-520（py，基底 origin/main）。
2026-12-28 pm（lead `lead-1065-followup.md`）：第 279 列 TD-HOOKS-DOC-COORD #1073 登錄（py，等 #1049 合併）。觀察第 2 點 lead 判定不處理。
2026-12-28 pm（platform-merge）：第 266 列 #1052 合併（75a7d872），判 Done。queue-home 第 35 列 #1060 改 ready。
2026-12-28 pm（platform-merge）：第 264 列 #1049 合併（45f6c069），等 qa 驗收。之後 qa 自己開關 9336～9339（決定 261）。第 279 列 #1073 改 ready（py）。
2026-12-28 pm（coordinator）：第 279 列 #1073 派 swe-521（py，基底 origin/main）。
2026-12-28 pm（qa）：第 264 列 #1049 qa PASS，判 Done。
2026-12-28 pm（lead `lead-1068-followup.md`）：第 280 列 DEF-NF-STICKY-NETWORK #1076 登錄（cargo，低優先，需 lead，等 #1056 合併）。備註第 2 點 lead 判定不處理。
2026-12-28 pm（platform-merge）：第 268 列 #1056 合併（2daf6734），等 qa。第 272 列 #1066、第 280 列 #1076 改 ready（從 origin/main）。第 273 列 #1067 合併 main 後繼續，不用 `merge:hold`。
2026-12-28 pm（coordinator）：第 272 列 #1066 派 swe-522（基底 origin/main）。
2026-12-28 pm（qa）：第 268 列 #1056 qa PASS，判 Done。
2026-12-28 pm（platform-merge）：第 278 列 #1071 合併（21c32045），判 Done。
2026-12-28 pm（lead `lead-1074-followup.md`）：第 277 列 UX-MEMBERS-DIM 驗收加 REQ-YT-194 (a)。第 281 列 TD-YT-MEMBERS-TESTS #1078 登錄（等 #1070 合併）。備註第 2、5、6 點 lead 判定不處理。
2026-12-28 pm（coordinator）：第 280 列 #1076 派 swe-523（基底 origin/main）。
2026-12-28 pm（platform-merge）：第 275 列 #1070 合併（7fede2ec），等 qa。第 277 列 UX-MEMBERS-DIM 開 #1081，ready（design）。第 281 列 #1078 排在第 277 列之後（同檔）。
2026-12-28 pm（platform-merge）：第 279 列 #1073 合併（51261b31），判 Done。
2026-12-28 pm（coordinator）：第 277 列 #1081 派 design-524（基底 origin/main）。
2026-12-28 pm（qa）：第 275 列 #1070 qa PASS，判 Done。新增第 282 列 Y-MEMBERS-OBS2（qa，低優先）：已登入頻道首頁分頁的會員區塊沒有徽章。
2026-12-28 pm（qa）：第 282 列 Y-MEMBERS-OBS2 Done。新增第 283 列 Y-MEMBERS-SHELF（等 sa 補 REQ-YT-190）。
2026-12-28 pm（lead `lead-members-obs2.md`）：第 283 列 Y-MEMBERS-SHELF 開 #1083，ready（只用標記 A，不用 `BADGE_COMMERCE`）。
2026-12-28 pm（platform-merge）：第 270 列 #1062 合併（3d731988），qa 等 #1036 Redo 合併後一起驗。第 250 列 #1036 Redo 改 ready（從 origin/main）。第 283 列 #1083 派 swe-525（基底 origin/main）。
2026-12-28 pm（lead 決定 264）：第 284 列 DOC-BUILD-OUT-VARTMP #1084 登錄（py，ready）。AGENTS.md 由 coordinator 改。
2026-12-28 pm（coordinator）：第 284 列 #1084 派 swe-526（py，基底 origin/main）。
2026-12-28 pm（platform `platform-1086-qa-note.md`）：第 283 列 #1083 的 qa 改驗 `UUMO` 播放清單頁；頻道首頁分頁不另開需求。
2026-12-28 pm（platform `platform-1080-obs.md`）：第 273 列 #1067 的 qa 加 grid 分區的確認（PR #1080 備註第 4 點）。
2026-12-28 pm（platform `platform-review-run-obs.md`）：review_run 觀察期滿（5 個 PR，沒有 NO_VERDICT、ERROR），第 263 列 #1048 TD-QA-CLAUDE-P 改 ready（py）。
2026-12-28 pm（coordinator）：第 263 列 #1048 派 swe-527（py，基底 origin/main）。
2026-12-28 pm（platform-merge）：第 273 列 #1067 合併（e24b7375），等 qa。
2026-12-28 pm（sa b526f586）：第 277 列 #1081 的 REQ-YT-193 (b) 補「下一部」與自動接續跳過會員專屬影片，qa 驗收加這一項。
2026-12-28 pm（lead `lead-1079-followup.md`）：第 285 列 DEF-NF-COOKIE-LOCK-FOLLOWUP #1089 登錄（cargo，低優先，需 lead，等 #1066 合併）。PR #1079 第 2、4 點 lead 判定不處理。
2026-12-28 pm（platform `platform-1085-note.md`）：第 284 列 PR #1085 的 nit 不另開任務（決定 264 保留舊規則，作用是清殘留）。
2026-12-28 pm（platform-merge）：第 272 列 #1066 合併（399e1f3c），等 qa（租約）。第 285 列 #1089 改 ready。
2026-12-28 pm（coordinator）：第 285 列 #1089 派 swe-528（基底 origin/main）。
2026-12-28 pm（architect `r1090.md` 第 5.1 節第 2 點、第 5.3 節）：第 263 列 #1048 的 Scope 加 `docs/workflow/release.md`。新增第 286 列 TD-PATROL-QAP #1091、第 287 列 TD-CLAUDE-RUN-SHARED #1092（py，等 #1048 合併）。
2026-12-28 pm：第 284 列 #1084 合併（b9933553），判 Done（review 的 nit 照先前判定不另開任務）。第 273 列 #1067 qa PASS，判 Done；首頁沒有 grid 分區，不開缺陷。
2026-12-28 pm（architect `arch-1091-tech.md`、`arch-1092-tech.md`）：第 286、287 列的 Scope 照技術段落更新；第 287 列 #1092 的前提加「#1091 合併」。
2026-12-28 pm（platform-merge）：第 283 列 #1083 合併（b3b48c4b），等 qa。
2026-12-28 pm（lead `lead-1087-fail-reply.md`）：新增第 288 列 Y-PLAYLIST-MEMBERS #1094（等 PR #1087 合併）、第 289 列 UX-SETTINGS-SHORT #1095（低優先，design）。第 281 列 #1078 排在第 288 列之後（同檔）。
2026-12-28 pm（qa）：第 272 列 #1066 qa PASS，判 Done。
2026-12-28 pm（lead `lead-1088-followup.md`）：第 250 列 #1036 Redo 的 qa 結果出來後，依條件開 TD-ATV-ASSETS-TESTS 或交 triage。
2026-12-28 pm（qa）：第 283 列 #1083 判 Done（沒有入口，以 CI 判定）。
2026-12-28 pm（platform-merge）：第 250 列 #1036 Redo 合併（68adaa19），等 qa（租約）。第 251 列 #1043 APPLETV-CATALOG 改 ready。
2026-12-28 pm（coordinator）：第 251 列 #1043 派 swe-529（基底 origin/main）。
2026-12-28 pm（platform-merge）：第 280 列 #1076 合併（38bf61e7），判 Done。
2026-12-28 pm（qa）：第 250 列 #1036 Redo 的 qa FAIL，判第 2 次 Redo，交 triage 與 lead。
2026-12-28 pm（lead `lead-atv-key-diag.md`）：新增第 290 列 DEF-ATV-KEY-DIAG #1096（ready，本機 cargo 優先，和 #1043 並行）。第 250 列 #1036 第 2 步等 #1043 合併。
2026-12-28 pm（coordinator）：第 290 列 #1096 派 swe-530（基底 origin/main）。
2026-12-28 pm（triage `APPLETV-PLAY-R2.md`）：第 290 列 #1096 的 log 範圍等 lead 決定 triage 的 2 點建議。qa「license 只送 1 次」不成立。
2026-12-28 pm（lead #1096 補充 1）：第 290 列的 log 多 2 項，Scope 不變。
2026-12-28 pm（lead `lead-1093-followup.md`）：第 291 列 DEF-NF-REFRESH-AFTER-LOGOUT #1097 登錄（低優先，需 lead，等 #1089 合併）。範圍外第 2 項 lead 判定不處理。
2026-12-28 pm（platform-merge）：第 285 列 #1089 合併（9f41e027），判 Done。第 291 列 #1097 改 ready。
2026-12-28 pm（coordinator）：第 291 列 #1097 派 swe-531（基底 origin/main）。
2026-12-28 pm（platform-merge）：第 277 列 #1081 合併（0dd00f3c），等 qa。第 288 列 #1094、第 289 列 #1095 改 ready。
2026-12-28 pm（coordinator）：第 288 列 #1094 派 swe-532（基底 origin/main）。
2026-12-28 pm（coordinator）：第 289 列 #1095 派 design-533（基底 origin/main）。
2026-12-28 pm（coordinator）：第 288 列 PR #1101 開了（另改 `src/browse.rs`，和 PR #1099 後合併的一方合併 main）。第 281 列 #1078 加設計文件第 3 節的更新。
2026-12-28 pm（qa）：第 277 列 #1081 qa PASS，判 Done。
2026-12-28 pm（lead `lead-1090-followup.md`）：新增第 292 列 TD-QA-RUN-FIXES #1103（py，需 lead，等 PR #1090 合併，qa-p 第 1 次執行前合併）。第 286 列 #1091 併入備註第 3 點。第 287 列 #1092 也等第 292 列。
2026-12-28 pm（coordinator）：第 289 列 PR #1102 開了。本機進行中的 6 個都在審查（PR #1090、#1098、#1099、#1100、#1101、#1102），沒有可以派的 cargo 或 py 項目。
2026-12-28 pm（platform-merge）：第 263 列 #1048 合併（1b3ba7c4）。第 286 列 #1091、第 292 列 #1103 改 ready（py，不同檔，可以並行）。qa-p 第 1 次起動等 #1103 合併。
2026-12-28 pm（coordinator）：第 292 列 #1103 派 swe-534（py，基底 origin/main）。
2026-12-28 pm（coordinator）：第 286 列 #1091 派 swe-535（py，基底 origin/main）。
2026-12-28 pm（platform `platform-1099-obs.md`、lead `lead-1099-followup.md`、coordinator）：第 251 列 PR #1099 FAIL 退回 swe-529。第 252 列加 3 項驗收（首頁只載入 1 次、重新登入後詳細頁載入完成、0a 實測）。第 253 列處理搜尋失敗的那一組，不另開。新增第 293 列 DEF-ATV-REFRESH-FIXES（低優先，需 lead，技術段落已寫，#1043 合併後開 issue）。第 286 列 PR #1104 開了。
2026-12-28 pm（coordinator）：第 292 列 PR #1105 開了。py 0/2，沒有可以派的項目（第 287 列等 #1091、#1103 合併）。
2026-12-28 pm（coordinator）：第 251 列 PR #1099 更新 head `dcf5905b`，等重審。cargo 0/2，第 252–254 列等 #1043 PASS。
2026-12-28 pm（coordinator）：第 292 列 PR #1105 更新 head `e6ad4c68`，等重審。cargo 0/2、py 0/2，沒有可以派的項目。
2026-12-28 pm（platform-merge）：第 290 列 #1096 合併（`c12d99f9`），等 qa；lead 先同意 1 次 Apple TV 租約。
2026-12-28 pm（platform `platform-1100-obs.md` 第 4 點）：新增第 294 列 UX-RELOGIN-SKIP-TEXT（低優先，等第 291、293 列合併與 sa 的 REQ 文字）。
2026-12-28 pm（sa `ed6eb1cf`）：第 294 列 REQ-MSV-085 補了登出後的文字，pm 確認「<服務> 已登出。」。開工條件剩第 291、293 列合併。
2026-12-28 pm（qa `docs/qa/DEF-ATV-KEY-DIAG.md`）：第 290 列 #1096 Done。第 250 列第 2 步等 lead 的技術段落與第 251 列合併。
2026-12-28 pm（platform `platform-1101-note.md`）：第 288 列 PR #1101 PASS。合併後 sa 改 REQ-YT-193 (b)，設計文件由第 281 列改，qa 加徽章位置的觀察。
2026-12-28 pm（platform-merge）：第 291 列 #1097 合併（`67bc0539`），Done。第 294 列剩第 293 列合併。
2026-12-28 pm（lead `lead-atv-obs8.md`、coordinator 補單）：新增第 295 列 APPLETV-OBS8（qa，ready，擋 #1036 第 2 步）。第 281 列 #1078 改 ready：從 PR #1101 的分支開工（PASS，`merge:hold`，決定 186）。py 沒有可以派的。
2026-12-28 pm（coordinator）：第 281 列 #1078 派 swe-536（基底 origin/Y-PLAYLIST-MEMBERS，merge:hold）。
2026-12-28 pm（platform `platform-1102-obs.md`）：第 289 列記下：下一個改 `src/browse_settings.rs` 的任務，驗收加 `a_low_window_scrolls` 比對完整按鈕文字。目前佇列沒有這樣的任務，pm 開下一個時加。
2026-12-28 pm（lead `lead-atv-diag2.md`、platform-merge、sa）：新增第 296 列 DEF-ATV-KEY-DIAG2（#1106，ready）。第 295 列 OBS8 加 2 項。第 288 列 #1094 合併（`2544d0ef`），等 qa。第 281 列 `merge:hold` 可以拿掉。
2026-12-28 pm（coordinator）：第 296 列 #1106 派 swe-537（基底 origin/main）。
2026-12-28 pm（qa `docs/qa/APPLETV-OBS8.md`）：第 295 列 OBS8 Done（第 2、6 項部分沒有記到，lead 決定是否再播）。第 250 列第 2 步等 #1106 的 qa。
2026-12-28 pm（lead `lead-obs8-decision.md`）：OBS8 不再播。H2 排除，第 250 列第 2 步改在 `mp4.rs`、`engine.rs`，不用等 #1043。第 296 列 #1106 加 lead 補充 1。
2026-12-28 pm（platform-merge）：第 289 列 #1095 合併（`c04e7d12`），等 qa。
2026-12-28 pm（coordinator）：第 286 列 PR #1104 更新 head `e545b294`，等重審。py 0/2 沒有可以派的。
2026-12-28 pm（coordinator）：第 281 列 PR #1107 開了，範圍外 1 行（`commands/browse.rs` 的接線）pm 同意。cargo 1/2，沒有可以派的。
2026-12-28 pm（qa、platform `platform-1105-obs.md`）：第 288 列 #1094 Done。新增第 297 列 TD-QA-RUN-NOTES（py，低優先，排在第 287 列之後）。
2026-12-28 pm（coordinator 補單）：第 251 列 PR #1099 重審 PASS。第 252 列 #1044 改 ready，從 `APPLETV-CATALOG` 分支開工（`merge:hold`）。第 253、254 列同改 Apple TV 目錄模組，等第 252 列（決定 192）。py 沒有可以派的。
2026-12-28 pm（coordinator）：第 252 列 #1044 派 swe-538（基底 origin/APPLETV-CATALOG，merge:hold）。
2026-12-28 pm（qa）：第 289 列 #1095 Done。
2026-12-28 pm（platform-merge、coordinator）：第 251 列 #1043 合併（`aa6524a4`），等 qa。第 293 列 #1109 開了，ready。第 252 列 `merge:hold` 可以拿掉。第 296 列 PR #1108 開了。
2026-12-28 pm（lead #1044 留言）：第 252 列選 A，review tab。第 293 列 #1109 改回 pending，等第 252 列合併後從 main 開工（同改 `appletv_login.rs`）。
2026-12-28 pm（platform-merge）：第 292 列 #1103 Done（`1ce8d80c`）。第 287 列剩第 286 列 #1091。第 263 列驗收 7 可以開始。
2026-12-28 pm（qa `docs/qa/APPLETV-CATALOG.md`）：第 251 列 #1043 Redo（排名稱在 `header.title`；卡片圖不選 `contentLogo`）。等第 252 列合併後從 main 開工。
2026-12-28 pm（coordinator）：第 252 列 PR #1110 開了，`AppleLicense::new` 的改動請 lead 在審查重點確認。cargo 0/2、py 0/2，沒有可以派的。
2026-12-28 pm（sa）：第 251 列 REQ-ATV-040 已補欄位路徑與卡片圖的規則，開工條件剩第 252 列合併。
2026-12-28 pm（platform-merge）：第 286 列 #1091 Done（`fe3c0442`）。第 287 列 #1092 改 ready。
2026-12-28 pm（coordinator）：第 287 列 #1092 派 swe-539（基底 origin/main）。
2026-12-28 pm（coordinator）：第 281 列 PR #1107 更新 head `69af0380`，等重審。
2026-12-28 pm（coordinator）：第 287 列 PR #1111 開了。cargo 0/2、py 0/2，沒有可以派的（第 297 列等 #1092 合併）。
2026-12-28 pm（platform-merge）：第 296 列 #1106 合併（`9eb2f744`），等 qa；lead 先同意 1 次 Apple TV 租約。
2026-12-28 pm（platform `platform-1110-obs.md`、coordinator 補單）：第 252 列 PR #1110 PASS，qa 加 3 項，第 4 點排在第 250 列第 2 步之後。第 251 列 #1043 Redo 與第 293 列 #1109 改 ready，都從 `APPLETV-DETAIL` 分支開工（`merge:hold`）。第 253、254 列等第 251 列（同改 Apple TV 目錄模組）。
2026-12-28 pm（coordinator）：第 251 列 #1043 Redo 派 swe-540（基底 origin/APPLETV-DETAIL，merge:hold）。
2026-12-28 pm（coordinator）：第 293 列 #1109 派 swe-541（基底 origin/APPLETV-DETAIL，merge:hold）。
2026-12-28 pm（platform-merge）：第 252 列 #1044 合併（`fad28d76`），等 qa。第 251、293 列 `merge:hold` 可以拿掉。
2026-12-28 pm（coordinator）：第 251 列 PR #1112 開了，`merge:hold` 可以拿掉。cargo 1/2，第 253、254 列等第 251 列（同檔），沒有可以派的。
2026-12-28 pm（platform-merge）：第 281 列 #1078 Done（`c4ffcea5`）。
2026-12-28 pm（coordinator）：第 293 列 PR #1113 開了。cargo 0/2、py 0/2，沒有可以派的。
2026-12-28 pm（coordinator）：第 293 列 PR #1113 更新 head `58298bf4`，等重審。
2026-12-28 pm（qa `docs/qa/DEF-ATV-KEY-DIAG2.md`）：第 296 列 #1106 Done。第 250 列第 2 步只等 lead 的段落。
2026-12-28 pm（lead `lead-1036-step2.md`）：新增第 298 列 DEF-ATV-PLAYLIST-KID（#1114，ready）與第 299 列 DEF-ATV-PAGE-PLAYABLES（一般，等第 298 列合併）。第 250 列等第 298 列。
2026-12-28 pm（coordinator）：第 298 列 #1114 派 swe-542（基底 origin/main）。
2026-12-28 pm（lead #1036 補充 1）：第 298 列 #1114 加 lead 補充 1。
2026-12-28 pm（platform PR #1112 nit）：第 253 列 #1045 驗收加 3 項（不另開任務）。
2026-12-28 pm（coordinator 補單）：第 251 列 PR #1112 PASS。第 253 列 #1045 改 ready，從 `APPLETV-CATALOG-redo` 分支開工（`merge:hold`）。第 254 列等第 253 列（同檔）。
2026-12-28 pm（coordinator）：第 253 列 #1045 派 swe-543（基底 origin/APPLETV-CATALOG-redo，merge:hold）。
2026-12-28 pm（platform-merge）：第 251 列 #1043 Redo 合併（`0203fc00`），等 qa。第 253 列 `merge:hold` 可以拿掉。
2026-12-28 pm（lead #1045 留言）：第 253 列驗收第 1 點只驗 `search`，開 PR 前等 OBS9。新增第 300 列 APPLETV-OBS9（qa，ready，不用租約）。
2026-12-28 pm（qa `docs/qa/APPLETV-OBS9.md`、coordinator）：第 300 列 OBS9 Done（`topResultsOnly=true`）。第 253 列可以開 PR。第 298 列 PR #1115 開了。
2026-12-28 pm（coordinator）：第 253 列 PR #1116 開了。cargo 0/2、py 0/2，沒有可以派的。
2026-12-28 pm（qa、coordinator）：第 251 列 #1043 Done。PR #1111、#1113 PASS。第 294 列 #1117、第 297 列 #1118 開了，ready（從 PASS 的分支開工，`merge:hold`）。
2026-12-28 pm（platform-merge、qa）：第 293 列 #1109 Done（`d12d0c5d`）。第 294 列 #1117 從 origin/main 開工。第 252 列 #1044 第 2 項不通過，交 triage。
2026-12-28 pm（coordinator）：第 294 列 #1117 派 design-544；第 297 列 #1118 派 swe-545（merge:hold）。
2026-12-28 pm（triage `docs/triage/DEF-ATV-EPISODES-PAGE.md`）：新增第 301 列 APPLETV-OBS10（qa，ready）與第 302 列 DEF-ATV-EPISODES-PAGE（等 OBS10 與 PR #1116）。第 254 列排在第 302 列之後。
2026-12-28 pm（coordinator）：第 297 列 PR #1119 開了（merge:hold）。py 0/2、cargo 1/2，沒有可以派的。
2026-12-28 pm（platform-merge）：第 287 列 #1092 Done（`5921ed4f`）。第 297 列 PR #1119 的 `merge:hold` 可以拿掉。py 沒有可以派的。
2026-12-28 pm（qa `docs/qa/APPLETV-OBS10.md`）：第 301 列 OBS10 Done。第 302 列等 triage 照 OBS10 更新交接單。
2026-12-28 pm（triage）：第 302 列 DEF-ATV-EPISODES-PAGE issue #1120 開了，等 PR #1116 PASS。
2026-12-28 pm（coordinator）：第 294 列 PR #1121 開了。cargo 0/2、py 0/2，沒有可以派的。
2026-12-28 pm（platform `platform-1116-note.md`）：第 253 列 PR #1116 PASS。第 302 列 #1120 改 ready（從 `APPLETV-SEARCH` 分支，`merge:hold`），加備註第 4 點。新增第 303 列 UX-MERGED-FILTER-ATV（備註第 1～3 點，等 sa 的 REQ 與第 253 列合併）。
2026-12-28 pm（platform `platform-1115-obs.md` lead 的決定）：新增第 304 列 DEF-ATV-SEEK-LOWRES（低優先，需 lead，#1036 Done 後開 issue）。`src/mp4.rs` 的 2 處過時註解併進下一個改它的任務。第 303 列的 REQ 只有 REQ-MSV-074。
2026-12-28 pm（sa）：第 303 列 REQ-MSV-074 已補，剩第 253 列合併。
2026-12-28 pm（coordinator）：第 302 列 #1120 派 swe-546（基底 origin/APPLETV-SEARCH，merge:hold）。
2026-12-28 pm（platform-merge）：第 253 列 #1045 合併（`48d391c4`），等 qa。第 302 列 `merge:hold` 可以拿掉。第 303 列改 ready（issue 待開）。
2026-12-28 pm：第 303 列 UX-MERGED-FILTER-ATV issue #1122 開了。
2026-12-28 pm（coordinator）：第 303 列 #1122 派 design-547（基底 origin/main）。
2026-12-28 pm（coordinator）：第 302 列 PR #1123 開了。第 254 列 #1046 等 PR #1123 PASS（同檔）。
2026-12-28 pm（qa）：第 253 列 #1045 Done。
2026-12-28 pm（platform-merge）：第 298 列 #1114 合併（`9a1b2942`），等 qa。第 299 列 #1124 開了，ready。
2026-12-28 pm（coordinator、platform `platform-1121-note.md`）：第 299 列 #1124 派 swe-548。第 294 列 PR #1121 PASS，文字已確認。新增第 305 列 UX-RELOGIN-SKIP-FOLLOWUP（低優先，等第 294 列合併）。
2026-12-28 pm（coordinator）：第 303 列 PR #1125 開了，範圍外 3 個檔 pm 同意。
2026-12-28 pm（platform-merge）：第 297 列 #1118 Done（`f8aa3acf`）。
2026-12-28 pm（swe #1124）：第 299 列 `sec-ch-ua` 等 lead 決定，PR 照常送審。
2026-12-28 pm（lead #1124）：第 299 列 `sec-ch-ua` 改在 PR #1126 補上，不另開任務。
2026-12-28 pm（platform-merge）：第 294 列 Merged（fd786ffd）；第 305 列 ready，issue #1127。
2026-12-28 pm（coordinator）：第 305 列派 design-549，issue #1127。
2026-12-28 pm（qa #1114）：第 298 列 Redo，senc 與 trun 樣本數不同，交 triage。
2026-12-28 pm（lead `lead-1114-multi-trun.md`）：新增第 306 列 DEF-MP4-MULTI-TRUN（#1128，ready）；第 298 列改 Done（修正有效）。
2026-12-28 pm（qa #1117）：第 294 列 Done。
2026-12-28 pm（coordinator）：第 306 列派 swe-550，issue #1128。
2026-12-28 pm（#1117 qa-p 被擋）：新增第 307 列 TD-QAP-FAKE-ENV（py，pending，需 architect）。
2026-12-28 pm（coordinator）：第 305 列 PR #1129 開了。
2026-12-28 pm（architect）：第 307 列 ready，issue #1130。
2026-12-28 pm（lead）：第 307 列併進 lead 補充 3 點，review tab。
2026-12-28 pm（coordinator）：第 307 列派 swe-551，issue #1130。
2026-12-28 pm（coordinator）：第 307 列 PR #1131 開了。
2026-12-28 pm（coordinator）：第 306 列 PR #1132 開了。
2026-12-28 pm（platform-merge）：第 303 列 Merged（66ce5284）。
2026-12-28 pm（qa-p #1122、lead #1124）：第 303 列 Apple TV 畫面交 qa；第 299 列租約併進 #1132 合併後的同 1 次。
2026-12-28 pm（qa #1122）：第 303 列 Done。
2026-12-28 pm（platform-merge）：第 299 列 Merged（e32c0879）。
2026-12-28 pm（lead #1128）：第 306 列 Apple TV 租約預先同意，PR #1132 合併後生效。
2026-12-28 pm（platform `platform-1123-triage2.md`）：新增第 308 列 DEF-ATV-SEARCH-EPOCH（低優先，pending，等第 254 列）。PR #1123 重審 PASS。
2026-12-28 pm：第 254 列 ready（PR #1123 PASS，決定 186）。
2026-12-28 pm（platform-merge）：第 305 列 Merged（89e25264）。
2026-12-28 pm（coordinator）：第 254 列派 swe-552，issue #1046。
2026-12-28 pm（platform-merge）：第 307 列 Merged（a08c903e）。
2026-12-28 pm：第 302 列 Merged（bccb3dff）；第 254 列 PR #1133 開了。
2026-12-28 pm（platform-merge）：第 306 列 Merged（3fdce1f5），Apple TV 租約生效。
2026-12-28 pm（qa #1120）：第 302 列 Done；第 252 列第 2 項通過。
2026-12-28 pm（qa-p #1127）：第 305、307 列 Done。
2026-12-28 pm（architect，使用者決定）：新增第 309 列 TD-QAP-HAIKU（py，ready，#1134）。
2026-12-28 pm（coordinator）：第 309 列派 swe-553，issue #1134。
2026-12-28 pm（qa 租約實測）：第 306 列交 triage（影片 bad NAL length）；第 299 列驗收 7 不通過，等 lead。
2026-12-28 pm（coordinator）：第 309 列 PR #1135 開了。
2026-12-28 pm（lead #1124）：第 299 列 Done。
2026-12-28 pm（triage DEF-MP4-MULTI-TRACK）：第 306 列 Done；新增第 310 列 DEF-MP4-MULTI-TRACK（pending，需 lead）。
2026-12-28 pm（lead）：第 310 列 ready，issue #1136。
2026-12-28 pm（coordinator）：第 310 列派 swe-554，issue #1136。
2026-12-28 pm（coordinator）：第 310 列 PR #1137 開了。
2026-12-28 pm（coordinator）：第 254 列 PR #1133 更新（eb55177f）。
2026-12-28 pm（lead #1136）：第 310 列 PR #1137 退回補 moof_tfdt、init_kid。
2026-12-28 pm（architect，決定 265）：新增第 311 列 TD-SWE-CLAUDE-P（ready，#1138）、第 312 列 TD-DRAFT-CLAUDE-P（#1139）、第 313 列 TD-DRAFT-CLAUDE-P2（#1140），後 2 列同檔排後面。
2026-12-28 pm（coordinator）：第 311 列派 swe-555，issue #1138。
2026-12-28 pm（coordinator）：第 310 列 PR #1137 更新（9fde8b47）。
2026-12-28 pm（platform-merge）：第 309 列 Merged（e31b50df）。
2026-12-28 pm（qa-p #893）：第 164 列 Done；新增第 314 列 UX-PAGEKEY-ROW-SNAP（pending，等 sa）。
2026-12-28 pm（sa 4f087c35）：第 314 列 ready，issue #1141。
2026-12-28 pm（coordinator）：第 314 列派 design-556，issue #1141。
2026-12-28 pm（lead 1137-obs）：第 304 列併進 PR #1137 review 備註。
2026-12-28 pm（coordinator）：第 314 列 PR #1143；第 311 列 PR #1142。
2026-12-28 pm：第 308 列 ready，issue #1144（決定 186）。
2026-12-28 pm（coordinator）：第 308 列派 swe-557，issue #1144。
2026-12-27 pm（qa YouTube 4 項，lead `lead-971-qa2.md`）：第 205、216、152 列 Done；第 163 列 Netflix 逐格等租約；新增第 316 列 TD-YTBG-LOAD-SLOW #1147（qa）、第 317 列 DOC-FRAMESTEP-WORDING #1148（py）。第 315 列 TD-QAP-EVIDENCE #1146 ready。
2026-12-27 pm（platform `platform-1143-note.md`）：第 314 列 PR #1143 PASS，新增第 318 列 #1149（等第 314 列合併）。第 143 列 #863 qa-p FAIL 的 2 項交 triage。
2026-12-27 pm（triage e5053a38，sa REQ-YT-182 (a)、REQ-YT-110）：第 143 列 #863 第 3 項通過；新增第 319 列 DEF-YT-HALT-ALIGN #1150（等第 314 列合併）；第 318 列改成等第 314、319 列。
2026-12-27 pm：第 158 列 #904 Done。qa-p haiku 觀察第 2 次（#863）不算漏判、誤判 3 項（lead `lead-qap-haiku-obs2.md`）；舊任務重驗起 qa-p 時用 `--brief` 附後來取代或增加的 REQ-ID。第 3 次是 #904。
2026-12-27 pm（lead `lead-qap-haiku-obs3.md`）：qa-p 第 3 次不計次。第 315 列 #1146 加 1 句（多次操作每次都寫）。驗收是單元測試時，起 qa-p 的角色把 CI 結果寫進 `--brief`。#863 互動實測交 qa（`pm-863-qa.md`，含 #904 詳細頁低負載重測）。
2026-12-27 pm（qa `UX-CSD-TITLEBAR-qa.md`）：#898 設定檔按鈕雙擊會最大化，交 triage；比對結果交 architect。
2026-12-27 pm（lead `lead-qap-haiku-obs1b.md`）：qa-p 第 1 次的比對，漏判 0，門檻次數仍是 1。新增第 320 列 TD-QAP-SCRIPT-DOC #1151（等第 315 列合併）。
2026-12-27 pm：第 163 列 Y-HOTKEYS #891 Done（qa 自己領 Netflix 租約，逐格通過，租約已歸還；帳號在 60000901 的位置變成約 36 s）。
2026-12-27 pm（triage 70823218）：新增第 321 列 DEF-CSD-BAR-DOUBLE #1152（ready，design）。
2026-12-27 pm（補單）：第 311～313、315、317、320 列的角色欄改成 `py`（`patrol.py` 照角色欄開頭算 py 名額）。第 260、316 列是 qa 的工作，狀態改成「等 qa」，不算 cargo ready。py ready：第 315 列 #1146、第 317 列 #1148。cargo ready：第 321 列 #1152。
2026-12-27 pm（qa `Y-SCROLL-PARITY-qa.md`）：#863 互動 qa 通過，#904 重測最大間隔 17.00 ms 通過。新增第 322 列 TD-FIXTURE-YT-PLAYLIST-LONG #1153（py ready）。
2026-12-27 pm（platform-merge）：第 254 列 #1046（fdb10d02）、第 310 列 #1136（b68a3fbf）、第 314 列 #1141（100c6354）Merged，issue 重開。lead 同意 #1136 的 Apple TV 租約（#1046 不在範圍）。第 319 列 #1150 改 ready。
2026-12-27 pm（lead #1136 補充 1）：第 254 列 #1046 的實播併進 #1136 的 Apple TV 租約第 5 步。
2026-12-27 pm（platform-merge）：第 308 列 #1144 合併 efb53991，Done。第 314 列 #1141 的 qa-p 已起動。
2026-12-27 pm：第 314 列 #1141 Done（qa-p haiku 第 4 次，UX-PAGEKEY-ROW-SNAP-20261227-104849）。
2026-12-27 pm（architect `arch-qap-haiku-obs4.md`）：qa-p 第 4 次 0 次，門檻次數仍是 1。第 320 列 #1151 加驗收 5（`NFVIEW_UI_LAYOUT=1`）。
2026-12-27 pm（lead #1046 留言）：#1136 租約第 1～4 步通過（等 qa 在各 issue 留言後 pm 判定）。第 254 列 #1046 改用列裡現有的片再領 1 次租約。
2026-12-27 pm（qa 1fc42f7e，Apple TV 租約 2 次）：第 250 列 #1036、第 254 列 #1046、第 270 列 #1062、第 310 列 #1136 Done。第 252 列 #1044 剩第 3 項。第 304 列請 lead 寫技術段落。接點跳 8 秒由 lead 交 triage。
2026-12-27 pm（sa c0ba393c）：REQ-ATV-043 照真實回應改，新增第 323 列 TD-ATV-UPNEXT-FIXTURE #1154（cargo ready）。
2026-12-27 pm（lead `lead-seek-lowres.md`）：第 304 列 DEF-ATV-SEEK-LOWRES 開 #1155，ready（cargo，需 lead，review tab）。
2026-12-27 pm（triage f5737f22）：新增第 324 列 DEF-ATV-LEAD-SHIFT（需 lead）。第 304 列 #1155 改 pending，等第 324 列合併（同檔，第 324 列影響較大）。`gain=0.06` 是記下的音量 6%，不是缺陷。
2026-12-27 pm（lead `lead-atv-lead-shift.md`）：第 324 列 DEF-ATV-LEAD-SHIFT 開 #1156，ready（cargo，需 lead，review tab）。合併後實測：Apple TV（lead 同意租約）與 Disney+（qa 自己領）。
2026-12-27 pm（qa `APPLETV-DETAIL.md` 第 8 節）：第 252 列 #1044 Done；第 0 季的單元測試併進第 323 列 #1154。
2026-12-27 pm（platform `platform-1077-note.md`）：PR #1077 PASS 的 2 點備註開第 325 列 DEF-DSN-GRID-TEXT #1157（本機線，等 PR #1077 合併）。
2026-12-27 pm：第 325 列 #1157 改 ready（PR #1077 合併 fab27aec）。
2026-12-27 pm（coordinator，使用者決定）：qa-p 維持 haiku，加第 315 列 #1146 的規則；觀察期再 1 次「沒有證據卻寫通過」就改回 sonnet。計數：沒有證據 1 次。
2026-12-27 pm（coordinator）：第 311 列 PR #1142 更新 706c3602。使用者決定 qa-p 維持 haiku，記在決定 260 補充 2（496f3f99）。本機名額 cargo 0/2、py 0/2，ready 見各列。
2026-12-27 pm：第 316 列 #1147 Done（波動，不交 triage）。
2026-12-27 pm（lead `lead-1142-followup.md`、architect `arch-1142-obs.md`）：第 311 列 PR #1142 PASS。新增第 326 列 TD-SWE-RUN-FOLLOWUP（等 architect 技術段落與第 311 列合併）。第 312 列 #1139 改 ready，照決定 186 從 origin/TD-SWE-CLAUDE-P 開工。之後的 issue 的 Scope 用 1 行 1 個檔的清單。
2026-12-27 pm（lead `lead-1142-followup.md` 補充 1）：第 326 列照補充 1；第 1 點不改 `scope_names()`。
2026-12-27 pm（architect 定稿，lead 補充 2）：第 326 列 TD-SWE-RUN-FOLLOWUP 開 #1158，等第 311 列合併。
2026-12-27 pm（platform-merge）：第 311 列 #1138 合併 887fd927。驗收 4 用第 317 列 #1148 跑 `swe_run.py`。第 312 列 #1139 基底改 origin/main。第 326 列 #1158 改 ready（swe tab）。
2026-12-27 pm（coordinator）：第 326 列 #1158 派 swe-558（py，swe tab）。
2026-12-27 pm（coordinator）：第 317 列 #1148 用 `swe_run.py` 起動（#1138 驗收 4）。第 312 列 #1139 排在第 326 列 #1158 後面（同檔，決定 192）。
2026-12-27 pm（coordinator）：第 324 列 #1156 派 swe-559（cargo）。
2026-12-27 pm（coordinator）：第 321 列 #1152 派 design-560（cargo）。
2026-12-27 pm（coordinator）：第 317 列 #1148 開 PR #1159。下一個 `swe_run.py` 任務是第 322 列 #1153（不是高風險，只改測試資料）。
2026-12-27 pm（coordinator）：第 322 列 #1153 用 `swe_run.py` 起動。`scope_names()` 只算 `.py` 與 `.md`，產生的 JSON 不在 `scope:`，已告知 architect。
2026-12-27 pm（architect、lead）：`swe_run.py` 只給 Scope 全是 `.py`、`.md` 的 py 任務，其他用 swe tab。第 326 列 #1158 補第 4 項。
2026-12-27 pm：第 322 列 #1153 `swe_run.py` NEEDS_WORK，請 coordinator 在同 1 個 worktree 開 swe tab 接手。
2026-12-27 pm：第 322 列 #1153 取消（PLfake3 已有 24 項，qa 測的是 PLfake2）。第 143 列 #863 的 Done 條件 2 改成測 PLfake3。
2026-12-27 pm（coordinator）：第 315 列 #1146 派 swe-562（py，swe tab）。
2026-12-27 pm（coordinator）：第 315 列 #1146 PR #1160。py 空 1 個名額，現在沒有 ready 的 py：第 312 列 #1139 等第 326 列 #1158，第 320 列 #1151 等 PR #1160 PASS（決定 186）或合併。
2026-12-27 pm（coordinator）：第 319 列 #1150 派 design-563（cargo）。
2026-12-27 pm（coordinator）：第 326 列 #1158 PR #1161；第 321 列 #1152 PR #1162；第 319 列 #1150 派 design-563。py 0/2：第 312 列 #1139 等第 326 列 PASS。
2026-12-27 pm：第 143 列 #863 播放清單通過，列間對齊不擴大到播放清單（REQ-YT-182 只有首頁）。第 323 列 #1154 派 swe-564（cargo）。
2026-12-27 pm（coordinator）：第 324 列 #1156 PR #1163。cargo 2/2（#1150、#1154），下一個 #1157。
2026-12-27 pm（coordinator）：第 325 列 #1157 派 swe-565（cargo）。
2026-12-27 pm（coordinator、platform `platform-1165-note.md`）：第 319 列 #1150 PR #1164；第 323 列 #1154 PR #1165，接受改 `appletv_catalog.rs`（驗收 5 在舊程式失敗）與第 0 季排最後，交 sa 補 REQ-ATV-041。#1044 第 3 項的判定依據更正（舊程式把第 0 季歸到第 1 季，#1165 修正）。cargo 1/2，沒有可派的項目。
2026-12-27 pm（sa ef593b91）：REQ-ATV-041 補第 0 季的 4 條規則與驗收 (5)，第 323 列 #1154 的 REQ 加 REQ-ATV-041。
2026-12-27 pm（coordinator）：第 325 列 #1157 PR #1166。cargo 0/2、py 0/2，沒有可派的項目（#1149 等 #1164，#1155 等 #1163，#1139 等 #1161，#1151 等 #1160）。
2026-12-27 pm（patrol 補單）：第 312 列 #1139 改 pending，前提第 326 列 #1161 還沒有判定（同改 `autoflow.md`、`hooks.md`）。cargo、py 都沒有可派的項目，名額空著（lead：不派填空的任務）。
2026-12-27 pm（platform-merge）：第 317 列 #1148 合併 03a37c0f，Done。第 311 列 #1138 驗收 4 的 start 到合併已完成，`--resume` 等第 1 個真的 FAIL（lead），維持 Merged。
2026-12-27 pm（platform `platform-1161-obs.md`，lead Reply）：PR #1161 PASS。第 312 列 #1139 改 ready（swe tab）。review 備註第 2 點的測試不開新任務，下次改 `swe_run.py` 通知的任務加進 Scope 與驗收（記在 backlog TD-SWE-RUN-FOLLOWUP）。
2026-12-27 pm（platform `platform-1162-note.md`）：PR #1162 review PASS。3 點 nit（`any_click` 是否含右鍵、全螢幕提早回傳不清紀錄、測試 panic 時留下暫存目錄）都只會少算雙擊或留下測試暫存檔，不開後續任務；記在 backlog，之後改到 `chrome_bar` 時一併處理。
2026-12-27 pm（coordinator）：第 312 列 #1139 派 swe-566（py，swe tab），基底 origin/TD-SWE-RUN-FOLLOWUP。
2026-12-27 pm（platform-merge）：第 326 列 #1158 合併 0a19b7b1，Done。第 312 列 #1139 不用 `merge:hold`。`claude` 升級後 `swe_run.py` 會 ERROR 停用，到 architect 探測通過、改 `PROBED` 為止；期間 py 任務由 coordinator 改派 swe tab。
2026-12-27 pm（lead `lead-1163-lease.md`）：PR #1163 備註第 1 點（約 55 ms）接受不開任務；第 2 點加進 qa 的 Disney+ 項目；Apple TV 租約預先同意 1 次，條件是合併且 release regress 和 main 相同。
2026-12-27 pm（coordinator）：第 312 列 #1139 PR #1167。第 313 列 #1140 等 PR #1167 PASS（同檔，決定 186），現在不派。cargo 0/2、py 0/2，沒有可派的項目。
2026-12-27 pm（architect `arch-r1167-structure.md` 第 4 節、lead `r1167.md` 第 2 節第 3 點）：第 312 列 #1139 合併後的驗收 3（真的 `triage`）另外記下；第 313 列 #1140 issue 加驗收 5（第 3.5 節 2 句）。
2026-12-27 pm（platform `platform-1165-note.md`）：PR #1165 PASS。pm 決定第 0 季只由使用者手動選，「下一季」不從一般季進到第 0 季。新增第 327 列 DEF-SPECIALS-NEXT #1168（cargo，等第 323 列合併）。交 sa 補進 REQ-ATV-041。
2026-12-27 pm（platform `platform-1164-note.md`）：PR #1164 PASS。pm 決定按鍵動畫途中離開時回來停在按鍵的目標列，併進第 318 列 #1149（驗收 7，Scope 加 `Scroll::halt`）。第 318 列改 ready。
2026-12-27 pm（sa ff2ffec2）：REQ-ATV-041 補規則 ⑤ 與驗收 (6)（第 0 季不當下一季），第 327 列 #1168 的依據。
2026-12-27 pm（coordinator）：第 318 列 #1149 派 design-567（cargo），基底 origin/DEF-YT-HALT-ALIGN。
2026-12-27 pm：還原 a3fb76ee 誤清空的 queue-local（寫檔前先讀的錯誤），內容取 a3fb76ee 的前 1 版加上其後的 2 行記錄。
2026-12-27 pm（platform-merge）：第 315 列 #1146 合併 b6edf27a，等驗收 4（architect 核對下 1 次 qa-p）。第 321 列 #1152 合併 b4a93dcc，qa-p 的 brief 是 `qap-brief-1152.md`。第 320 列 #1151 改 ready（py，swe tab）。
2026-12-27 pm（coordinator）：第 320 列 #1151 派 swe-568（py，swe tab），基底 origin/main。
2026-12-27 pm（coordinator）：第 320 列 #1151 PR #1169。cargo 1/2、py 0/2，沒有可派的項目（#1155 等 #1163，#1168 等 #1165，#1140 等 #1167 PASS）。
2026-12-27 pm（coordinator）：第 318 列 #1149 PR #1170（`merge:hold` 等 #1164）。cargo 0/2、py 0/2，沒有可派的項目。
2026-12-27 pm：第 324 列 #1156 PR #1163 已合併（505d1843）。第 304 列 #1155 改 ready（cargo）。#1156 的 qa 等 platform-merge 回報 release regress 結果。
2026-12-27 pm（coordinator）：第 304 列 #1155 派 swe-569（cargo），基底 origin/main。
2026-12-27 pm（補單）：第 323 列 #1154 合併 5ee7d91a，Done。第 327 列 #1168 改 ready（cargo）。py 沒有可派的項目（第 313 列 #1140 等 PR #1167 PASS）。
2026-12-27 pm（coordinator）：第 327 列 #1168 派 swe-570（cargo），基底 origin/main。
2026-12-27 pm（coordinator）：第 304 列 #1155 PR #1171（高風險，review tab）。cargo 1/2、py 0/2，沒有可派的項目（#1140 等 PR #1167 PASS）。
2026-12-27 pm（platform `platform-1167-note.md`、coordinator）：PR #1167 PASS；#1139 合併後的驗收 3 已記在第 312 列與 backlog（真的 `triage` 1 次）。第 313 列 #1140 改 ready（py，swe tab）。第 327 列 #1168 PR #1172。
2026-12-27 pm（lead Reply `platform-1167-obs.md`）：PR #1167 備註第 2～4 點併進第 313 列 #1140（Scope 加 `tools/hooks/review_guard.py` 的註解，驗收 6～8）。
2026-12-27 pm（architect `arch-1140-supp1.md`，lead Reply）：第 313 列 #1140 改照 architect 補充 1，取代 bc86adf4 的驗收 6～8：Scope 不加 `review_guard.py`，提示不改 `origin/main`。
2026-12-27 pm（coordinator、architect 補充 3）：第 313 列 #1140 派 swe-571（py，swe tab），基底 origin/TD-DRAFT-CLAUDE-P。issue 的「pm 補充 2」改照補充 3。
2026-12-27 pm（platform-merge）：第 324 列 #1156 合併 505d1843，交 qa（`pm-1156-qa.md`）。第 319 列 #1150 合併 50de7f6d，qa-p 用 `qap-brief-1150.md`。第 325 列 #1157 合併 f27b0b48，Done（不用 qa-p：只有 Windows 的文字，CI 含 windows）。第 323 列 #1154 已 Done。第 318 列 PR #1170 的 `merge:hold` 可以拿掉。
2026-12-27 pm（coordinator）：第 312 列 #1139 合併 cacd011e，重新開啟追蹤驗收 3，交 triage。第 313 列 #1140 PR #1173。cargo 0/2、py 0/2，沒有可派的項目。
2026-12-27 pm（qa 8079a292）：第 324 列 #1156 Done。Apple TV 的開頭位移修好（shift -10 s、dropped=0、max err 10.7 ms）。Disney+ 片頭區段的情形沒有測到，留到下次 Disney+ 實測順便看；lead 要求先補測時改回 Merged。
2026-12-27 pm（lead `lead-1156-qa.md`）：#1156 的 2 個未測項目不用補測，Done 確定。
2026-12-27 pm（triage `triage-1139-architect.md`）：第 312 列 #1139 驗收 3 完成，Done。觀察期的樣本選法（選還沒有 triage 交接單的缺陷）由 architect 決定。
2026-12-27 pm（qa-p #1152 PASS）：第 321 列 #1152 Done，第 162 列 #898 UX-CSD-TITLEBAR 一併 Done。這次 qa-p 是 #1146 合併後的第 1 次，等 architect 核對（#1146 驗收 4）。
2026-12-27 pm（lead Reply `platform-1169-obs.md`）：PR #1169 PASS。新增第 328 列 TD-QAP-SCRIPT-DOC2 #1174（py，swe tab，等第 320 列合併）。
2026-12-27 pm（architect obs5、決定 260 補充 3 a4f65223）：第 315 列 #1146 Done。qa-p 觀察期結束，維持 haiku；之後 1 次漏判或沒有證據寫通過，經 architect 確認後改回 sonnet。
2026-12-27 pm（lead Reply `arch-qap-obs-end-doc.md`）：第 328 列 #1174 Scope 加 `docs/process/autoflow.md` 第 4.6 節（觀察期改成決定 260 補充 3 的規則），驗收加第 3 項。
2026-12-27 pm（補單）：第 328 列 #1174 改 ready（py，swe tab），PR #1169 已 PASS，照決定 186 從它的分支開工。cargo 沒有可派的項目（第 258 列需 lead）。
2026-12-27 pm（coordinator）：第 328 列 #1174 派 swe-572（py，swe tab），基底 origin/TD-QAP-SCRIPT-DOC。
2026-12-27 pm（coordinator）：第 318 列 #1149 PR #1170 更新 head da20dcc5，`merge:hold` 已拿掉。cargo 0/2，沒有可派的項目（第 258 列需 lead）。
2026-12-27 pm（qa-p #1150 PASS）：第 319 列 #1150 Done，第 143 列 #863 Y-SCROLL-PARITY 一併 Done。qa-p 被拒的 2 個 Bash（`--version` 與改報告的 python）不影響判定，版本取自 log。
2026-12-27 pm（coordinator）：第 328 列 #1174 PR #1175。cargo 0/2、py 0/2，沒有可派的項目（第 258 列需 lead）。
2026-12-27 pm（lead Reply `platform-1171-obs.md`）：PR #1171 PASS。備註第 1 點（多 key 時 seek 的判斷）記成技術債，由 architect 登錄；第 2 點由驗收 3 的實測看 log。Apple TV 租約預先同意 1 次，交接 `pm-1155-qa.md` 等合併通知後送 qa。
2026-12-27 pm（platform `platform-1172-note.md`）：PR #1172 PASS。Netflix、Disney+ 的季名第 1 個數字是 0 時會被當成特別篇；目前沒有看過這種季名，不開任務，記在 backlog。
2026-12-27 pm（platform `platform-1173-obs.md`）：PR #1173 PASS。#1140 合併後的驗收 3 另外記下，交接 `pm-1140-acc3.md` 等合併後送出。
2026-12-27 pm（lead、architect Reply `platform-1173-obs.md`）：PR #1173 備註 3 點不開任務，architect 登錄成技術債 TD-4（`arch-techdebt.md`），下次改 `tools/draft_run.py` 的任務一起做。#1140 驗收 3 的交接 `pm-1140-acc3.md` 加錯的結論數、通知 architect、樣本選還沒有現成答案的。
2026-12-27 pm（補單）：cargo、py 沒有可派的項目（第 258 列等第 260 列 OBS2）。第 260 列 APPLETV-PROGRESS-OBS2 開 issue #1176，交 qa（不佔名額），完成後 lead 寫第 258 列的技術段落。
2026-12-27 pm（qa db16417b）：第 304 列 #1155 驗收 3 不通過（notrack，不是 nokey），維持 Merged，等 triage 與 lead。
2026-12-27 pm（lead `lead-1155-qa.md`）：第 304 列 #1155 照改過的驗收 3 判 Done。triage 低優先查 Apple TV 為什麼沒有比主檔低的 variant；是程式篩選的問題時，triage 寫修正交接單交 pm。
2026-12-27 pm（triage ef2e4e81）：新增第 329 列 DEF-ATV-LOWRES-ALT（cargo，低優先，需 lead）。Disney+ 同樣沒有低解析度檔，這次不開任務。
2026-12-27 pm（lead `lead-lowres-alt.md`、triage 提醒）：第 329 列 DEF-ATV-LOWRES-ALT 開 issue #1177，改 ready（cargo，低優先，review tab）。合併後 TD-5 的 Apple TV 租約由 lead 在審查重點或 PR 備註預先同意。
2026-12-27 pm（coordinator）：第 329 列 #1177 派 swe-573（cargo），基底 origin/main。
2026-12-27 pm（architect `arch-atv-lowres-alt.md`）：第 329 列 #1177 等 lead 選 A（擱置）或 B（先開 engine 任務）。決定以前 PR 不合併。
2026-12-27 pm（lead `lead-1177-park.md`）：第 329 列 #1177 擱置（做法 A）。issue 不關。swe-573 由 coordinator 關 tab。
2026-12-27 pm（coordinator）：第 329 列 #1177 swe-573 已關。worktree 有未提交的改動，清 worktree 時跳過這個。
2026-12-27 pm（補單）：PR #1169、#1170、#1172、#1175 已合併，第 320 列 #1151、第 318 列 #1149、第 327 列 #1168、第 328 列 #1174 Done。第 313 列 #1140 合併 307e2f18，重新開啟追蹤驗收 3。cargo、py 都沒有可派的項目。
2026-12-27 pm（qa f2b750f0）：第 260 列 #1176 Done。第 258 列 APPLETV-PROGRESS 交 lead 寫技術段落（`pm-atv-progress-tech.md`）。
2026-12-27 pm（lead `lead-atv-progress-tech.md`）：新增第 330 列 APPLETV-PROGRESS-OBS3 #1178（qa）。第 258 列等它與 lead 補第 3.3 節後開 issue。
2026-12-27 pm（architect `arch-draft-obs.md`、sa 98e0830e）：第 313 列 #1140 驗收 3 的 `debt` 完成，`structure` 等下 1 個高風險 PR。第 258 列的 REQ-ATV-030 已更新，第 330 列 OBS3 #1178 交 qa。
2026-12-27 pm（qa 605ba535）：第 330 列 #1178 Done。第 258 列交 lead 補第 3.3 節（`pm-atv-progress-33.md`）；`mediaLength` 的 56.211 s 來源未找到，由 lead 判斷。
2026-12-27 pm（lead `lead-atv-progress-tech.md`、sa 3977390c）：第 258 列 APPLETV-PROGRESS 開 issue #1179，改 ready（cargo，review tab）。
2026-12-27 pm（coordinator）：第 258 列 #1179 派 swe-574（cargo），基底 origin/main。
2026-12-27 pm（lead `lead-1179-supp2.md`）：第 258 列 #1179 Scope 加 3 個檔、算法改照網頁版 JS、驗收加 3 項。合併後的 qa 實測結果交 sa 更新 REQ-ATV-030 的 2 個已知差異。
2026-12-27 pm（sa 508ce150）：REQ-ATV-030 照 #1179 lead 補充 2 改，驗收 (14)～(17)。2 個 sa 預設（`hlsAssetDuration` 的捨入、log 加 `hls_s`）交 lead 確認（`pm-1179-sa-defaults.md`）。
2026-12-27 pm（lead Reply `pm-1179-sa-defaults.md`、sa 4b6317c5）：#1179 的 2 個 sa 預設 lead 確認：`hlsAssetDuration` 2 種來源都四捨五入，`progress sent` 那行加 `hls_s`。sa 與 swe-574 已收到。
2026-12-27 pm（coordinator）：第 258 列 #1179 PR #1180。cargo 0/2、py 0/2，沒有可派的項目。
2026-12-27 pm（lead `r1180.md` 第 6、8 節）：第 258 列 #1179 PR #1180 的 6 點判斷完；第 2 點交 sa；第 4 點等 triage 的交接單再開任務。
2026-12-27 pm（sa 98f7b43a）：REQ-ATV-030 加第 3 個已知差異（媒體結尾前 5 s 的 `vodEvent.playHeadInMilliseconds`），#1179 的 lead 第 2 點完成。
2026-12-27 pm（triage 234f21d9，lead `lead-atv-resume-cursor.md`）：新增第 331 列 DEF-ATV-RESUME-LEAD #1181（cargo，等第 258 列 #1179 合併）。
2026-12-27 pm（lead Reply `platform-1180-obs.md`）：PR #1180 PASS。重開時多送 1 次回報交 sa 加已知差異；`play-metadata/vod` 不回應的測試併進第 331 列 #1181。
2026-12-27 pm（sa ffc1f0e1）：REQ-ATV-030 加第 4 個已知差異（license 過期重開多送 1 次回報），驗收 (1) 補 1 句。
2026-12-27 pm（補單）：第 258 列 #1179 合併 606e27e5，交 qa（`pm-1179-qa.md`）。第 331 列 #1181 改 ready（cargo）。py 沒有可派的項目。
2026-12-27 pm（coordinator）：第 331 列 #1181 派 swe-575（cargo），基底 origin/main。
2026-12-27 pm（lead，issue #1181 留言）：第 331 列 #1181 Scope 加 3 個檔（選 A）。重開、重試與重新登入用播放器的位置，不加片頭。
2026-12-27 pm（coordinator）：第 331 列 #1181 PR #1182。cargo 0/2、py 0/2，沒有可派的項目。
2026-12-27 pm（platform `platform-1182-note.md`）：PR #1182 PASS。備註第 1 點（預告片 `start_s` 大於 0 時只多 1 行 log，seek 和 main 相同）、第 2 點（重新登入的測試是模擬的）不開任務，記在 backlog；第 4 點由 qa 實測確認。
2026-12-27 pm（platform-merge）：第 258 列 #1179 的 release regress pass=16 diff=0，lead 預先同意租約的 3 個條件都成立，qa 可以開始。
2026-12-27 pm（qa 9e2ae9ee）：第 258 列 #1179 實測不通過（nouser），維持 Merged，等 lead。補單：cargo、py 都沒有可派的項目。
2026-12-27 pm（lead `lead-atv-nouser.md`）：第 258 列 #1179 維持 Merged。DEF-ATV-NOUSER 交 triage（屬登入狀態，交接單到後 pm 標「需 lead」）。
2026-12-27 pm（triage d3d0653f）：新增第 332 列 DEF-ATV-NOUSER-OBS #1183（qa，需 lead）與第 333 列 DEF-ATV-NOUSER（cargo，需 lead）。交 lead（`pm-atv-nouser.md`）。
2026-12-27 pm（lead `lead-atv-nouser-tech.md`、`pm-atv-nouser.md` Reply）：第 332 列 #1183 擱置；第 333 列 DEF-ATV-NOUSER 開 #1184，ready（需 lead，review tab）。第 7 節 log 併進第 333 列。
2026-12-27 pm（coordinator）：第 333 列 DEF-ATV-NOUSER #1184 派給 swe-576，in-progress。
2026-12-27 pm（coordinator）：第 333 列 #1184 PR #1185 已開（只改 `src/appletv_login.rs`），review，等 lead 審查重點。
2026-12-27 pm（lead r1185 第 5 節第 3 點）：待併：下次改 `docs/usage.md` 的任務，把 Apple TV 登入的 2 行 log 範例（第 429 行 `login ok names=<數量>`、第 441 行 `--check` 的那行）改成 #1184 的新格式（加 `user=<yes/no>`，登入成功另加 `user_after_s`），不另開任務。
2026-12-27 pm（patrol 補單）：cargo 空 1、py 空 2，沒有可派的項目。第 329 列 #1177 擱置（TD-5 觸發條件未到），第 332 列 #1183 擱置（等第 333 列），第 333 列 #1184 PR #1185 審查中。backlog 的 Pending 列是 home、x1 或條件式（TD-AV-TRACE、Y-SHORTS-SHELF 等 qa 觀察第 180 列），architect 技術債 TD-2～TD-5 都是觸發條件未到。名額空著（lead：不派填空的任務）。
2026-12-27 pm（platform-merge）：第 331 列 #1181 合併（73e57415，regress pass=16 diff=0），#1181 重新開啟、merged。驗收 2 第 3 點要觀看狀態送出，和 #1179 (17) 一起等 #1184。review 備註第 1、2 點記在 backlog。
2026-12-27 pm（patrol 補單）：和上 1 次相同，沒有可派的項目（第 331 列等 qa、第 332 列擱置、第 333 列 PR #1185 合併中，技術債的觸發條件未到）。名額空著。
2026-12-27 pm（lead `lead-1181-bookmark.md`）：第 258 列 #1179 (17) 與第 331 列 #1181 驗收 2 合併成 2 次 omniplay 播放，lead 預先同意租約。等第 333 列合併與 `user=yes`，pm 再交 qa 1 份交接。`user=no` 時 2 次都不做，等 #1183。
2026-12-27 pm（patrol）：第 333 列 #1184 PR #1185 已合併（ed47efc1），#1184 重新開啟、merged。請 coordinator 安排使用者登入 1 次。cargo、py 沒有可派的項目，名額空著。
2026-12-27 pm（patrol 補單，出版期間的 10 次合併記 1 行）：cargo、py 都沒有可派的項目。等使用者執行 1 次 `omniplay login appletv`（第 333 列），第 258、331 列等 `user=yes`。名額空著。
2026-12-27 pm（platform-merge）：v0.26.0 出版完成（tag 86a89fd9），交 qa 出版驗收。
2026-12-27 pm（使用者需求，唯讀分頁轉達）：新增第 334 列 UX-MOCKUP-OVERLAY #1186（designer，只有文件），ready。使用者選定後 sa 寫 REQ，pm 開實作任務。
2026-12-27 pm（coordinator）：第 334 列 UX-MOCKUP-OVERLAY #1186 派給 designer-577，in-progress。
2026-12-27 pm（使用者補充需求，唯讀分頁轉達）：第 334 列 #1186 併入「滑過卡片時預覽並自動播放」（issue 內文 pm 補充 1，驗收第 7、8 項）。行為規則 5 點（停留時間、觀看紀錄（決定 252）、廣告（決定 71）、會員專屬、節流）等示意稿選定後由 sa 寫 REQ，廣告與觀看紀錄請 lead 確認。
2026-12-28 pm（lead，唯讀分頁轉達）：coordinator 不在線。暫停開新的 swe、designer tab 與建 worktree，等 coordinator 回來；pm 只直接 prompt 已開的 tab（designer-577 #1186）處理它手上的 issue。開 PR 後 tab 先留著。`omniplay login appletv`（#1184）由 lead 直接告訴使用者。#1186 示意稿加使用者指定的預覽規格（pm 補充 2）與背景卡片資訊的觀感（triage：不是缺陷）。
2026-12-28 pm（使用者回饋，lead Reply）：新增第 335 列 UX-WINDRAG-FS（pending，等 sa 改 REQ-PLAY-044）。DEF-BACK-SHRINK 驗收 3 作廢（lead）。
2026-12-28 pm（sa `sa-fullscreen-drag.md`）：第 335 列改名 UX-FULLSCREEN-DRAG（和 REQ 的里程碑相同），開 #1187。等 architect 確認 Scope，coordinator 回來後派。
2026-12-28 pm（architect `arch-1187-scope.md`）：第 335 列 #1187 Scope 改成 `src/ui.rs`、`src/browse.rs`（拿掉 `window_state.rs`），跨模組，1 個任務，ready。coordinator 回來後派。REQ-PLAY-044 驗收的「取消最大化 1 次」交 sa 改。
2026-12-28 pm（coordinator）：coordinator 回來。第 335 列 #1187 派給 swe-578，in-progress。
2026-12-28 pm（coordinator）：第 335 列 #1187 PR #1188（`src/ui.rs`、`src/browse.rs`，+231 −93），review。swe-578 清理時誤停共用的 nftest（20:43:43，20:44 重啟），交 triage 查。
2026-12-28 pm（platform `platform-1188-ask.md` 第 2 點）：待併：`docs/usage.md` 第 2125、2132、2566、2567 行附近的「全螢幕與最大化不拖動」是舊規則。和 #1184 的 Apple TV 登入 log 範例（第 429、441 行）一起，#1188 合併後開 1 個 py 文件任務改 `docs/usage.md`。
2026-12-28 pm（triage 8c34ba4b）：新增第 336 列 DEF-HEADLESS-STOP #1189（py 名額，swe tab），ready。
2026-12-28 pm（coordinator）：第 336 列 #1189 派給 swe-579，in-progress。
2026-12-28 pm（coordinator）：第 336 列 #1189 PR #1190（3 個檔，+10 −4），review。共用的 nftest、nftest-x11 沒有被停。cargo、py 沒有可派的項目。
2026-12-28 pm（patrol）：PR #1188（1918f13e）、#1190（f2df058e）合併，#1187、#1189 重新開啟、merged，第 335、336 列等 qa。新增第 337 列 DOC-USAGE-DRAG-ATV #1191（py，swe_run），ready。
2026-12-28 pm（coordinator）：第 337 列 #1191 派給 swe-580（swe_run），in-progress。
2026-12-28 pm（coordinator）：#1191 的 swe_run 因 API 額度不足（billing_error）失敗，改派 swe tab（swe-580）。額度補上前，py 任務一律標 swe tab。review_run、qa_run、draft_run 也用同一個 API key，可能一樣失敗。
2026-12-28 pm（lead `lead-api-billing.md`）：API 額度補回前，review_run、swe_run、qa_run、draft_run 改用 tab 或各角色自己做。#1187 驗收 2 交 qa 自己實測。#1140 驗收 3 的 draft_run 試跑（report、structure、req）等額度補回。pm 的草稿自己寫。
2026-12-28 pm（coordinator）：第 337 列 #1191 PR #1192（只改 `docs/usage.md`，+10 −6），review。cargo、py 沒有可派的項目。
2026-12-28 pm（qa）：第 335 列 #1187 驗收 2 通過。驗收 3 請使用者確認。
2026-12-28 pm（patrol）：第 337 列 #1191 合併（42baa25e），pm 核對驗收 3 項，Done。
2026-12-29 pm（出版期間的補單合併記 1 行）：cargo、py 都沒有可派的項目，名額空著。交 qa 做第 180 列 Y-SHORTS-OBS（`pm-shorts-obs.md`，使用者「繼續開發功能」）。
2026-12-29 pm（lead `lead-interim-dispatch.md`）：coordinator 不在線時，由 pm 暫代派工（worktree、tab、`tasks/inflight.md`）。coordinator 回來時交還。
2026-12-29 pm（platform-merge）：v0.27.0 出版完成（tag 1b617f9c），交 qa 出版驗收。
2026-12-29 pm（qa）：第 180 列 Y-SHORTS-OBS 完成，交 sa 寫 Y-SHORTS-SHELF 的 REQ（第 1 版範圍見 `pm-shorts-req.md`：用中性圖示、按卡片用展開卡播放、不做直式連播與卡片選單）。
2026-12-29 pm（sa `sa-shorts-req.md`）：新增第 338 列 Y-SHORTS-SHELF #1193（design，cargo），ready。pm 確認 sa 的 2 項：區塊照 rowIndex × 2 張放；鍵盤上下換列、左右在 5 張間移動。等 platform-merge push main（REQ b174ae95 還沒在 origin）再建 worktree。
2026-12-29 pm（暫代派工）：第 338 列 #1193 派給 design-581（w1A:p1J2，基底 origin/main d13f0fe5），in-progress。
2026-12-29 pm（platform `platform-1194-note.md`）：第 338 列 #1193 PR #1194 review PASS。pm 關 design-581 的 tab（agent_close）。備註第 1 點（觀看頁頻道名稱空白）交 triage，第 2 點（接續頁）合併後排 qa 觀察，第 3 點寫進合併後的 qa 交接。
2026-12-29 pm（triage 67b6c7cd，暫代派工）：新增第 339 列 DEF-YT-WATCH-CHANNEL #1195，從 #1194 的分支開工（決定 186），派給 swe-582（w1A:p1J4），in-progress。
2026-12-29 pm（patrol，暫代派工）：PR #1194 合併（eeb9cd5c），#1193 重新開啟、merged，交 qa。PR #1196（#1195）已開，pm 關 swe-582 的 tab；#1194 已合併，`merge:hold` 的前提已滿足。
2026-12-29 pm（qa）：第 338 列 #1193 驗收 2、3 通過，區塊位置不符交 triage。接續頁沒有 Shorts，交 sa 改 REQ-YT-201 (e)（`pm-shorts-201e.md`）。
2026-12-29 pm（triage DEF-YT-SHORTS-ROW）：新增第 340 列（pending，等 sa 改 REQ-YT-201 (b)）。triage 第 4 節的 qa 觀察不排（修正後的 `row_index=` log 就能確認）。第 338 列 #1193 等這列修好後一起判 Done。
2026-12-29 pm（sa）：第 340 列 DEF-YT-SHORTS-ROW 開 #1197，ready。#1196 已在 origin/main（c3bc75be）。sa 的 REQ 與 triage 交接單還沒 push，請 platform-merge push 後建 worktree。
2026-12-29 pm（暫代派工）：第 340 列 #1197 派給 swe-583（w1A:p1J5），in-progress。第 339 列 #1195 合併（c3bc75be），重新開啟、merged，等 qa。
2026-12-29 pm（qa）：第 339 列 DEF-YT-WATCH-CHANNEL #1195 done（驗收 3、4 通過；驗收 4 用已登入的首頁）。
2026-12-29 pm（platform 1198、lead 1196）：第 340 列 PR #1198 PASS，review。新增第 341 列 DOC-SHORTS-DESIGN-ROW #1199（swe-584）、第 342 列 TD-MERGE-BASE-MAIN #1200（swe-585，lead 技術段落），都是 py，in-progress。
2026-12-29 pm（patrol）：第 341、342 列的角色欄改成「py（swe tab）」，patrol 才算成 py 名額（原本寫 swe，算成 cargo）。
2026-12-29 pm（看門狗）：第 341 列 PR #1201、第 342 列 PR #1202 已開，swe-584、swe-585 已關，review。
2026-12-29 pm（platform-merge）：第 340 列 #1197 合併（3b0f89ab，PR #1198），重新開啟、merged，等 qa。
2026-12-29 pm（qa）：第 340 列 DEF-YT-SHORTS-ROW #1197 done（驗收 3、4 通過，用已登入的首頁）。第 338 列 Y-SHORTS-SHELF #1193 一起 done。
2026-12-29 pm（platform-merge）：第 342 列 TD-MERGE-BASE-MAIN #1200 合併（50fc3970，PR #1202），驗收是單元測試，pm 判定 done。
2026-12-29 pm（patrol）：第 341 列 DOC-SHORTS-DESIGN-ROW #1199 合併（150b8e56，PR #1201），pm 核對文件後 done。v0.28.0 出版條件交 qa。
2026-12-29 pm（qa）：第 336 列 DEF-HEADLESS-STOP #1189 done（合併後的檢查 3 項通過）。

| 343 | Y-SUBS-LANG | swe | `src/ui.rs`、`src/player_menu.rs`、`src/player_next.rs`、`src/youtube_subs.rs`、`src/youtube_open.rs`、`src/browse.rs`、`src/bin/omniplay/commands/yt_play.rs`、`src/bin/omniplay/commands/play.rs` 等 14 個 | merged（PR #1204 合併 6e49d32a，swe-586 已關）。qa 部分完成：REQ-YT-210 (4)(5)、211 (4)、212 (6) 待 qa（#1203 OPEN）| #1203 | — |
| 344 | Y-SUBS-CARRY-OFF | swe | `src/player_next.rs`、`src/browse.rs`、`src/ui.rs`、`src/youtube_open.rs`（只補 carry 的參數） | merged（PR #1211 合併 cc2510db，驗收 5 已交 qa） | #1210 | — |
| 345 | DEF-NF-PROFILE-500 | swe | `src/catalog.rs`（診斷時只加 log） | 等使用者重現（不佔名額；內容照 triage `docs/triage/DEF-NF-PROFILE-500.md` 第 4 節，重現前不改程式）：Netflix 切換設定檔回 500 | — | — |
| 346 | Y-SUBS-REMEMBER | swe（swe tab） | `src/settings.rs`、`src/ui.rs`、`src/player_menu.rs`、`src/youtube_open.rs` 等 14 個（architect 4.1） | merged（PR #1212 合併 21442d92，swe-590 已關）：字幕選單選過的語言或「關閉」記住。驗收 4、14 已交 qa| #1205 | — |
| 347 | DEF-YT-EXPAND-CHANNEL | swe | `src/browse.rs`、`src/browse_youtube_watch.rs` | merged（PR #1208 合併 daa3bdc6，swe-587 已關）：展開卡的資訊列用回應的頻道名稱（REQ-YT-150 (c)、(4)） | #1206 | — |
| 348 | DEF-YT-BAR-TITLE | swe | `src/browse.rs`、`src/youtube_open.rs`（只改註解） | done（PR #1209 合併 7c82af21；qa 驗收 5 PASS，docs/qa/DEF-YT-BAR-TITLE.md，1a686892）| #1207 | — |
2026-12-29 pm（暫代派工）：第 343 列 Y-SUBS-LANG #1203 派給 swe-586（w1A:p1J9，opus）。
2026-12-29 pm（sa 2eb93bc7）：新增第 344 列 Y-SUBS-CARRY-OFF（REQ-YT-212 (c)，PR #1204 規格問題的後續任務）。等 #1204 合併後派，不佔名額。
2026-12-29 pm（coordinator）：第 343 列 Y-SUBS-LANG #1203 的 PR #1204 更新到 1167a48c（補測試，+196 −17），swe-586 已關。改 review，cargo 名額空出。
2026-12-29 pm（coordinator）：第 343 列 Y-SUBS-LANG #1203 的 PR #1204 第 2 次 FAIL 後，swe-586（opus）更新到 9c6a96b3（+383 −79，5 個檔）。review 中，swe-586 已關。
2026-12-29 pm（lead）：第 343 列 #1203 PR #1204 第 2 次 FAIL 的理由是作者的錯（5 項，不交 sa）。platform 照 autoflow 4.1 比對重審，作者 swe-586（opus）補覆蓋表後再送審。第 3 次 FAIL 時 lead 與 architect 決定是否拆 PR。
2026-12-29 pm（coordinator）：第 343 列 #1203 的 PR #1204 head 更新為 b78b4917（main 合併，無衝突，MERGEABLE）。等 platform 重審，尚未合併。
2026-12-29 pm（triage)：新增第 345 列 DEF-NF-PROFILE-500，根因未定，等使用者重現。不派工。
2026-12-29 pm（triage bc5236b8 補充）：第 345 列 DEF-NF-PROFILE-500 更新：所有真的切換請求都回 500，#1 是目前設定檔（沒送請求）。假設 C 的可能性降低。#3～#5 的 log 還沒有，仍等使用者重現。不派工。
2026-12-29 pm：新增第 346 列 Y-SUBS-REMEMBER #1205（pending），等 PR #1204 合併後派。
2026-12-29 pm：新增第 347 列 DEF-YT-EXPAND-CHANNEL #1206（ready，cargo）。19.png 的 1、2、4 項交 #1186；第 3 項「YouTube」字樣等 sa 確認 REQ-UX-020。
2026-12-29 pm：新增第 348 列 DEF-YT-BAR-TITLE #1207（ready，cargo）。
2026-12-29 pm（coordinator）：第 347 列 #1206 派給 swe-587，in-progress。第 348 列 #1207 等 #1206 有 PR 後派（同檔 browse.rs）。
2026-12-29 pm（coordinator）：第 348 列 #1207 派給 swe-588，從 #1206 的分支（b468c8f8）開工，in-progress。PR 的 base 維持 main。
2026-12-29 pm（coordinator）：第 347 列 #1206 PR #1208（b468c8f8，只改 browse.rs，+84 −4），swe-587 已關，review。第 348 列 #1207 的 swe-588 基底是 b468c8f8，#1208 合併後拿掉 merge:hold。
2026-12-29 pm：PR #1204（#1203 Y-SUBS-LANG）已合併 6e49d32a。第 344 列 Y-SUBS-CARRY-OFF 與第 346 列 Y-SUBS-REMEMBER 改成 ready（cargo）。兩者都改 player_next、ui、browse，要分開派（同檔）。
2026-12-29 pm（coordinator）：第 348 列 #1207 PR #1209（1fe198bd，base main，merge:hold），swe-588 已關，review。
2026-12-29 pm（coordinator）：第 344 列 #1210 派給 swe-589，in-progress。第 346 列 #1205 等本 PR 開出來再派（同檔）。
2026-12-29 pm（coordinator）：第 346 列 #1205 派給 swe-590，從 #1210 的分支（d76d0dc8）開工，in-progress。PR 的 base 維持 main。
2026-12-29 pm（coordinator）：第 344 列 #1210 PR #1211（d76d0dc8，base main，改 player_next、ui、browse，+148 −15），swe-589 已關，review。#1211 合併後拿掉 #1205 的 merge:hold。
2026-12-29 pm（platform-merge）：PR #1204（#1203 Y-SUBS-LANG）合併 6e49d32a，不跑 regress。PR #1208（#1206）head 更新 763fbf01（main 合併，cargo check 通過），等 platform 重審。#1209（#1207）依賴 #1208，#1208 合併後 lead 移 hold。
2026-12-29 pm（coordinator）：第 346 列 #1205 PR #1212（af63ad21，base main，merge:hold），swe-590 已關，review。PR 有 15 個檔，多的 src/player_next.rs 來自 #1211 的 stacked commit，#1211 合併後會剩 14 個檔。
2026-12-29 pm（coordinator 更正）：PR #1212 對 main 是 15 個檔（src/player_next.rs 來自 #1211 的 d76d0dc8）。PR #1209（#1207）對 main 也含 #1208 的改動，#1208 合併後才剩自己的檔。以合併後的 diff 為準。
| 349 | DEF-NF-205064 | swe（高風險，需 lead） | `src/msl.rs`、`src/netflix.rs`（只加測試） | merged（PR #1218 合併 306d098a，swe-591）：205064 不再觸發背景更新登入。4.2（205064 根因）等證據，見 triage DEF-NF-205064| #1213 | — |
| 350 | Y-SHORTS-PAGING | design | `docs/design/Y-SHORTS-PAGING.md`（新）、`src/youtube_catalog.rs`、`src/browse_youtube.rs`、`src/browse.rs`（只改 Shorts 的左右鍵） | done（PR #1219 合併 5834f3d4；qa 驗收 2～7 PASS，docs/qa/Y-SHORTS-PAGING.md（c83896b6））。驗收 1（≤5 張）未實測，由 cargo test shorts_shelf_of_three_has_no_arrows 涵蓋（pm 判定）| #1214 | — |
| 351 | Y-HOME-GRID-MOCK | designer（只有文件） | `docs/design/Y-HOME-GRID-MOCK.html`、`docs/design/Y-HOME-GRID-MOCK.md` | done（併入第 334 列 #1186，2026-12-29 pm：使用者回饋 5 版作廢，改 1 套 YouTube 式示意稿，清單與詳細頁一起畫）| #1186 | — |
| 352 | Y-LIVE-OBS | qa（只有文件） | partial | partial（#1217 留言，docs/qa/Y-LIVE-OBS.md；停止條件成立，轉 lead） | #1217 | — |
| 353 | Y-COPY-LINK-OBS | qa（只有文件） | partial | partial（#1220 留言，docs/qa/Y-COPY-LINK-OBS.md；youtu.be 格式，轉 sa；65 s 未完成） | #1220 | — |
| 356 | Y-LIVE-OBS2 | qa（只有文件） | `docs/qa/Y-LIVE-OBS2.md`（新） | ready（前置，lead 2026-12-31） | #1224 | — |
| 357 | Y-LIVE-ENGINE | swe（高風險，需 lead） | `src/nfsource.rs`、`src/engine.rs` | merged（PR #1226，6f8f2687，2027-01-01）| #1225 | 356 |
| 358 | Y-LIVE-SABR | swe（高風險，需 lead） | `src/youtube_sabr.rs`、`src/youtube_media.rs`、`src/youtube_play.rs` | merged（PR #1228，3477d4e1，2026-12-31；待 qa 與 lead 實測） | #1227 | 357 |
| 359 | DEF-YT-COOKIE-PARTIAL | swe（高風險，需 lead） | `src/youtube_login.rs`、`src/youtube_play.rs`、`src/browse_youtube.rs` | review（PR #1230，head 95a226cd，swe-597 修 FAIL 後重審；審查重點 lead，高風險，review tab） | #1229 | — |
| 360 | DEF-YT-COOKIE-DOCS | py（文件） | `docs/usage.md`、`docs/youtube/plan.md` | pending（等 PR #1230 合併後才派；REQ-YT-025 已由 sa 改，不在本單） | #1231 | PR #1230 |
| 354 | Y-MOCK-OVERLAY-HOVER | designer（只有文件） | in-progress| in-progress（designer-594，coordinator 派在本機線 designer，worktree `../wt/Y-MOCK-OVERLAY-HOVER-designer-594/`，基底 origin/main）。只有文件| #1221 | — |
| 355 | DEF-GH-RATELIMIT | swe（高風險，需 lead） | in-progress | merged（PR #1223，85494c89）；daemon-reload 與 timer 的 NEXT 分鐘已確認（#1222，2027-01-01 00:17）；24 h 失敗次數待 pm 確認（2026-12-31 16:00 起 journal 68 行，無 fail/403/rate/error） | #1222 | — |

2026-12-29 pm：新增第 349 列 DEF-NF-205064 #1213（4.1 分類修正，ready，cargo，高風險 1、2 項，review tab）。4.2 根因不開任務。
2026-12-29 pm：第 349 列 #1213 暫不 ready。triage 第 8 節更正：is_login_refused 只有 browse.rs 第 395 行，握手的 205064 會顯示「請檢查網路」，等 lead 決定。
2026-12-29 pm：第 349 列 #1213 改回 ready。lead 最新版：握手 205064 顯示 NO_CONNECTION，訊息不改，browse.rs 第 395 行唯一呼叫端，Scope 不變。
2026-12-29 pm：第 344 列 PR #1211 已合併（cc2510db），改為 merged。第 346 列 #1212 的依賴已滿足，merge:hold 已不在 PR（coordinator 拿掉）。
2026-12-29 pm：第 347 列 PR #1208 已合併（daa3bdc6），改為 merged。第 348 列 PR #1209 的 merge:hold 已拿掉。
2026-12-29 pm：第 346 列 PR #1212 已合併（21442d92），改為 merged。
2026-12-29 pm：新增第 350 列 Y-SHORTS-PAGING #1214（design，cargo），ready。sa REQ d6e27033（分頁箭頭，不橫向捲動；左右鍵停住不循環），pm 確認範圍。空的 cargo 名額給這一項。
2026-12-29 pm（唯讀分頁轉達，使用者需求）：新增第 351 列 Y-HOME-GRID-MOCK #1215（designer，只有文件），ready。列表 3 欄格狀取代 REQ-YT-180，獨立於 #1186（pm 判斷）。預覽與展開卡位置要和 #1186 一致或寫出理由。
2026-12-29 pm：第 351 列 #1215 併入第 334 列 #1186（使用者回饋：5 版作廢，改 1 套 YouTube 式示意稿）。#1215 關閉。
2026-12-29 pm（architect `arch-yt-live.md`）：新增第 352 列 Y-LIVE-OBS #1217（qa，只有文件），ready。Y-LIVE-ENGINE、SABR、UI 等觀察結果後再開。
2026-12-29 pm：第 348 列 PR #1209 已合併（7c82af21），改為 merged。驗收 5 已交 qa。
2026-12-29 pm：第 348 列 DEF-YT-BAR-TITLE #1207 驗收 5 PASS（1a686892），改為 done。
2026-12-29 pm（coordinator）：第 349 列 #1213 派給 swe-591，in-progress。
2026-12-29 pm（coordinator）：第 350 列 #1214 派給 design-592，in-progress。
2026-12-29 pm：第 334 列 #1186 使用者確認「用這一套」（PR #1216）。sa 寫 REQ，pm 再開實作任務。
2026-12-29 pm（coordinator）：第 350 列 #1214 PR #1219 開，review。
2026-12-29 pm：第 334 列 PR #1216 已合併（b72be72c），改為 merged。
2026-12-29 pm：第 349 列 #1213 PR #1218 已合併（306d098a），改為 merged。4.2 仍待證據。
2026-12-30 pm：第 350 列 PR #1219 head f68e08c6。第 3 項（1280×720）判為 qa 目視，不加 cargo test。
2026-12-30 pm：第 350 列 PR #1219 已合併（5834f3d4），改為 merged。qa 目視檢查待做。
2026-12-30 pm：第 343 列 PR #1204 已合併（6e49d32a），狀態從 review 改為 merged。#1203 仍 OPEN，等 qa 部分的驗收。
2026-12-30 pm：第 350 列 #1214 實測 PASS（驗收 2～7，c83896b6）。驗收 1 由 cargo test 涵蓋（3 張，無箭頭），改為 done。
2026-12-30 pm：新增第 353 列 Y-COPY-LINK-OBS #1220（qa，只有文件），ready。REQ-YT-240～243 已定稿（705e4175），240 (b) 等觀察。241 卡片標題與 242 鍵盤是 sa 判斷，pm 接受。
2026-12-30 pm：新增第 354 列 Y-MOCK-OVERLAY-HOVER #1221（designer，只有文件），ready。REQ-YT-231 (b) 放大預覽改 Netflix 式（28f49879），尺寸待示意稿與使用者確認。
2026-12-31 pm：新增第 355 列 DEF-GH-RATELIMIT #1222（swe，高風險，lead 段落），ready。派工後 review tab，丙的 timer 合併後由 platform-merge daemon-reload。
2026-12-31 pm（coordinator）：第 355 列 #1222 派給 swe-593（本機線 py），in-progress。注意：這個任務是 swe（高風險）不是 py，佔的 slot 以 coordinator 為準。
2026-12-31 pm（coordinator）：第 354 列 #1221 派給 designer-594，in-progress。
2026-12-31 pm（coordinator）：第 355 列 PR #1223 開，review。triage 文件 b9b9faa8 不在 origin/main，pm 之後補進 main（或 PR 內文引用）。
2026-12-31 pm：第 352、353 列 qa 部分完成。Y-LIVE-OBS 停止條件成立（轉 lead）；Y-COPY-LINK-OBS 網頁版格式是 youtu.be（轉 sa 改 REQ-YT-240 (b)）。
2026-12-31 pm：lead 判斷 Y-LIVE-OBS：規則不改，白名單空，Y-LIVE-PLAY 可開工。新增第 356 列 Y-LIVE-OBS2（pending，等 architect 觀察方法，不 ready）。Y-LIVE-ENGINE 與 SABR 等 architect 技術段落。
2026-12-31 pm：sa 2d297569 完成 Y-LIVE-PLAY 的 REQ 側（028 (7)、221 (e2)(e3)、驗收 (6)(7)）。Y-LIVE-PLAY 的 ENGINE、SABR 技術段落等 architect。Y-LIVE-OBS2（356）等 architect 觀察方法。
2026-12-31 pm：暫停 Y-LIVE-PLAY 的 ENGINE、SABR 開 issue，等 lead 重新判斷（architect `arch-yt-live-tech.md` 第 0 節：開工依據有錯，BklbwvfmsvI 不是直播）。Y-LIVE-OBS2（356）建議改前置，等 lead。
