**出版方式：** 持續出版（lead 決定 203（e37d2e5c），2026-12-25）。review PASS 而且 head 的 CI 通過就合併進 main，不再有目標任務、切線、rc。出版直接在 main 上 CI 通過的 commit 打 `vX.Y.Z` tag，版號一定遞增。下一個版號未定。前一版 0.28.0（pm，2026-12-29，tag 在 1d21025d，見下方 v0.28.0 段落）。再前一版 0.27.0（pm，2026-12-29，tag 在 1b617f9c）。再前一版 0.26.0（pm，2026-12-27，tag 在 86a89fd9）。再前一版 0.24.0（pm，2026-12-26，lead `lead-release-0240.md`：v0.23.0 之後合併了 YouTube 播放視窗、觀看頁照網頁版、片中廣告接著播等使用者看得到的新功能，決定 220 第 3 點是 MINOR。0.23.1 沒有出）。2026-12-26 platform-merge 的出版請求（只有 #929 TD-SABR-REQ-LOG，只在 `OMNIPLAY_YT_ADS=1` 時多記 log）：不出，使用者看不到差別，等下一個使用者看得到的合併（例如 #930）一起出。
**目標任務：** 停用（決定 203）。
**排除：** —

## v0.29.0：YouTube 字幕預設語言與記憶、Shorts 翻頁、登入修正（pm，2027-01-02）

**版號：** MINOR 0.29.0（pm，2027-01-02）。有使用者看得到的新功能：YouTube 字幕的預設語言與記憶、Shorts 區塊翻頁、控制列的標題。另有登入修正（DEF-YT-COOKIE-PARTIAL）。
**內容：** v0.28.0（main 150b8e56）之後合併的任務，見 `docs/changelog.md` 的 v0.29.0 段落。
**要出版的程式：** 等 qa 在 main 的 release commit 做出版條件檢查後再定。
**出版條件（qa）：**
  1. 決定 222 的播放檢查：`yt-play aqz-KE-bpKQ 20`，已登入與未登入各 1 次，結束碼 0，有畫面。
  2. YouTube 字幕：預設開，記住使用者選的語言與關閉（REQ-YT-210、212）。
  3. Shorts 區塊：`browse --fake` 翻頁，每頁 5 張，左右鍵換頁（REQ-YT-202）。
  4. 登入：`--paste` 只有 3P cookie 時不保存，提示「登入資料不完整，請重新登入」（REQ-YT-251）。
  5. 不用帳號租約。
**出版結果：** 尚未出版。

## v0.28.0：YouTube 首頁的 Shorts 區塊（pm，2026-12-29）

- 版號：MINOR 0.28.0（決定 220 第 3 點）。Y-SHORTS-SHELF（#1193）是使用者看得到的新功能：YouTube 首頁顯示 Shorts 區塊。
- 內容：v0.27.0 之後合併進 main 的 5 個任務（#1193、#1195、#1197、#1199、#1200），見 `docs/changelog.md` 的 v0.28.0 段落。
- 要出版的程式：main 150b8e56。3b0f89ab（#1198）到 150b8e56 沒有改 `src/`、`Cargo.toml`、`Cargo.lock`，只多 `tools/issue.py`、`tools/test_issue.py` 與文件。
- 出版條件：qa 在 150b8e56（或之後只多文件 commit 的 main）的 release build 做下面 2 項，都 PASS 才出版。第 1 項 FAIL 時照決定 222 處理。不用帳號租約。
  1. 決定 222 的播放檢查：`yt-play aqz-KE-bpKQ 20`，已登入與未登入各 1 次，結束碼 0，有畫面。
  2. Shorts 區塊：用 `docs/qa/Y-SHORTS-SHELF.md` 的 fixture 跑 `browse --fake`（`tools/headless.sh`，暫時的 HOME 與 XDG 目錄）。log 的 2 行 `[youtube] shorts shelf` 的 `row=` 都不是 0 而且不同。按 Shorts 卡片，log 有 `youtube open video=`，在展開卡播放，結束碼 0。
- 出版條件結果：PASS（qa `docs/qa/v0.28.0.md`，2026-12-29，main 150b8e56 的 release build）。決定 222 檢查：已登入 1155 格、未登入 1157 格，結束碼都是 0，丟幀 0。Shorts 區塊：`browse --fake` 按 Shorts 卡片在展開卡播放，dropped 0，結束碼 0。`browse --fake` 不印 `[youtube] shorts shelf` 的行，所以 `row=` 用已登入的真首頁確認：`row=1`、`row=3`，`row_index=none`。150b8e56 之後只有文件的 commit。pm 請 platform-merge 出 0.28.0。
- 出版結果：2026-12-29 platform-merge 出版 v0.28.0，tag 在 1d21025d（release.py 的版號 commit，CI 的 base 是 bbd690a6），5 個檔（ubuntu tar.gz、arch tar.gz、windows exe、windows zip、SHA256SUMS），https://github.com/omniplay-player/omniplay/releases/tag/v0.28.0 。
- 出版驗收：PASS（qa `docs/qa/v0.28.0.md` 下半，2026-12-29，759cf676）。Release 不是 Draft，`sha256sum -c` 4 個檔都 OK；Arch 版 install.sh 裝到暫時的 HOME，實播 YouTube 20 s 結束碼 0，dropped 0；Ubuntu 版 `ldd` 沒有 `not found`，`--version` 是 0.28.0，有 `omniplay-ytbg`。v0.28.0 的出版完成。
- 已合併但未 Done 的任務：UX-FULLSCREEN-DRAG（#1187，等使用者確認驗收 3）、DEF-HEADLESS-STOP（#1189，等 qa 的合併後檢查）。
- 已知問題與未驗證的項目照 changelog。

## v0.27.0：全螢幕與最大化時拖動視窗（pm，2026-12-28）

- 版號：MINOR 0.27.0（決定 220 第 3 點，「有疑問時選 MINOR」）。UX-FULLSCREEN-DRAG（#1187）是使用者要求的新操作：全螢幕與最大化播放時可以拖動視窗。
- 內容：v0.26.0 之後合併進 main 的 3 個任務（#1187、#1189、#1191），見 `docs/changelog.md` 的 v0.27.0 段落。
- 要出版的程式：main 42baa25e。1918f13e（#1188）到 42baa25e 沒有改 `src/`、`Cargo.toml`、`Cargo.lock`，只多 `tools/headless.sh` 與文件。
- 出版條件：qa 在 42baa25e（或之後只多文件 commit 的 main）的 release build 做下面 2 項，都 PASS 才出版。第 1 項 FAIL 時照決定 222 處理。不用帳號租約。
  1. 決定 222 的播放檢查：`yt-play aqz-KE-bpKQ 20`，已登入與未登入各 1 次，結束碼 0，有畫面。
  2. `test-play` 的最大化與全螢幕拖動：照 `docs/qa/UX-FULLSCREEN-DRAG.md` 的腳本跑 1 次。log 有 2 次 `window drag start`，全螢幕那次有 `fullscreen=false via=drag`，沒有 `skipped (maximized)`，dropped 0。
- 出版條件結果：PASS（qa `docs/qa/v0.27.0.md`，2026-12-28，main 42baa25e 的 release build）。決定 222 檢查：已登入 1149 格、未登入 1138 格，結束碼都是 0。test-play 的最大化與全螢幕拖動：`window drag start` 2 行，全螢幕那次有 `fullscreen=false via=drag`，沒有 `skipped (maximized)`，dropped 0，結束碼 0。42baa25e 之後只有文件的 commit。pm 請 platform-merge 出 0.27.0。
- 出版結果：2026-12-29 platform-merge 出版 v0.27.0，tag 在 1b617f9c，5 個檔（ubuntu tar.gz、arch tar.gz、windows exe、windows zip、SHA256SUMS），https://github.com/omniplay-player/omniplay/releases/tag/v0.27.0 。tag 的 CI 超過 60 分鐘（linux job 卡在 apt），`release.py publish` 先放棄，build 成功後用 `release.py attach` 補上附檔。
- 出版驗收：PASS（qa `docs/qa/v0.27.0.md` 下半，2026-12-29）。Release 不是 Draft，5 個檔與 `SHA256SUMS` 相符；Arch 版 install.sh 裝到暫時的 HOME，實播 YouTube 結束碼 0；Ubuntu 版 `ldd` 沒有 `not found`，`--version` 是 0.27.0，有 `omniplay-ytbg`。v0.27.0 的出版完成。
- 已合併但未 Done 的任務：UX-FULLSCREEN-DRAG（#1187，等使用者確認驗收 3）、DEF-HEADLESS-STOP（#1189，等 qa 的合併後檢查）。
- 已知問題與未驗證的項目照 changelog。

## v0.26.0：Apple TV 播放、繼續觀看、Page 鍵列間對齊（pm，2026-12-27）

- 版號：MINOR 0.26.0（決定 220 第 3 點）。v0.25.0 之後有使用者看得到的新功能：Apple TV 的影片可以播放（v0.25.0 播約 8 秒停住），Apple TV 頁的「繼續觀看」，Page 鍵直接捲到列間。
- 內容：v0.25.0 之後到 ed47efc1（#1185）合併進 main 的 24 個任務，見 `docs/changelog.md` 的 v0.26.0 段落。
- 不等 Apple TV 觀看狀態：持續出版（決定 203）。#1179、#1181、#1184 已合併但還沒實測，changelog 標「[待驗收]」，`status=nouser` 寫在已知問題。
- 出版條件：qa 在要出版的 commit 的 release build 做下面 2 項，都 PASS 才出版。第 1 項 FAIL 時照決定 222 處理。不用帳號租約。
  1. 決定 222 的播放檢查：`yt-play aqz-KE-bpKQ 20`，已登入與未登入各 1 次，結束碼 0，有畫面。
  2. 選片畫面（`tools/headless.sh`）的 YouTube 首頁：按 1 次 Page Down 後停在列與列之間（#1141）。開 1 部影片在展開卡播放，`Esc` 關閉後回到原本的頁面與捲動位置。
- 已合併但未 Done 的任務（changelog 標「[待驗收]」）：
  - APPLETV-PROGRESS（#1179）、DEF-ATV-RESUME-LEAD（#1181）：等 DEF-ATV-NOUSER 的登入結果 `user=yes`，qa 用 2 次 Apple TV 租約（lead 預先同意）。
  - DEF-ATV-NOUSER（#1184）：等使用者重新登入 1 次。
  - DEF-DSN-WIN-ENTRY（#1060）：等 home 的 Windows 實機驗收。
  - TD-SWE-CLAUDE-P（#1138）、TD-DRAFT-CLAUDE-P2（#1140）：內部工具，驗收還沒完成。
- 出版條件結果：PASS（qa `docs/qa/v0.26.0.md`，2026-12-27，main ed47efc1 的 release build）。決定 222 檢查：已登入 1156 格、未登入 1157 格，結束碼都是 0，丟幀 0。Page Down 停在 908（4 × 列高 227，第 5 列在頂端）；展開卡播放後 `Esc` 關閉，仍是首頁，捲動位置 908 與焦點不變，`decode_errors=0`。ed47efc1 之後只有文件的 commit。pm 請 platform-merge 出 0.26.0。
- 出版結果：2026-12-27 platform-merge 出版 v0.26.0，tag 在 86a89fd9（CI 的 base 是 7fcce292），5 個檔（ubuntu tar.gz、arch tar.gz、windows exe、windows zip、SHA256SUMS），https://github.com/omniplay-player/omniplay/releases/tag/v0.26.0 。
- 出版驗收：PASS（qa `docs/qa/v0.26.0.md` 下半，2026-12-27）。Release 不是 Draft，`sha256sum -c` 4 個檔都 OK；Arch 版 install.sh 裝到暫時的 HOME，實播 YouTube 20 s 結束碼 0；Ubuntu 版 `ldd` 沒有 `not found`，`--version` 是 0.26.0，有 `omniplay-ytbg`。v0.26.0 的出版完成。
- 已知問題與未驗證的項目照 changelog。

## v0.25.0：YouTube 展開卡播放、頻道頁、Apple TV 目錄與搜尋（pm，2026-12-27）

- 版號：MINOR 0.25.0（決定 220 第 3 點）。v0.24.0 之後有使用者看得到的新功能。
  - YouTube：展開卡播放、頻道頁、首頁左圖右文、續播、會員專屬影片的處理。
  - Apple TV：登入、目錄與搜尋。
- 行為改變：YouTube 的播放視窗（v0.24.0 加入）改成同一個視窗的展開卡（Y-OVERLAY-PLAY #1008）。changelog 開頭寫清楚。
- 內容：v0.24.0 之後合併進 main 的 62 個任務（84 個合併 commit，去掉把 main 併進功能分支的合併），見 `docs/changelog.md` 的 v0.25.0 段落。changelog 的初稿由 claude-api 依合併清單與 backlog 寫，pm 核對 issue 編號與狀態後改稿。
- 不等 Apple TV 播放：持續出版（決定 203），Apple TV 的加密段影片還不能播，寫在已知問題。DEF-MP4-MULTI-TRACK（#1136）合併並通過 qa 後，在下一版寫成新功能。
- 出版條件：qa 在要出版的 commit 做下面 2 項，都 PASS 才出版。第 1 項 FAIL 時照決定 222 處理。
  1. 決定 222 的播放檢查：`yt-play aqz-KE-bpKQ 20`，已登入與未登入各 1 次，結束碼 0，有畫面。
  2. 選片畫面（`tools/headless.sh`）開 1 部 YouTube：在展開卡播放，`Esc` 關閉展開卡後回到原本的頁面與捲動位置。
- 出版條件結果：PASS（qa `docs/qa/v0.25.0.md`，2026-12-27，main 60cf1780 的 release build）。決定 222 檢查：已登入 1153 格、未登入 1157 格，結束碼都是 0。展開卡播放 500 格，`decode_errors=0`；`Esc` 關閉後仍是首頁，捲動位置 681 與焦點不變。60cf1780 之後只有文件的 commit。pm 請 platform-merge 出 0.25.0。
- 出版結果：2026-12-27 platform-merge 出版 v0.25.0，tag 在 034113a0，https://github.com/omniplay-player/omniplay/releases/tag/v0.25.0 。
- 出版驗收：PASS（qa `docs/qa/v0.25.0.md` 下半，2026-12-27）。5 個檔與 `SHA256SUMS`、Arch 版 install.sh 加實播 YouTube 20 s、Ubuntu 容器的 `ldd` 與 `--version` 都通過。
- 已知問題：照 changelog 的「已知問題」。
- 已合併但未 Done 的任務（changelog 標「[待驗收]」）：
  - APPLETV-PLAY（#1036，Redo）：加密段的影片等 #1136。
  - APPLETV-DETAIL（#1044，Merged）：第 3 項（特別篇）與第 6、7 項（從詳細頁播放）沒有實測。
  - DEF-ATV-START-RELEASE（#1062，Merged）：等 Apple TV 租約實測。
  - TD-QA-CLAUDE-P（#1048，Merged）：qa-p 前 5 次的比對還沒完成。
- 未驗證的項目（不擋出版）：
  - Apple TV 詳細頁：背景更新後首頁只載入 1 次，只有 CI 的測試（#1044）。
  - Apple TV 卡片的來源標示沒有在畫面上確認（#1122）。
  - YouTube 服務記的播放位置沒有確認（#1010）。
  - 頻道頁播放清單的自動載入下一頁，只有 CI 的測試（#1021）。
  - 播放清單的會員專屬判斷：使用者自建清單與已登入的回應沒有確認（#1094）。
  - `UUMO` 播放清單頁沒有入口，以 CI 判定（#1083）。

## v0.24.0：YouTube 播放視窗等新功能（pm，2026-12-26，lead `lead-release-0240.md`）

- 版號：MINOR 0.24.0（決定 220 第 3 點）。使用者在等 YouTube 另開播放視窗的版本。原本合併時記 0.23.1 的任務都改成 0.24.0，0.23.1 不出。
- 內容：v0.23.0 之後合併進 main 的 28 個任務，見 `docs/changelog.md` 的 v0.24.0 段落。
- 出版條件：qa 在要出版的 commit（main e6242090 之後，只多文件的 commit）做下面 2 項，都 PASS 才出版。第 1 項 FAIL 時照決定 222 處理。
  1. 決定 222 的播放檢查：`yt-play aqz-KE-bpKQ 20`，已登入與未登入各 1 次，結束碼 0，有畫面。
  2. 選片畫面（`tools/headless.sh`）開 1 部 YouTube：開了播放視窗，選片視窗的頁面與捲動位置不變。
- 已知問題與未驗證的項目照 changelog。未驗證的有：
  - #981：廣告中的畫面，時間戳跳過片中位置。
  - #864：未登入的片中廣告，接著播之後再播 60 s。
  - #976：CPU 還差 3 回合。
  - #971：開播時間重量。
  - #983、#878：qa 實測。
- 出版條件結果：PASS（qa `docs/qa/v0.24.0.md`，2026-12-26，main bc35d8d1 的 release build，到 e6242090 只改文件）。決定 222 檢查已登入 1152 格、未登入 1153 格，結束碼都是 0。選片畫面開了播放視窗，觀看頁的捲動位置 240 不變。pm 請 platform-merge 出 0.24.0。
- 出版完成後，coordinator 照之前的安排通知唯讀分頁（版本與網址）。
- 出版結果：2026-12-26 platform-merge 出版完成，tag `v0.24.0`（294a1e0f），https://github.com/omniplay-player/omniplay/releases/tag/v0.24.0 ，附檔 5 個。
- 出版驗收：PASS（qa `docs/qa/v0.24.0.md`，2026-12-26）。Arch 版用 install.sh 裝到暫時的 HOME，實播 YouTube 15 s，結束碼 0。Ubuntu 版的 `ldd` 沒有 `not found`，`--version` 印出版號，有 `omniplay-ytbg`。v0.24.0 的出版完成。

## v0.23.0：含 PR #869（Y-ADS-PLAY-2B）的版本（pm，2026-12-26，已出版，tag 2a1ca3e4，platform `platform-869-postmerge.md`、lead r869-merge）

- 版號：MINOR 0.23.0（#869 已合併 f80684d9，2026-12-26）。changelog 的 v0.23.0 段落已寫好，涵蓋 v0.22.0 之後的 12 個合併。#869 拿掉 `OMNIPLAY_YT_ADS`，廣告路徑對所有 YouTube 播放生效，片頭廣告會播完再接正片，是使用者看得到的新功能。#869 合併前出版時照舊用 0.22.1。
- 出版條件：#869 合併後，qa 在 main 不設 `OMNIPLAY_YT_ADS` 做下面第 1、2 項，2 項都 PASS 才出版。第 1 項 FAIL 時照決定 222 處理。第 3 項不擋出版。
  1. 決定 222 的播放檢查：`yt-play aqz-KE-bpKQ 20`，已登入與未登入各 1 次，結束碼 0，有畫面。
  2. 廣告影片：`hSf_sSSortI`、`awUH8xkJlAw` 各播 60 s，已登入與未登入，有片頭廣告時廣告播完再接正片。`ykSHce1y3xQ` 已登入播 200 s，`stop` 時停在片中位置前並顯示片中廣告訊息，`play_on` 時照常播。
  3. 選片畫面（`tools/headless.sh`）開 1 部有片頭廣告的影片，控制列照 #759 的驗收條件，廣告階段不能跳轉與開選單。
- 出版驗收結果：PASS（qa `docs/qa/v0.23.0.md`，2026-12-26）。sha256 4 個 OK；Arch 版安裝結束碼 0，實播 YouTube 已登入與未登入各 1 次結束碼 0；Ubuntu 26.04 版 `ldd` 沒有 not found，`--version` 是 0.23.0（2a1ca3e4），`omniplay-ytbg` 存在。
- 出版條件結果（qa，#759 留言，2026-12-26，main f80684d9）：第 1、2 項 PASS。決定 222 檢查 2 次結束碼 0；片頭廣告 4 次播完接正片；`ykSHce1y3xQ` 的 204500 是 `stop`，停在位置前。出版條件已滿足，pm 請 platform-merge 出 0.23.0。第 3 項進行中，不擋出版。
- changelog 的廣告段（出版時照實際合併的內容寫）：
  - 以前：有實際廣告的影片在開播前停止，顯示「有廣告，不支援」。
  - 現在：片頭廣告播完再接著播正片。控制列顯示廣告標示，可略過的廣告有略過按鈕。
  - 已知問題：有實際片中廣告的影片，播到片中位置前停止，顯示「這部影片有片中廣告，播放器還不支援」。Y-ADS-MIDROLL（#864，等 Y-ADS-OBS12）完成後才能接著播。

## v0.22.0（pm，2026-12-26，platform-merge 的出版請求，決定 203、220，2026-12-26 已出版，tag fcb7b19e）

- 版號：MINOR 0.22.0。v0.21.1 之後合併了 YouTube 首頁的分類標籤列、視窗播放、和網頁版相同的快捷鍵、選片視窗不用系統標題列、捲動慣性、`Page Up` 等按鍵。
- 內容：v0.21.1 之後合併進 main 的全部任務，見 `docs/changelog.md` 的 v0.22.0 段落。
- 廣告：PR #869（2b）照舊 `merge:hold`，不在本版。`OMNIPLAY_YT_ADS=1` 的 Y-ADS-REQ4、Y-ADS-RELOAD 在本版，但只在設定時生效（決定 226、227、228：出版不等）。有片頭廣告的影片維持「有廣告，不支援」，寫在已知問題。
- 出版驗收：照 `docs/workflow/release.md`，Arch 版本機實播，Ubuntu 版容器檢查。
- 出版驗收結果：PASS（qa `docs/qa/v0.22.0.md`，2026-12-26）。Arch 版安裝與實播 YouTube 登入、未登入各 1 次結束碼 0；Ubuntu 版 `ldd` 沒有 not found，`--version` 是 0.22.0（fcb7b19e），`omniplay-ytbg` 存在。

## v0.21.0（pm，2026-12-25，使用者決定現在出版，lead `release-next.md`）

- 版號：MINOR 0.21.0。0.20.2 之後合併了 YouTube 未登入模式、3 個服務的專用瀏覽器登入、帳號中心、續播、播放清單接著播、畫質選單、漸進式載入。
- 內容：v0.20.2 之後合併進 main 的全部任務，見 `docs/changelog.md` 的 v0.21.0 段落。
- PR #869（2b）不合併（決定 219）。有片頭廣告的影片維持「有廣告，不支援」，寫在已知問題。
- 出版驗收：照 `docs/workflow/release.md`，Arch 版本機實播，Ubuntu 版容器檢查。

## v0.21.1（pm，2026-12-25，lead 決定 222，2026-12-26 已出版）

- 版號：PATCH 0.21.1。v0.21.0 在 GitHub 保持 Draft，不發布。tag 與 Draft 都不刪。
- 內容：v0.21.0 的全部內容，加 DEF-YT-REVERT-855（#880，revert #855，54045310）。changelog 的段落已改成 v0.21.1，Y-ADS-REQ3 的項目已移除。
- 出版條件：revert 合併後，qa 用 `yt-play aqz-KE-bpKQ 20` 確認可以播（有登入與未登入各 1 次，結束碼 0，有畫面）。
- 出版驗收：PASS（qa `docs/qa/v0.21.1.md`，2026-12-26）。Arch 版安裝與實播 YouTube 15 s 通過，Ubuntu 版 `ldd`、`--version`、`omniplay-ytbg` 通過。

## 持續出版的規則（pm，2026-12-25，決定 203）

- 出版內容：上次出版後合併進 main 的全部任務。changelog 在每次出版時依實際合併的內容寫。backlog 的版本欄在出版時填實際版號。
- 節奏：每批合併後 main 的 CI 通過時出 PATCH。一組使用者看得到的新功能出 MINOR（例如 YouTube 可以播放時）。時機由 lead 與 pm 定，不擋合併與派工。
- 出版後 qa 用新版實測，結果寫 `docs/qa/`。問題開缺陷修，修好出下一個 PATCH，不撤回已出的版本。
- 工具：TD-RELEASE-CONTINUOUS（#727）合併前，platform-merge 照決定 203 第 3 點手動出版。合併後用工具。
- 下面的「v0.20.0 範圍」以前是決定 203 前的計畫，留作紀錄，不再使用。

## v0.20.0 範圍（決定 203 前的計畫，停用，留作紀錄）

- **切線條件（pm，2026-12-24，lead `wt/lead-build/rc0200-min-set.md`）：** 下面 4 項合併到 main 後，pm 通知 platform-merge 切線，不等其他目標任務。
  - 擋切線：DEF-VERSION-SOURCE（#691）、DEF-WIN-PKG-DEMO（#687）、DEF-WIN-CONSOLE（#692）、DOC-0200-USAGE（#674，只有文件，當合併閘門，不出 rc 驗收）。
  - 不擋切線，切線前合併就進 0.20.0，沒合併就移 0.21.0：TD-CI-RELEASE-LINUX、TD-LINUX-PKG、TD-MERGE-QUEUE、X1-WIN-NF-AUDIO。切線時 pm 把沒合併的從目標任務行移掉。
  - 移 0.21.0（2026-12-24）：TD-CI-WIN-CLIPPY、DEF-WIN-APPEND-QUOTA（changelog 0.20.0 段寫已知問題：Windows 連續跳轉多次後播放中止）。
  - X1-WIN-SLEEP-TEST：使用者給時段才做，rc 時沒做就列 changelog「未驗證的項目」，不擋出版。
  - rc 驗收要做：qa 檢查合併模式 5 頁（不完整時預設改「拆開」）；win-lead 在 winni 用 rc 的 Windows 檔測 1 次真實播放；rc 的 `--version` 印 `0.20.0`。platform-merge 出 rc.1 時通知 lead。
  - 只有文件的示意稿 PR（UX-MOCKUP-*）不屬於任何版本，review PASS 後切線前就可以合併，不列入目標任務行、已切線表與 rc 驗收（pm，2026-12-25，PR #701）。程式與 CI workflow 的 PR 照舊等切線。
- rc 驗收（pm，2026-12-24）：0.20.0 的 rc 附 Windows 檔案。win-lead 在 winni 用 rc 測 1 次真實播放（使用者在 winni 用 omniplay 自己的登入流程登入，不複製 cookie；Netflix 票由 coordinator 依決定 189 發），算 rc 驗收的一部分（lead `win-pkg-defects.md` 第 4 節）。DEF-VERSION-SOURCE 要在切線前合併（自動更新的版本比較）。
- UX-REMIND（design-256，#549，PR #554，REQ-UX-082）、UX-CARD-ART（design-258，#552，PR #556，REQ-UX-063、064）：review PASS，windows CI 失敗由 home 修。0.19.0 不等它們切線，改 0.20.0 目標任務。改執行檔。
- UX-NAV-DSN-GRID（design-262，#561，PR #564，REQ-UX-090，決定 179）：Disney+ 電影、影集格狀頁。2026-12-24 review PASS，0.19.0 切線後列入目標任務。改執行檔。
- UX-NAV-NEW（design-263，#562，PR #563，REQ-UX-060 (2)，決定 176）：Netflix「最新熱門」頁。2026-12-24 review PASS，CI 通過，列入目標任務。改執行檔。
- X1-windows-ui（home，#530，PR #550，決定 160）：Windows 版選片畫面。2026-12-24 home review PASS，CI 通過，列入目標任務。改執行檔。
- TD-HOOK-GUARD-FOLLOWUP（home，#532，PR #535，含決定 165）：display_guard 的 heredoc 改白名單形狀。2026-12-24 home review PASS，CI 通過，列入目標任務。只有工具。base 就有的繞過另登錄 TD-HOOK-GUARD-HERESTR。
- UX-NAV-GENRE（修正，2026-12-24）：0.19.0 的任務，Redo（子類型請求少 `options`）。只為了讓 `tools/issue.py merge` 放行修正分支（分支名稱以 `UX-NAV-GENRE` 開頭），列在上方「目標任務」行。合併到 main 後 pick 到 `release/v0.19.0`，出 v0.19.0-rc.2，不算 0.20.0 的內容。0.20.0 切線時不列入已切線表。
- DEF-DSN-NOPLAYBACK（swe-266，#567，0.19.0 的修正，2026-12-24）：browse 執行中重新登入後，Disney+ 播放回 `NoPlayback`。使用者碰到的缺陷，pm 判定 pick 到 `release/v0.19.0`。只為了讓 `tools/issue.py merge` 放行，列在上方「目標任務」行，不算 0.20.0 的內容。
- TD-DSN-REFRESH-LOG（home，#568）、DEF-DSN-IDENTITY-REFRESH（home，#569，決定 182）：0.19.0 的修正（2026-12-24）。Disney+ 現在完全不能登入，pm 判定 pick 到 `release/v0.19.0`。2 個改同一段程式碼，#568 先合併，#569 接著做。只為了讓 `tools/issue.py merge` 放行，列在上方「目標任務」行，不算 0.20.0 的內容。
- DSN-AUDIO-PREF（修正，home，#559 重開，分支 DSN-AUDIO-PREF-R2，2026-12-24）：0.19.0 的任務 Redo（命令列播放路徑缺 `[disney] audio default` log）。lead 建議 pick：v0.19.0 的 rc.2 本來就在等其他修正，pick 後這個任務可以在 v0.19.0 判定 Done。只為了讓 `tools/issue.py merge` 放行，列在上方「目標任務」行，不算 0.20.0 的內容。
- 候補（0.19.0 切線前沒有 review PASS，改 0.20.0 候補）：
  - Netflix：UX-NAV-LANG（REQ-UX-060 (3)，本機順序第 5）。
  - 登入（決定 181）：UX-RELOGIN-VISIBLE（design-N，等 sa 改 REQ-MSV-040～043 與 triage）、DEF-DSN-PASSWORD-LOGIN（swe，等 triage 的根因）。使用者回報，排在其他候補之前。
  - 播放：TD-NF-MANIFEST-LOG（swe，等名額）：UX-SKIP-NF 的前提。
  - 工具：TD-HOOK-GUARD-HERESTR（home 候補）、TD-HOOK-RM-VAR-FIX（條件式，低優先）。
  - Windows app（決定 160，home）：X1-WIN-PKG（X1-windows-ui 之後）。
  - 條件式：UX-REMIND-BILLBOARD（低優先）、UX-SKIP-NF（等 TD-NF-MANIFEST-LOG）、UX-RATING-NF（等 lead 定做法）。
  - review PASS 時列入目標任務。不擋切線。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.19.0 promote 再切。只有工具的版本不切，等至少 1 個改執行檔的任務列入目標任務。

## v0.19.0 範圍

- UX-DETAIL-ANIM（design-252，#537，PR #542，REQ-UX-088，決定 163、173）：詳細頁的動畫（含 Disney+ 約 200 ms 淡入）。0.18.0 切線後 review PASS，2026-12-24 列入目標任務。改執行檔。
- DEF-HOME-UPDATEPAGE（swe-253，#543，PR #544，REQ-UX-089 (10)）：第 1 步，`page update ... result=error` 加錯誤種類的 log。2026-12-24 review PASS，列入目標任務（lead 建議，診斷 log，不 pick 到 `release/v0.18.0`）。改執行檔。合併後 qa 用 Netflix 播 1 次取得錯誤種類，再決定第 2 步。
- UX-NAV-GENRE（design-254，#545，PR #547，REQ-UX-060）：頂端列的「節目」「電影」用類型頁。2026-12-24 review PASS，列入目標任務。改執行檔。DEF-GENRE-CATEGORYID 合併後，PR 合併 main 再 review，之後才交 platform。
- TD-HOOK-RM-VAR（swe-257，#551，PR #553，決定 177）：`rm` 變數路徑的 PreToolUse hook。2026-12-24 review PASS，列入目標任務。只有工具。
- UX-REMIND（design-256，#549，PR #554，REQ-UX-082，決定 175）：還沒上線的片的鈴鐺（提醒我）。2026-12-24 review PASS，列入目標任務。改執行檔。後續 UX-REMIND-BILLBOARD（主打區鈴鐺的初始狀態）另登錄，不擋本任務。
- X1-windows-play（home，#534，PR #539，決定 160、171）：Windows 版的 Netflix 播放（PlayReady）。2026-12-24 home review PASS，列入目標任務。改執行檔。
- TD-VTT-TSMAP-LOG（home，#540，PR #541，REQ-PLAY-053）：字幕表頭與前 3 句時間的 log，不改字幕時間。2026-12-24 home review PASS，列入目標任務。改執行檔。合併後 qa 用 main 的 omniplay 量 Q-VTT-TSMAP（NF-OBS-NEXT 第 69 項）。
- UX-CARD-ART（design-258，#552，PR #556，REQ-UX-063、064，決定 176）：Netflix 卡片圖，取消版本選擇，不另疊片名圖。2026-12-24 review PASS，列入目標任務。改執行檔。
- UX-NOTIFY（design-259，#555，PR #557，REQ-UX-061，決定 176）：Netflix 通知鈴。2026-12-24 review PASS，列入目標任務。改執行檔。
- DSN-AUDIO-PREF（swe-261，#559，PR #560，REQ-DSN-017，決定 178）：Disney+ 預設音軌照設定檔的 `playbackLanguage`，沒有時選 `en`；播放中換音軌不改設定檔。2026-12-24 review PASS，列入目標任務。改執行檔。
- DEF-GENRE-CATEGORYID（UX-DETAIL-LINKS 的修正，2026-12-24）：v0.18.0-rc.1 類型頁 FAIL（`categoryId` 欄位推測錯），pm 判定 UX-DETAIL-LINKS Redo。前提：qa 的 NF-OBS-GENREID。只為了讓 `tools/issue.py merge` 放行，列在上方「目標任務」行。合併到 main 後 pick 到 `release/v0.18.0`，出 v0.18.0-rc.2，不算 0.19.0 的內容。0.19.0 切線時不列入已切線表的任務欄。
- 候補（0.18.0 切線前沒有 review PASS，改 0.19.0 候補）：
  - 播放：TD-NF-MANIFEST-LOG（swe，lead 派工）：manifest log 印片頭欄位與 `audioTrackId` 的鍵名和型別。UX-SKIP-NF 的前提。改執行檔。
  - 工具：TD-HOOK-GUARD-FOLLOWUP（home，#532，含決定 165）。
  - Windows app（決定 160，home）：X1-windows-ui（前提滿足）→ X1-WIN-PKG。
  - Netflix 頂端列與卡片（決定 176，派 design-N，sa 改完 REQ 後派）：順序 UX-CARD-ART（已列入目標任務）→ UX-NOTIFY → UX-NAV-NEW → UX-NAV-LANG。後 2 個依賴 UX-NAV-GENRE 合併。UX-NAV-LANG 選項的位置等 NF-OBS-NEXT 第 76 項，先用假資料開發。
  - Disney+：UX-NAV-DSN-GRID（第 70 項已觀察，等 sa 改 REQ、lead 定做法）。
  - review PASS 時列入目標任務。不擋切線。
- 本機名額的派工順序（pm，2026-12-24）：(1) DEF-GENRE-CATEGORYID 的 Redo（v0.18.0 修正，等 qa 觀察）→ (2) DSN-AUDIO-PREF → (3) UX-NAV-NEW（類型頁修好後）→ (4) UX-NAV-DSN-GRID（決定 179）→ (5) UX-NAV-LANG（等第 76 項）。DSN-AUDIO-PREF 排在 UX-NAV-NEW 前面：它是使用者回報的缺陷，而且 UX-NAV-NEW 用類型頁的路徑，類型頁修好前不派。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.18.0 promote 再切。只有工具的版本不切，等至少 1 個改執行檔的任務列入目標任務。 2026-12-24 UX-DETAIL-ANIM（50537a3d）、DEF-HOME-UPDATEPAGE（5ffbeac2）都已合併。DEF-GENRE-CATEGORYID 是 0.18.0 的修正，不擋 0.19.0 切線。等 v0.18.0 promote 後切線。 2026-12-24 UX-NAV-GENRE 列入目標任務，切線也等它合併。 2026-12-24 v0.18.0 已 promote。pm 決定現在切線，不等 UX-REMIND、UX-CARD-ART（windows CI 由 home 修，時間不確定）：這 2 個改 0.20.0 目標任務。UX-NAV-GENRE 已合併但 Redo（子類型請求少 `options`），修正合併到 main 後 pick 到 `release/v0.19.0`，出 rc.2。DEF-GENRE-CATEGORYID 是 0.18.0 的修正，不列入 0.19.0 已切線表。0.19.0 已切線表的任務：UX-DETAIL-ANIM DEF-HOME-UPDATEPAGE UX-NAV-GENRE TD-HOOK-RM-VAR X1-windows-play TD-VTT-TSMAP-LOG UX-NOTIFY DSN-AUDIO-PREF。 2026-12-24 切線（main `11e2cae1`）。

## v0.18.0 範圍

- UX-DETAIL-LINKS（design-250，#528，PR #538，REQ-UX-087，決定 163）：Netflix 詳細頁的連結。2026-12-24 review PASS，列入目標任務。改執行檔。合併後 UX-NAV-GENRE 可以派（共用類型頁）。
- 候補（0.17.0 切線前沒有 review PASS，改 0.18.0 候補）：
  - 字幕：TD-VTT-TSMAP-LOG（home，#540，REQ-PLAY-053）。合併後 qa 量 Q-VTT-TSMAP。改執行檔。
  - 首頁：DEF-HOME-UPDATEPAGE（swe，REQ-UX-089 (10)）：`UpdatePage` 回 error 的原因。先加錯誤種類的 log，qa 再播 1 次後修。改執行檔。
  - 工具：TD-HOOK-GUARD-FOLLOWUP（home，#532，含決定 165）。
  - Windows app（決定 160，home）：X1-windows-play（In Progress）、X1-windows-ui（前提滿足）→ X1-WIN-PKG。
  - 條件式：UX-NAV-GENRE（前提已滿足，REQ-UX-060）。UX-NAV-NEW、UX-NOTIFY 等 NF-OBS-NEXT 第 67 項。UX-NAV-DSN-GRID（等 NF-OBS-NEXT 第 70 項）。
  - review PASS 時列入目標任務。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.17.0 promote 再切。只有工具的版本不切，等至少 1 個改執行檔的任務列入目標任務。 2026-12-24 v0.17.0 已 promote。等 UX-DETAIL-LINKS 合併後切線。 2026-12-24 UX-DETAIL-LINKS 合併（df4bcee1，測試報告 d69d90fb），pm 請 platform 切線。 2026-12-24 切線（main `d69d90fb`）。

## v0.17.0 範圍

- X1-WIN-UI-FAKE（home，#511，PR #515）、X1-WIN-PLAY-TEST（home，#521，PR #523）：Windows app（決定 160）。home review PASS，CI 通過。0.16.0 切線後 review PASS，2026-12-24 列入目標任務。改執行檔。合併後 X1-windows-ui 可以開始。
- TD-ROLES-FILE-HARDEN（home，#516，PR #519）：roles 檔 pane 值的長度與格式檢查，壞檔時用預設值並警告。2026-12-24 home review PASS，列入目標任務。只有工具。
- TD-PLAYER-LEASE（design-251，#533，PR #536，只有設計文件）：決定 172 不實作，backlog 是 Closed。只為了讓 `tools/issue.py merge` 放行，列在上方「目標任務」行，把文件合併到 main 當研究紀錄。0.17.0 切線時不列入已切線表的任務欄，promote 也不檢查。 2026-12-24 合併（dda388dd），從目標任務行拿掉。
- UX-HOME-REFRESH（design-249，#527，PR #531，REQ-UX-089，決定 164、168）：首頁照網頁版的事件更新，播完回首頁用本機進度更新。2026-12-24 review PASS，列入目標任務。改執行檔。
- 候補（0.16.0 切線前沒有 review PASS，改 0.17.0 候補）：
  - Netflix（決定 163、164）：UX-DETAIL-LINKS（Netflix 部分，REQ-UX-087）、UX-DETAIL-ANIM（REQ-UX-088，排在 UX-DETAIL-LINKS 之後）。
  - 工具：TD-HOOK-GUARD-FOLLOWUP（含決定 165）。
  - 字幕：TD-VTT-TSMAP-LOG（home，#540，REQ-PLAY-053）：字幕表頭與前 3 句時間的 log，不改字幕時間。合併後 qa 量 Q-VTT-TSMAP。改執行檔。
  - Windows app（決定 160，home）：X1-windows-ui（X1-WIN-PLAY-TEST 已合併，前提滿足，派 home）→ X1-WIN-PKG。
  - 條件式：UX-NAV-GENRE（前提已滿足，REQ-UX-060）。UX-NAV-NEW、UX-NOTIFY 等 NF-OBS-NEXT 第 67 項。Disney+ 的部分（決定 173）：連結維持文字不做；詳細頁動畫併入 UX-DETAIL-ANIM（約 200 ms 淡入）；電影、影集格狀頁另登錄 UX-NAV-DSN-GRID（條件式，等 NF-OBS-NEXT 第 70 項）。Disney+ 集清單的 `visuals.isUnavailable` 防備（REQ-UX-071，sa f0e6914d）併入之後碰 Disney+ 集清單的任務。TD-PLAYER-LEASE 不實作（決定 172，Closed）。
  - 切線前 review PASS 時列入目標任務。不擋切線。
- 名額（決定 168，使用者決定）：本機 2 個、home 2 個，合計 4 個，取代決定 85。home 的任務（Windows app、TD-ROLES-FILE-HARDEN）和本機的任務可以同時進行。
- X1 線：X1-WIN-T1E 失敗（#463）。X1-WIN-T3P 成功（決定 171，PlayReady license SL2000、540p），Done。X1-windows-play 前提滿足，派給 home，0.17.0 候補（切線前 review PASS 時列入目標任務，不擋切線）。更高解析度等 X1-windows-play 合併後 lead 決定。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.16.0 promote 再切。只有工具的版本不切，等至少 1 個改執行檔的任務列入目標任務。 2026-12-24 3 個目標任務都已合併（X1-WIN-UI-FAKE b8959f18、X1-WIN-PLAY-TEST 44137dc3、TD-ROLES-FILE-HARDEN 51e5a2ff，測試報告 4f2b7088）。等 v0.16.0 promote 後切線。 2026-12-24 UX-HOME-REFRESH 合併（ca73e98f），4 個目標任務都已合併。 2026-12-24 v0.16.0 promote 後切線（main `381227e2`），rc.1 報告 79171f66。

## v0.16.0 範圍

- DEF-EP-UNRELEASED（swe-248，#525，PR #526，決定 157、159、163，REQ-UX-071）：集清單改用網頁版的 GraphQL，還沒上線的集照網頁版顯示。0.15.0 切線後 review PASS，2026-12-24 列入目標任務。改執行檔。 review PASS 後 lead 加修片尾位置（決定 166），修改後再 review 才合併。
- 候補（0.15.0 切線前沒有 review PASS，改 0.16.0 候補）：
  - Netflix（決定 163、164）：UX-HOME-REFRESH（REQ-UX-089）、UX-DETAIL-LINKS（Netflix 部分，REQ-UX-087）、UX-DETAIL-ANIM（REQ-UX-088，排在 UX-DETAIL-LINKS 之後）。
  - 工具：TD-HOOK-GUARD-FOLLOWUP（含決定 165 的第 4、5 項）、TD-ROLES-FILE-HARDEN（home）。
  - Windows app（決定 160，home）：X1-WIN-UI-FAKE → X1-WIN-PLAY-TEST → X1-windows-ui → X1-WIN-PKG。
  - 條件式：UX-NAV-GENRE（前提已滿足，REQ-UX-060）。UX-NAV-NEW、UX-NOTIFY 等 NF-OBS-NEXT 第 67 項。Disney+ 的部分等使用者在 9336 登入 Disney+。
  - 切線前 review PASS 時列入目標任務。不擋切線。
- X1 線：重做 X1-WIN-T1E（記到 PlayReady，#463）→ X1-WIN-T3P → X1-windows-play（決定 162：先做 PlayReady 條件檢查）。實測任務不列版本。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.15.0 promote 再切。只有工具的版本不切，等至少 1 個改執行檔的任務列入目標任務。 2026-12-24 v0.15.0 已 promote。等 DEF-EP-UNRELEASED（決定 166 的修改再 review PASS）合併後切線。 2026-12-24 DEF-EP-UNRELEASED 合併（58b397c1，測試報告 e7bee728），pm 請 platform 切線（`wt/lead-build/cut-0160-pm-platform.md`）。 2026-12-24 切線（main `055ec553`），rc.1 出版。

## v0.15.0 範圍

- UX-KIND-LABEL-NF（design-247，#522，PR #524，REQ-UX-004）：Netflix 卡片展開的種類文字，影集寫「節目」。0.14.0 切線後 review PASS，2026-12-24 列入目標任務。改執行檔。
- 候補（0.14.0 切線前沒有 review PASS，改 0.15.0 候補）：
  - Netflix（決定 157、163、164）：DEF-EP-UNRELEASED（集清單改用 GraphQL，REQ-UX-071）、UX-HOME-REFRESH（REQ-UX-089）、UX-DETAIL-LINKS（Netflix 部分，REQ-UX-087）、UX-DETAIL-ANIM（REQ-UX-088，排在 UX-DETAIL-LINKS 之後）。前提都已滿足，有名額時派。
  - 工具：TD-HOOK-GUARD-FOLLOWUP（#520 review 的 3 項）、TD-ROLES-FILE-HARDEN（home）。
  - Windows app（決定 160，home）：X1-WIN-UI-FAKE → X1-WIN-PLAY-TEST → X1-windows-ui（X1-WIN-PLAY-TEST 合併後）→ X1-WIN-PKG（排最後）。
  - 條件式：UX-NAV-GENRE（前提已滿足，REQ-UX-060）。UX-NAV-NEW、UX-NOTIFY 等 NF-OBS-NEXT 第 67 項。Disney+ 的部分等使用者在 9336 登入 Disney+。
  - 切線前 review PASS 時列入目標任務。不擋切線。
- X1 線：重做 X1-WIN-T1E（記到 PlayReady，#463）→ X1-WIN-T3P → X1-windows-play（決定 162：先做 PlayReady 條件檢查）。實測任務不列版本。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.14.0 promote 再切。只有工具的版本不切，等至少 1 個改執行檔的任務列入目標任務。 2026-12-24 v0.14.0 已 promote。目標任務 UX-KIND-LABEL-NF 改執行檔，已合併（12bccfcb，測試報告 64458d3d），pm 請 platform 切線（`wt/lead-build/cut-0150-pm-platform.md`）。 2026-12-24 切線（main `fc0977db`），rc.1 出版。

## v0.14.0 範圍

- DEF-WHEEL-SLOW、DEF-NF-PROFSW-PATH（修正分支 `DEF-NF-PROFSW-PATH-redo`）：只為了讓 `tools/issue.py merge` 放行，列在上方「目標任務」行（platform `wt/lead-build/rc2-0130-platform-pm.md`，2026-12-24）。這 2 個是 0.13.0 的任務：合併到 main 後 pick 到 `release/v0.13.0`，出 v0.13.0-rc.2，不算 0.14.0 的內容。0.14.0 切線時不列入已切線表的任務欄，promote 也不檢查。 2026-12-24 2 個都已合併並隨 v0.13.0 出版，從目標任務行拿掉。
- UX-MYLIST-NF（swe-244，#510，PR #513，決定 157）：Netflix 的我的清單加入與移出。2026-12-24 review PASS，列入目標任務。改執行檔。
- UX-HOVERCARD-NF（design-245，#514，PR #517，決定 157）：Netflix 卡片展開照網頁版（`DetailModal`、類型、有進度的影集顯示目前集與進度）。2026-12-24 review PASS，列入目標任務。改執行檔。
- TD-HOOK-REPO-NAME（swe-246，#518，PR #520，#503 第 4 項）：hook 不再把 `gh` 的 repo 參數當成播放指令。2026-12-24 review PASS，列入目標任務。只有工具。
- TD-WIN-TOOLFIX2（home，#503，PR #507）：0.13.0 切線後 review PASS，2026-12-24 列入目標任務。只有工具與 CI。其他候補在切線前 review PASS 時列入目標任務。
- 候補（0.13.0 切線前沒有 review PASS，改 0.14.0 候補）：DEF-EP-UNRELEASED（含 UX-STYLE-DETAIL 剩下的部分；決定 159 改等 NF-OBS-LINKS 的 E 節，集清單改用 GraphQL）。UX-HOME-REFRESH（等 NF-OBS-REFRESH 與 REQ）、UX-DETAIL-LINKS（等 NF-OBS-LINKS 與 REQ）、UX-DETAIL-ANIM（等 NF-OBS-LINKS 的 A 節與 REQ）。TD-ROLES-FILE-HARDEN（home，#503 win-lead 建議的第 1、2 項，2026-12-24 登錄；第 3 項 lead 決定不做）、TD-HOOK-GUARD-FOLLOWUP（2026-12-24 登錄，#520 review 的 3 項備註，排在 TD-HOOK-REPO-NAME 之後）、UX-KIND-LABEL-NF（2026-12-24 登錄，REQ-UX-004 sa 8dc2f7e4，排在 UX-HOVERCARD-NF 合併之後）。不擋切線。
- Windows app（決定 160，home）：X1-WIN-UI-FAKE → X1-WIN-PLAY-TEST（0.14.0 候補）→ X1-windows-ui（X1-WIN-PLAY-TEST 合併後）→ X1-WIN-PKG（排最後）。TD-ROLES-FILE-HARDEN、TD-HOOK-REPO-NAME 排在 X1-WIN-UI-FAKE 之後。UX-MYLIST-NF 曾暫停，名額給 home；2026-12-24 恢復（swe-244 `--resume`）。切線前 review PASS 時列入目標任務。不擋切線。
- X1 線：重做 X1-WIN-T1E（記到 PlayReady，#463）→ X1-WIN-T3P → X1-windows-play。實測任務不列版本。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.13.0 promote 再切。只有工具的版本不切，等至少 1 個改執行檔的任務列入目標任務。 2026-12-24 v0.13.0 已 promote。目標任務 3 個，UX-MYLIST-NF 改執行檔：TD-WIN-TOOLFIX2、UX-MYLIST-NF 已合併，等 UX-HOVERCARD-NF（PR #517）合併後切線。 2026-12-24 TD-HOOK-REPO-NAME 列入目標任務（共 4 個）：切線等 PR #517、PR #520 都合併。 2026-12-24 4 個目標任務都已合併（最後 UX-HOVERCARD-NF f015c5ab、TD-HOOK-REPO-NAME c917cc13，測試報告 0683b0fa），pm 請 platform 切線（`wt/lead-build/cut-0140-pm-platform.md`）。 2026-12-24 切線（main `8c028fb5`），rc.1 出版。

## v0.13.0 範圍

- TD-AGENTTAB-CP950（#492，PR #493）、TD-HOOKS-HOME-NOTIFY（#494，PR #495）：home，切線前 review PASS，CI 通過，列入目標任務（lead 決定 155（c7cb2aa4，`wt/lead-build/home-155-pm-sa.md`，2026-12-23））。
- 候補（0.12.0 切線前沒有 review PASS，改 0.13.0 候補）：DEF-WHEEL-SLOW（前提已滿足，決定 157，sa 已改 REQ（02caafe9），已派 design-242 #508）。UX-HOME-REFRESH（2026-12-23 登錄，等 NF-OBS-REFRESH 與 REQ）、UX-DETAIL-LINKS（2026-12-23 登錄，等 NF-OBS-LINKS 與 REQ）、UX-DETAIL-ANIM（2026-12-23 登錄，等 NF-OBS-LINKS 的 A 節與 REQ）。切線前 review PASS 時列入目標任務。不擋切線。
- TD-WIN-CI-IMPL（#498，PR #499）、TD-WIN-TOOLFIX（#500，PR #501）：home，切線前 review PASS，CI 通過，列入目標任務（lead `wt/lead-build/home-toolfix-pm.md`，2026-12-23）。合併順序：#499，再 #501。TD-ISSUE-VIEW-BODY（#486）由 PR #501 一起修好，列入目標任務，和 TD-WIN-TOOLFIX 一起判定。
- 候補（決定 157，本機）：DEF-EP-UNRELEASED（併入 UX-STYLE-DETAIL 剩下的部分，UX-STYLE-DETAIL 取消）、UX-MYLIST-NF、UX-HOVERCARD-NF（sa 已改 REQ-UX-004，02caafe9）。派工順序：DEF-WHEEL-SLOW、DEF-EP-UNRELEASED、UX-MYLIST-NF、UX-HOVERCARD-NF。切線前 review PASS 時列入目標任務。不擋切線。
- 候補（home）：TD-WIN-TOOLFIX2（#500 win-lead 建議的 3 項，排在 TD-WIN-TOOLFIX 之後）。切線前 review PASS 時列入目標任務。不擋切線。
- DEF-NF-PROFSW-PATH（緊急，使用者被擋）：Netflix 設定檔切換改用網頁版的新路徑。改執行檔。2026-12-23 列入目標任務（lead `wt/lead-build/profsw-pm.md`，2026-12-23），review PASS 後立刻合併。
- DEF-RELOGIN-DETAIL（#502，PR #505，改執行檔）：切線前 review PASS，2026-12-23 列入目標任務。原為候補（2026-12-23 登錄，使用者回報，詳細頁遇到登入失效時沒有重新登入畫面，REQ-MSV-041、042）。2026-12-23 PR #505 合併（e4da5553）。
- X1 線：重做 X1-WIN-T1E（記到 PlayReady，#463）→ X1-WIN-T3P → X1-windows-play。實測任務不列版本。
- DEF-WHEEL-SLOW（design-242，#508，PR #509，決定 157 與補充）：切線後 review PASS。使用者回報的缺陷，lead 建議進 0.13.0，pm 判定 2026-12-24 cherry-pick 進 `release/v0.13.0`，和 DEF-NF-PROFSW-PATH 的修正一起出 rc.2。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.12.0 promote 再切。只有工具的版本不切，等至少 1 個改執行檔的任務列入目標任務。 v0.12.0 已 promote（2026-12-23）。 目前的 5 個目標任務只有工具與 CI，先不切：等至少 1 個改執行檔的任務列入目標任務。 2026-12-23 改執行檔的 DEF-NF-PROFSW-PATH 列入目標任務：全部目標任務合併後立刻切線，不等 DEF-RELOGIN-DETAIL（緊急修正先出版）。DEF-RELOGIN-DETAIL 在切線前 review PASS 時一起列入，否則改下一版。 2026-12-23 7 個目標任務都已合併（最後 e4da5553，測試報告 ceac36a2），pm 請 platform 切線（`wt/lead-build/cut-0130-pm-platform.md`）。 2026-12-24 切線（main `e17f1cf9`），rc.1 出版。

## v0.12.0 範圍

合併關卡加跑 debug 編譯的測試。

- TD-MERGE-DEBUG-TEST（swe-238，#490，PR #491，lead 決定 153）：`tools/issue.py merge` 加跑 debug 的測試。0.11.0 切線後列入目標任務。
- DEF-HOVERCARD-META（design-239，#496，PR #497，決定 154 與補充）：選片卡片顯示分級、長度或季數、類型（Netflix 不含類型）。切線前 review PASS，列入目標任務。
- 候補：DEF-WHEEL-SLOW（等 NF-OBS-12E16 第 9 項）、TD-AGENTTAB-CP950（home）、TD-HOOKS-HOME-NOTIFY（home，排在 TD-AGENTTAB-CP950 之後）。切線前 review PASS 時列入目標任務。不擋切線。
- X1 線：重做 X1-WIN-T1E（記到 PlayReady，#463）→ X1-WIN-T3P → X1-windows-play。實測任務不列版本。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.11.0 promote 再切。 v0.11.0 已 promote，TD-MERGE-DEBUG-TEST 已 Done（2026-12-23）。目前的目標任務與候補都只有工具，不在執行檔內，照 0.11.0 的做法先不切：等至少 1 個改執行檔的任務 review PASS 並列入目標任務後再切。 2026-12-23 DEF-HOVERCARD-META 改執行檔，已列入目標任務：上方 2 個目標任務都合併後切線。 2026-12-23 2 個目標任務都已合併到 main（DEF-HOVERCARD-META 6d38489d，測試報告 75dd389f），pm 請 platform 切線（`wt/lead-build/cut-0120-pm-platform.md`）。2026-12-23 切線（main `f0e67469`）。

## v0.11.0 範圍

home 寫 GitHub 的安全檢查與 hook。

- TD-ISSUE-WINPATH（swe-234，#466，PR #467）：`issue.py` 擋 Windows 的家目錄路徑。0.10.0 切線後列入目標任務。
- DEF-WIN-HOOKS（#465，PR #468）：切線前 review PASS，列入目標任務。
- TD-HOOKS-PS-EDGE（swe-235，#470，PR #472）：切線前 review PASS，列入目標任務。
- home 的 6 個 PR 切線前 review PASS，列入目標任務（lead `wt/lead-build/home-prs-1-pm.md`，2026-12-23）：TD-NFLEASE-WIN（#469，PR #473）、X1-WIN-T3P-PROBE（#471，PR #477）、DEF-WIN-TEST-LOGO（#462，PR #478）、TD-ISSUE-UTF8（#481，PR #482）、X1-WIN-T3P-ERRBODY（#479，PR #483，PR #477 先合併）、TD-GITATTRIBUTES（#480，PR #484）。
- UX-DETAIL-WEBTEXT-NF（決定 152，design-236，#485，PR #487）：切線前 review PASS，列入目標任務。
- DEF-TEST-PROGRESSBAR（swe-237，#488，PR #489）：只改測試。切線前 review PASS，列入目標任務。
- 候補：—。切線前 review PASS 時列入目標任務。不擋切線。
- X1 線：DEF-WIN-HOOKS → 重做 X1-WIN-T1E（記到 PlayReady，#463）→ X1-WIN-T3P → X1-windows-play。實測任務不列版本。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.10.0 promote 再切。v0.10.0 已 promote，TD-ISSUE-WINPATH 已 Done（2026-12-23）。目前的目標任務只有工具，不在執行檔內，所以 pm 決定先不切：等至少 1 個候補 review PASS 並列入目標任務後再切。 2026-12-23 X1-WIN-T3P-PROBE 與 X1-WIN-T3P-ERRBODY 改執行檔，已列入目標任務：上方 9 個目標任務都合併後切線（後來加入 UX-DETAIL-WEBTEXT-NF、DEF-TEST-PROGRESSBAR，共 11 個）。 2026-12-23 11 個目標任務都已合併到 main（最後 05545e63，測試報告 c8c01d5d），pm 請 platform 切線（`wt/lead-build/cut-0110-pm-platform.md`）。2026-12-23 切線（main `cb34ccc1`）。

## v0.10.0 範圍

Disney+ 集名列看完後換成下一集，使用說明的 Disney+ 進度，Windows 版播放失敗時在畫面顯示錯誤。

- DEF-EPISODE-ROW-STALE、TD-USAGE-DSN-PROGRESS（swe-233，#458，1 個 PR）：0.9.0 候補，切線前沒有 review PASS，改 0.10.0 目標任務。
- UX-WIN-CDM-ERROR（design-232，#457，PR #460）：0.10.0 候補，切線前 review PASS，列入目標任務。home 實機驗收由 win-lead 做（決定 150）。
- X1-WIN-SL3000（home 的 swe-300，#461，PR #464）：切線前 review PASS，列入目標任務。mfprobe 的 SL3000 只驗影像（`--no-audio`，win-lead 決定 D）。
- 候補：UX-DETAIL-WEBTEXT-NF（0.9.0 候補，沒有派工）。切線前 review PASS 時列入目標任務。不擋切線。
- X1 線：home 的 T0 → X1-WIN-SL3000 → 重做 X1-WIN-T1E（記到 PlayReady）→ X1-WIN-T3P → X1-windows-play。實測與調查任務不列版本。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.9.0 promote 再切。2026-12-23 切線（main `0549f868`）。

## v0.9.0 範圍

詳細頁的關閉鈕跟著內容捲動，Netflix 選集卡片的圖片。

- UX-DETAIL-CLOSE-SCROLL（design-229，#451）、DEF-COLLECTION-IMG（swe-230，#452）：0.8.0 候補，切線前沒有 review PASS，改 0.9.0 目標任務。
- 候補：UX-DETAIL-WEBTEXT-NF（0.8.0 候補，切線前沒有派工，改 0.9.0 候補）。NF-OBS 第 64 項已做（`docs/qa/NF-OBS-SN143.md`），做法由 lead 決定。切線前 review PASS 時列入目標任務。不擋切線。
- DEF-DSN-EPISODE-ROW（swe-231，#455，PR #456）：0.9.0 候補，切線前 review PASS，列入目標任務。v0.8.0 promote 後合併。
- 候補：DEF-EPISODE-ROW-STALE、TD-USAGE-DSN-PROGRESS（PR #456 review 的 N1、N3）。切線前 review PASS 時列入目標任務。不擋切線。
- X1 線：X1-WIN-T1E（使用者在 winni）→ X1-WIN-T3P → X1-windows-play、X1-windows-ui（條件式，T3-P 可行時）。實測任務不列版本。
- 條件式任務照 0.6.0 線延續，不擋切線。
- 切線條件：上方「目標任務」全部合併到 main。切線時機：等 v0.8.0 promote 再切。2026-12-23 #456 合併後切線（main `bda335d7`）。

## v0.8.0 範圍

詳細頁上方大圖與焦點、鍵盤操作卡片、滾輪慣性中點擊、Disney+ 預告與進度讀取、Windows 版建置與 `mfplay` 探測。

- 合併順序（0.7.0 切線後，platform）：#432 UX-DETAIL-HERO → #435 UX-DETAIL-FOCUS → #438 UX-DETAIL-KEYNAV；#437 DEF-FLING-CLICK；#441 DSN-PROGRESS-READ；#442 UX-TRAILER-DSN；#445 X1-windows-build → #448 X1-windows-mfprobe。8 個都已 review PASS。
- 候補：UX-DETAIL-WEBTEXT-NF（0.7.0 候補，切線前沒有派工，改 0.8.0 候補）。等 NF-OBS-NEXT 第 64 項。切線前 review PASS 時列入目標任務。不擋切線。
- 候補：UX-DETAIL-CLOSE-SCROLL（pm，2026-12-22，lead `wt/lead-build/rc070-web-incident-lead.md` 第 7 項）。sa 改 REQ 後由 lead 派給 design。切線前 review PASS 時列入目標任務，否則 0.9.0。不擋切線。
- 候補：DEF-COLLECTION-IMG（pm，2026-12-22，v0.7.0-rc.1 的觀察，triage 查根因中）。切線前 review PASS 時列入目標任務，否則 0.9.0。不擋切線。
- X1 線：X1-WIN-T1E（使用者在 winni）→ X1-WIN-T3P → X1-windows-play、X1-windows-ui（條件式，T3-P 可行時）。實測任務不列版本。
- 條件式任務照 0.6.0 線延續，不擋切線。
- 切線條件：上方「目標任務」全部合併到 main。 2026-12-22 9 個目標任務都已合併（最後是 DEF-LEASE-SVC-GUARD a25d367d）。
- 切線時機（pm，2026-12-22，照 0.6.0 的做法）：等 v0.7.0 promote 再切。理由：qa 不同時驗收 2 條版號線的 rc。等待期間合併到 main 的 review PASS 任務，pm 依當時情況決定列入 0.8.0 或 0.9.0。

## v0.7.0 範圍

詳細頁照網頁版（資料、類似影片、選集、集的列）、右鍵選單、預告片按鈕、SIGTERM 時結束。

- 合併順序（切線後）：#370（UX-CONTEXT-MENU-BROWSE）→ #374（UX-CONTEXT-MENU-PLAYER）→ #380（UX-DETAIL-FILL）→ #388（UX-TRAILER-BTN）。lead 依序交 platform。
- 派工順序：DEF-PLAY-SIGTERM-HIDDEN（swe-208，#409，從 PR #408 的分支開始）第 1 個。#380 合併後：UX-DETAIL-FILL-NF → UX-DETAIL-SIMILAR → UX-DETAIL-COLLECTION、UX-DETAIL-EPROWS。
- 派工順序更新（pm，2026-12-21，照 lead `wt/lead-build/queue-0.7.0-conflicts.md`）：#380 已合併（9c9e0fb7）。名額空出時：#374 解衝突（#370 合併後）→ UX-DETAIL-FILL-NF → UX-DETAIL-SIMILAR（FILL-NF 合併後）→ UX-DETAIL-EPROWS → UX-DETAIL-COLLECTION（SIMILAR 之後）→ UX-FLICK-SNAP。#370 還沒合併時，先派 UX-DETAIL-FILL-NF。
- DEF-BROWSE-SIGTERM：0.6.0 候補，切線前沒有 review PASS，改 0.7.0（PR #408）。
- X1-windows-build、X1-windows-mfprobe 改排 0.8.0（lead 決定 147，2026-12-21），不再是 0.7.0 候補。
- 候補：UX-TRAILER-LIST（pm，2026-12-21，UX-TRAILER-BTN 合併後前提滿足），派工排在 UX-FLICK-SNAP 之後。切線前 review PASS 時列入目標任務，否則 0.8.0。不擋切線。 2026-12-21 PR #425 review PASS，已列入目標任務。
- 候補：UX-DETAIL-WEBTEXT（pm，2026-12-21，lead `wt/lead-build/user-detail-0721-pm-sa.md` 第 2d、5 項：播放鍵只寫「接續播放」、季選單顯示服務給的季名）。sa 改 REQ-UX-011、013 後登錄。切線前 review PASS 時列入目標任務，否則 0.8.0。不擋切線。 2026-12-21 sa 已改 REQ（25723527），已登錄 backlog。 決定 143 補充：季名拆成 UX-DETAIL-WEBTEXT-NF（同樣是候補，等 NF-OBS 第 64 項）。 2026-12-21 UX-DETAIL-WEBTEXT PR #427 review PASS，已列入目標任務；UX-DETAIL-WEBTEXT-NF 仍是候補。
- 條件式任務照 0.6.0 線延續（見下方 v0.6.0 範圍的清單），不擋切線。
- 切線條件：上方「目標任務」全部合併到 main。

## v0.6.0 範圍

選片畫面、詳細頁、設定檔畫面的樣式照網頁版（USER-UX-STYLE），平滑捲動與撥動捲動，載入畫面。

- 派工順序：`handoff/ORDER-060-pm.md`。UX-STYLE-HOME（design-5）、UX-STYLE-PROFILE（design-6）在 0.5.0 切線前開始，切線後合併。
- UX-LOADING、UX-STYLE-DETAIL 改成條件式（pm，2026-12-18）：前提（第 11 項的使用者決定、DEF-EP-UNRELEASED）時間不確定，不擋切線。切線前合併時隨 0.6.0 出版。
- 切線時機：目標任務都合併後，等 v0.5.0 promote 再切。理由：qa 不同時驗收 2 條版號線的 rc。
- 條件式任務（pm，2026-12-17，從 0.5.0 線延續）：TD-AV-TRACE、UX-NAV-GENRE、UX-NAV-NEW、UX-NAV-LANG、UX-NOTIFY、UX-CARD-ART、TD-DSN-PROGRESS-HB、DSN-AUDIO-PREF、UX-STYLE-DETAIL、DEF-EP-UNRELEASED、UX-MYLIST-NF、UX-SKIP-NF、DSN-PROGRESS-READ、UX-REMIND、UX-TRAILER-DSN。有前提，不列進目標任務，不擋切線。完成時隨當時的版號線出版。
- 候補任務（pm，2026-12-19）：DEF-BROWSE-SIGTERM（2026-12-20；DEF-EP-NOTITLE 不是缺陷，已結案）。切線前合併並經 qa PASS 時移入目標任務；沒有時改 0.7.0。不擋切線。 DEF-BROWSE-SIGTERM 在切線前沒有 review PASS，改 0.7.0（pm，2026-12-21）。
- DEF-CARD-HOVER-JANK：候補，切線前 PR #382 review PASS（2026-12-19），改列進目標任務（照 TD-LOADER-STALE 的做法）。
- DEF-SEEK-SHRINK：候補，切線前 PR #384 review PASS（2026-12-19），改列進目標任務。qa 要用 Netflix 實測（lead 安排租約）。
- DEF-CARD-CLICK-THROUGH：候補，切線前 PR #386 review PASS（2026-12-19），改列進目標任務。
- NF-AUDIO-PREF：候補，切線前 PR #390 review PASS（2026-12-19），改列進目標任務。qa 要用 Netflix 實測（lead 安排租約）。
- DOC-AUDIO-PREF-LIMIT：候補，切線前 PR #392 review PASS（2026-12-19），改列進目標任務。文件任務，依 platform 的報告判定。
- DEF-WHEEL-SMOOTH：候補，切線前 PR #394 review PASS（2026-12-20），改列進目標任務。
- DEF-WHEEL-INERTIA：候補，切線前 PR #396 review PASS（2026-12-20），改列進目標任務。
- DEF-DIALOG-SPEED：候補，切線前 PR #398 review PASS（2026-12-20），改列進目標任務。
- UX-LOADING：改成 0.6.0 候補（pm，2026-12-20，lead 決定 132）。前提拿掉 NF-OBS-NEXT 第 11 項，sa 已改 REQ-UX-070，可以派工。
- UX-CLICK-PLAY：取消，併入 DEF-PLAY-OPENS-DETAIL（pm，2026-12-20，lead 決定 133）。DEF-PLAY-OPENS-DETAIL 在 UX-LOADING 合併後派 swe-N。
- UX-LOADING：候補，切線前 PR #401 review PASS（2026-12-20），改列進目標任務。
- DEF-PLAY-OPENS-DETAIL：候補，切線前 PR #403 review PASS（2026-12-20），改列進目標任務。
- DEF-PLAY-DIRECT-EDGES：候補，切線前 PR #405 review PASS（2026-12-20），改列進目標任務。
- DEF-BILLBOARD-UNAVAILABLE：候補，切線前 PR #407 review PASS（2026-12-20），改列進目標任務。
- UX-DETAIL-FILL（pm，2026-12-19）：0.7.0，不擋 0.6.0。從 UX-STYLE-DETAIL 拆出。
- 0.7.0（pm，2026-12-19，NF-OBS-1219 之後）：UX-DETAIL-FILL-NF、UX-DETAIL-SIMILAR、UX-DETAIL-COLLECTION、UX-DETAIL-EPROWS 依賴 PR #380，0.6.0 切線後派（順序：0.6.0 切線 → #370 → #374 → #380 → #388 → UX-DETAIL-FILL-NF → UX-DETAIL-SIMILAR → UX-DETAIL-COLLECTION、UX-DETAIL-EPROWS；2026-12-20）；UX-TRAILER-BTN 從條件式改成 0.7.0，可以派工。
- Windows 移植（pm，2026-12-19，lead 決定 124）：不擋 0.6.0。X1-WIN-T0、X1-WIN-T1E、X1-WIN-T3P 是實測，不列版本。X1-windows-build、X1-windows-mfprobe 改排 0.8.0，排在其他 0.8.0 任務之前，build 不等 T1-E（lead 決定 147，2026-12-21）。X1-WIN-M0 是實測，不列版本。X1-windows-play、X1-windows-ui 是條件式，T3-P 可行時才派。
- TD-NF-HOME-PINOT：條件式，前提在 0.6.0 切線前滿足（PR #351 review PASS，2026-12-18），改列進目標任務。qa 的帳號實測和 `handoff/NF-OBS-NEXT-pm.md` 第 18～27 項用同一次租約。 2026-12-18 qa 驗收 6 FAIL，pm 判定 Redo。修正 DEF-NF-PINOT-NOCACHE 等第 27 項的 (3)、(4)，前提在切線前滿足就進 0.6.0，不擋切線。 DEF-NF-PINOT-NOCACHE 列進目標任務（pm，2026-12-18）：PR #359 只做診斷；正式修正等 NF-OBS-NEXT 第 32 項，另登錄或再派時由 pm 定版本。 DEF-NF-PINOT-NOCACHE 實測 FAIL（`profile gate`），後續改由 DEF-NF-PINOT-GATE（0.6.0 目標任務）接續。 2026-12-18 DEF-NF-PINOT-GATE 合併後快取讀到了，但 `FetchMoreSections` 回 GraphQL 錯誤，TD-NF-HOME-PINOT 仍 Redo。後續是 DEF-NF-PINOT-FETCHMORE（條件式，lead 決定 122）。TD-NF-HOME-PINOT 是 Redo，不擋切線；來不及時 changelog 把 TD-NF-HOME-PINOT 寫在「未通過驗收，待重做」。
- TD-LOADER-STALE：條件式，切線前 PR #368 review PASS（2026-12-18），改列進目標任務（照 TD-NF-HOME-PINOT 的做法）。
- DEF-NF-PINOT-FETCHMORE：條件式，切線前 PR #372 review PASS（2026-12-18），改列進目標任務。
- TD-NF-FETCHMORE-ID：條件式，切線前 PR #377 review PASS（2026-12-18），改列進目標任務。
- 0.5.0 的修正：先進 main，再 pick 到 `release/v0.5.0`。照 lead 決定 48，登錄時同時列進 0.6.0 的目標任務。
- 切線條件：上方「目標任務」全部合併到 main。

## 已切線

| 版本 | 切線 | 任務 | 狀態 |
|---|---|---|---|
| 0.1.0 | `release/v0.1.0`，main `051611e` | G2-AUDIO G4-SUBS DEF-EXIT-SEGV DEF-CTRLC-UAF DEF-CDM-EARLY-DESTROY G3-VIDEO G3-SYNC G4-RENDER G4-FONTMEM G5 G5-FIX | 放棄，任務含在 v0.2.0（`docs/releases/abandoned.md`） |
| 0.2.0 | `release/v0.2.0` @ `bffb396` | G6-INDEX TD-AUDIO-STATS TD-UI-REPAINT G7-NET DEF-X11-FS-POS G7-NET2 TD-X11-FS-RAPID G6-SEEK G7-NET3 G6-UI G6-SEEK-FIX G6-UI-FIX G7-PLAY G7-SUBS G7-AV G7-SUBS-FIX | 正式版 `v0.2.0`（`0eea37a`，2026-12-14），https://github.com/wusung/netflix-player/releases/tag/v0.2.0 |
| 0.3.0 | `release/v0.3.0` @ `fff5da5` | B0 B1 B2 B-INJECT B3 B4 TD-AUDIO-SWITCH-GAP B3-PLAY TD-SWITCH-END DOC-USAGE G7-RETRY B4-WIRE DEF-SEEK-FROM DEF-CATALOG-SITE DOC-USAGE-2 B4-FIX DEF-NFVIEW-CTRLC2 DEF-BROWSE-CTRLC DEF-BRAND-TEXT TD-CLIPPY DEF-MEASURE TD-REGRESS DEF-FLAKY-ROW TD-LOADGATE DOC-MEASURE DOC-MEASURE-2 DEF-E123-MSG DEF-SEARCH DEF-SUB-BG DEF-RC2-SIGINT TD-SEEK-LATENCY TD-PSS-BUDGET | 正式版 `v0.3.0`（`fff5da5`，2026-12-15），https://github.com/wusung/omniplay/releases/tag/v0.3.0。v0.3.1（G6-SEEK-FIX2、TD-PSS-VULKAN）走 hotfix |
| 0.3.1 | `hotfix/v0.3.1`（從 `v0.3.0`） | G6-SEEK-FIX2 DEF-PLAY-BACK TD-PSS-VULKAN | 正式版 `v0.3.1`（`fa3da49`，同 v0.3.1-rc.1，2026-12-15），https://github.com/wusung/omniplay/releases/tag/v0.3.1 |
| 0.4.0 | `release/v0.4.0` @ `526e24b` | TD-RENAME-CRATE TD-MULTISRC TD-RENAME-CLI TD-ONEBIN-SPLIT TD-RENAME-DIRS TD-ONEBIN-TOOLS D0 M1 M2 M3 M4 M5 M6 P0 P1 P2 TD-P2-FLAKY TD-NF-PRF-STALE D1-HLS D1-LOGIN D1-CATALOG D1-PLAY DEF-DSN-MULTIMAP DEF-DSN-PROGRESS DEF-DSN-MULTIMOOF DEF-DSN-SHOWKIND DEF-SUB-MENU-SCROLL DEF-BRW-HWHEEL DEF-UX-NEXT-TRANSITION DOC-USAGE-NEXT DEF-POSTER-CACHE-PATH D1-PROFILE TD-DSN-KIDS TD-PSS-SIGTERM G6-SEEK-FIX2 DEF-RELEASE-LOG TD-PSS-VULKAN DEF-PLAY-URL DEF-PLAY-BACK TD-UI-PLAYER-SPLIT UX-BAR UX-NEXT DEF-CDM-CERT-BLOCK DEF-TEST-EXIT DEF-CDM-PRIVACY TD-DSN-PLAY-NITS DEF-DSN-LOGIN TD-BAR-REDRAW DEF-PLAY-URL-WS D1-LOGIN-BROWSER DEF-HOOK-SVC DEF-HOOK-BACKTICK D1-LOGIN-IDENTITY DEF-DSN-DEEPLINK DEF-DSN-MEDIA | 正式版 `v0.4.0`（`526e24b`，同 v0.4.0-rc.1，2026-12-17），https://github.com/wusung/omniplay/releases/tag/v0.4.0。promote 只檢查本列的任務（lead 決定 109，`release.py` 335d001）。DEF-CDM-PRIVACY 隨 D1-HLS（`072b4a4`）合併，rc 任務清單不單列 |
| 0.5.0 | `release/v0.5.0` @ main `0121c5a4` | DEF-DEBUG-SHOT-TEST TD-DSN-LOGIN-INPUT TD-NF-FINISH-WAIT DEF-SUB-MENU-CLOSE-POS DEF-BRW-VWHEEL DEF-SCRIPT-TAP-REPAINT DEF-RELOGIN-Q TD-MSV-LAZY Y-SABR Y-JSC Y-BGPROTO G6-SEEK-NFLOW TD-ONEBIN-RMSHELL UX-WINDRAG UX-PLAYFLOW TD-SUB-TWTERMS UX-NAV-BAR UX-NAV-DSN UX-NAV-BAR2 UX-NAV-MY UX-DETAILS UX-CARD UX-HOME UX-SKIP UX-MYLIST UX-SPEED DOC-USAGE-STILL DEF-DSN-PROGRESS-400 DEF-PLAY-END-MOVIE DEF-NF-WEB-ORDER-SEARCH DEF-NEXT-START-POS TD-UI-THEME DEF-DSN-EPNUM PLAY-VOLUME-REMEMBER UX-STYLE-PLAYER DEF-FAKE-SERVICES-WRITE PLAY-NEXT-AUDIO BRAND-ORBIT TD-SCRUB-USERNAME PLAY-BUFFER-BAR PUB-REPO DEF-NAVBAR-HIGHLIGHT DEF-BACK-SHRINK | 正式版 `v0.5.0`（`d5867fa3`，同 v0.5.0-rc.3，2026-12-21），https://github.com/wusung/omniplay/releases/tag/v0.5.0。promote 檢查 43 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.5.0-pm.md` |
| 0.6.0 | `release/v0.6.0` @ main `ac350aa6` | UX-STYLE-HOME UX-STYLE-PROFILE UX-SMOOTH-SCROLL UX-FLICK-SCROLL DEF-NAVBAR-HIGHLIGHT TD-NF-HOME-PINOT DEF-BACK-SHRINK TD-SUB-TWTERMS-LOG UX-ROW-PREFETCH DEF-NF-PINOT-NOCACHE DEF-NF-PINOT-GATE TD-LOADER-STALE DEF-NF-PINOT-FETCHMORE TD-NF-FETCHMORE-ID DEF-CARD-HOVER-JANK DEF-SEEK-SHRINK DEF-CARD-CLICK-THROUGH NF-AUDIO-PREF DOC-AUDIO-PREF-LIMIT DEF-WHEEL-SMOOTH DEF-WHEEL-INERTIA DEF-DIALOG-SPEED UX-LOADING DEF-PLAY-OPENS-DETAIL DEF-PLAY-DIRECT-EDGES DEF-BILLBOARD-UNAVAILABLE | 正式版 `v0.6.0`（`ac350aa6`，同 v0.6.0-rc.1，2026-12-21），https://github.com/wusung/omniplay/releases/tag/v0.6.0。promote 檢查 26 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.6.0-pm.md` |
| 0.7.0 | `release/v0.7.0` @ main `db917099` | UX-CONTEXT-MENU-BROWSE UX-CONTEXT-MENU-PLAYER UX-DETAIL-FILL UX-TRAILER-BTN DEF-BROWSE-SIGTERM DEF-PLAY-SIGTERM-HIDDEN UX-DETAIL-FILL-NF UX-DETAIL-SIMILAR UX-DETAIL-COLLECTION UX-DETAIL-EPROWS UX-FLICK-SNAP DEF-TRAILER-NOID DEF-SIMILAR-IDS UX-DETAIL-COLLECTION-NF DEF-TRAILER-MANIFEST UX-TRAILER-LIST DEF-DETAIL-RIGHTCOL-NF UX-DETAIL-WEBTEXT DEF-PAUSE-EXPIRE | 正式版 `v0.7.0`（`db917099`，同 v0.7.0-rc.1，2026-12-22），https://github.com/wusung/omniplay/releases/tag/v0.7.0。promote 檢查 19 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.7.0-pm.md` |
| 0.8.0 | `release/v0.8.0` @ main `9c0ecc6a` | UX-DETAIL-HERO UX-DETAIL-FOCUS UX-DETAIL-KEYNAV DEF-FLING-CLICK DSN-PROGRESS-READ UX-TRAILER-DSN X1-windows-build X1-windows-mfprobe DEF-LEASE-SVC-GUARD | 正式版 `v0.8.0`（`9c0ecc6a`，同 v0.8.0-rc.1，2026-12-23），https://github.com/wusung/omniplay/releases/tag/v0.8.0。promote 檢查 9 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.8.0-pm.md` |
| 0.9.0 | `release/v0.9.0` @ main `bda335d7` | UX-DETAIL-CLOSE-SCROLL DEF-COLLECTION-IMG DEF-DSN-EPISODE-ROW | 正式版 `v0.9.0`（`bda335d7`，同 v0.9.0-rc.1，2026-12-23），https://github.com/wusung/omniplay/releases/tag/v0.9.0。promote 檢查 3 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.9.0-pm.md` |
| 0.10.0 | `release/v0.10.0` @ main `0549f868` | DEF-EPISODE-ROW-STALE TD-USAGE-DSN-PROGRESS UX-WIN-CDM-ERROR X1-WIN-SL3000 | 正式版 `v0.10.0`（`0549f868`，同 v0.10.0-rc.1，2026-12-23），https://github.com/wusung/omniplay/releases/tag/v0.10.0。promote 檢查 4 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.10.0-pm.md` |
| 0.11.0 | `release/v0.11.0` @ main `cb34ccc1` | TD-ISSUE-WINPATH DEF-WIN-HOOKS TD-HOOKS-PS-EDGE TD-NFLEASE-WIN X1-WIN-T3P-PROBE DEF-WIN-TEST-LOGO TD-ISSUE-UTF8 X1-WIN-T3P-ERRBODY TD-GITATTRIBUTES UX-DETAIL-WEBTEXT-NF DEF-TEST-PROGRESSBAR | 正式版 `v0.11.0`（`cb34ccc1`，同 v0.11.0-rc.1，2026-12-23），https://github.com/wusung/omniplay/releases/tag/v0.11.0。promote 檢查 11 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.11.0-pm.md` |
| 0.12.0 | `release/v0.12.0` @ main `f0e67469` | TD-MERGE-DEBUG-TEST DEF-HOVERCARD-META | 正式版 `v0.12.0`（`f0e67469`，同 v0.12.0-rc.1，2026-12-23），https://github.com/wusung/omniplay/releases/tag/v0.12.0。promote 檢查 2 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.12.0-pm.md` |
| 0.13.0 | `release/v0.13.0` @ main `e17f1cf9` | TD-AGENTTAB-CP950 TD-HOOKS-HOME-NOTIFY TD-WIN-CI-IMPL TD-WIN-TOOLFIX TD-ISSUE-VIEW-BODY DEF-NF-PROFSW-PATH DEF-RELOGIN-DETAIL DEF-WHEEL-SLOW | 正式版 `v0.13.0`（`0c4e0dbc`，同 v0.13.0-rc.2，2026-12-24），https://github.com/wusung/omniplay/releases/tag/v0.13.0。rc.1 `e17f1cf9`（78269424）；rc.2 pick DEF-WHEEL-SLOW 1b4f098f、DEF-NF-PROFSW-PATH ec48c62a（af8feada）。promote 檢查 8 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.13.0-pm.md` |
| 0.14.0 | `release/v0.14.0` @ main `8c028fb5` | TD-WIN-TOOLFIX2 UX-MYLIST-NF UX-HOVERCARD-NF TD-HOOK-REPO-NAME | 正式版 `v0.14.0`（`8c028fb5`，同 v0.14.0-rc.1，2026-12-24），https://github.com/wusung/omniplay/releases/tag/v0.14.0。rc.1 報告 065a7ff5（1147+31 passed）。promote 檢查 4 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.14.0-pm.md` |
| 0.15.0 | `release/v0.15.0` @ main `fc0977db` | UX-KIND-LABEL-NF | 正式版 `v0.15.0`（`fc0977db`，同 v0.15.0-rc.1，2026-12-24），https://github.com/wusung/omniplay/releases/tag/v0.15.0。rc.1 報告 9796953e（1148+31 passed）。promote 檢查 1 個任務，已判定 Done。驗收計畫 `handoff/RC-v0.15.0-pm.md` |
| 0.16.0 | `release/v0.16.0` @ main `055ec553` | DEF-EP-UNRELEASED | 正式版 `v0.16.0`（`055ec553`，同 v0.16.0-rc.1，2026-12-24），https://github.com/wusung/omniplay/releases/tag/v0.16.0。rc.1 報告 919d3873（1158+31 passed）。promote 檢查 1 個任務，已判定 Done。驗收計畫 `handoff/RC-v0.16.0-pm.md` |
| 0.17.0 | `release/v0.17.0` @ main `381227e2` | X1-WIN-UI-FAKE X1-WIN-PLAY-TEST TD-ROLES-FILE-HARDEN UX-HOME-REFRESH | 正式版 `v0.17.0`（`381227e2`，同 v0.17.0-rc.1，2026-12-24），https://github.com/wusung/omniplay/releases/tag/v0.17.0。rc.1 報告 79171f66（1182+31 passed）。promote 檢查 4 個任務，都已判定 Done。TD-PLAYER-LEASE 只有設計文件，不列入。驗收計畫 `handoff/RC-v0.17.0-pm.md` |
| 0.18.0 | `release/v0.18.0` @ main `d69d90fb` | UX-DETAIL-LINKS DEF-GENRE-CATEGORYID | 正式版 `v0.18.0`（`b5411412`，同 v0.18.0-rc.3，2026-12-24），https://github.com/wusung/omniplay/releases/tag/v0.18.0。rc.1 `d69d90fb`：UX-DETAIL-LINKS 類型頁 FAIL（categoryId）；rc.2 b87c9daa pick DEF-GENRE-CATEGORYID：FAIL（BAD_REQUEST）；rc.3 pick DEF-GENRE-CATEGORYID-R2：PASS。promote 檢查 2 個任務，都已判定 Done。驗收計畫 `handoff/RC-v0.18.0-pm.md` |
| 0.19.0 | `release/v0.19.0` @ main `11e2cae1` | UX-DETAIL-ANIM DEF-HOME-UPDATEPAGE UX-NAV-GENRE TD-HOOK-RM-VAR X1-windows-play TD-VTT-TSMAP-LOG UX-NOTIFY DSN-AUDIO-PREF DEF-DSN-NOPLAYBACK TD-DSN-REFRESH-LOG DEF-DSN-IDENTITY-REFRESH | rc.1 出版中（2026-12-24），等 platform 回報。UX-NAV-GENRE 的修正之後 pick，出 rc.2。DEF-GENRE-CATEGORYID 是 0.18.0 的修正，不列入。DEF-DSN-NOPLAYBACK 是 2026-12-24 加的修正，合併後 pick。TD-DSN-REFRESH-LOG、DEF-DSN-IDENTITY-REFRESH 是 2026-12-24 加的修正（決定 182），合併後 pick。promote 檢查本列 11 個任務。驗收計畫 `handoff/RC-v0.19.0-pm.md` |

- promote 條件：rc 的每個任務都有寫明 `**版本：** <rc>` 的 qa 報告，backlog 狀態是 Done 或 Redo，changelog 有該版段落。main 上的 qa 報告不算。
- promote 順序：`release.py` 要求舊版號線先出正式版。
  - v0.1.0-rc.1 的任務清單只有 v0.1.0 的 11 項。v0.2.0-rc.1 的任務清單「相對 開始」，也含 v0.1.0 的 11 項（lead 決定 46）。
  - pm 計畫：先出 v0.1.0，再出 v0.2.0。v0.1.0 出正式版後，v0.2.0 的下一個 rc 只列 v0.2.0 的 16 項，qa 不必對 v0.2.0 rc 重測 v0.1.0 的 11 項。
  - `nfview-rc` 已改指 v0.2.0-rc.1。v0.1.0-rc.1 的執行檔在 `~/.local/opt/nfplay/v0.1.0-rc.1/`（`nfview`、`nfplay`）。
- 修正先進 main，再由 platform 用 `release.py pick` 送進對應的 release 分支。
- DEF-SEEK-FROM（pm 登錄，目標 0.2.0）：`test-seek` 結果行 `from=-`，影響 G6-SEEK 條件 2 的量測。修正進 main 後 pick 到 release/v0.2.0。它的合併 commit 在 main 的 first-parent 鏈上，所以也列進 v0.3.0 目標任務（lead 決定 48）。
- 規則（lead 決定 48）：目標是已切線版本的修正時，pm 登錄時同時列進下一版的目標任務。
- v0.1.0 範圍：用 `nfview test-play` 在 GUI 播放 Sintel：影音同步、字幕、控制列。不含切換音軌與跳 10 秒。
- v0.2.0 範圍：任意位置跳轉、切換音軌（REQ-PLAY-060、061，用 Angel One 驗收）、接 Netflix 播放（`nfview play`）、字幕預先下載限制、elst 與 AAC priming 對齊、第二次效能量測（REQ-PLAY-101）。E123 只顯示訊息後結束（REQ-PLAY-080），「重試」按鈕在 0.3.0。
- v0.2.0 的 G7-PLAY qa Netflix 驗收含：DEF-EXIT-SEGV 條件 2、DEF-CTRLC-UAF 條件 1 與 2（Netflix 部分）、Q-VTT-TSMAP，以及 G7-AV 的 REQ-PLAY-101 與 fragment 數、PSS 量測。同一張租約，最多 10 次 license。

### v0.5.0 的範圍與備註

UX 照服務網頁版（REQ-UX-052、lead 決定 96）、頂端列的頁面、字幕台灣用語、YouTube（Y-JSC、Y-SABR、Y-BGPROTO）。

- 任務說明（原「後續版號線」0.5.0 列）：TD-ONEBIN-RMSHELL（移除 `nfplay` 相容外殼）、G6-SEEK-NFLOW（Netflix 跳轉用低解析度軌）、DEF-DSN-PROGRESS-400（Disney+ 進度回報的信封批次，取代已取消的 DEF-DSN-PROGRESS-BODY）。UX-DETAILS、UX-WINDRAG、UX-PLAYFLOW、UX-CARD、UX-CARD-ART、UX-NAV-BAR、UX-NAV-DSN、UX-NAV-GENRE、UX-NAV-MY、UX-NAV-NEW、UX-NOTIFY、UX-NAV-LANG、TD-SUB-TWTERMS、DEF-BRW-VWHEEL、DEF-SUB-MENU-CLOSE-POS、DEF-RELOGIN-Q、DEF-SCRIPT-TAP-REPAINT、TD-AV-TRACE、TD-MSV-LAZY、TD-DSN-LOGIN-INPUT、UX-HOME、UX-SKIP、UX-POSTPLAY、UX-MYLIST、UX-SPEED（UX-FLOW，lead 決定 74）。Y-JSC、Y-SABR、Y-BGPROTO（YouTube）。DEF-DEBUG-SHOT-TEST（debug profile 的 UI 測試）。TD-NF-FINISH-WAIT（Netflix 結束時不擋視窗關閉）。其他任務等使用者回覆訂閱的服務後，pm 排序並登錄
- 0.4.0 切線前 review PASS 的任務，切線後由 platform 依佇列合併。UX-NAV-DSN（#261）在 UX-NAV-BAR（#257）之後，DEF-SUB-MENU-CLOSE-POS 在 TD-SUB-TWTERMS（#255）之後。
- UX-NAV（拆成子任務，Done）與 UX-FLOW（總覽）不列進目標任務。研究與觀察任務（R-*、UX-OBS-*）不列進任何版本。
- 條件式任務（切線時延續到 0.6.0 線，lead 決定 107 第 3 項，pm 2026-12-17）：TD-AV-TRACE、UX-NAV-GENRE、UX-NAV-NEW、UX-NAV-LANG、UX-NOTIFY、UX-CARD-ART、TD-NF-HOME-PINOT、TD-DSN-PROGRESS-HB、DSN-AUDIO-PREF、DEF-EP-UNRELEASED、UX-MYLIST-NF、UX-SKIP-NF。有前提（UX-OBS-2 的觀察、帳號、量測），不列進目標任務，不擋切線。完成時隨當時的版號線出版。
- 切線條件：上方「目標任務」全部合併到 main。
- Netflix 實測需要 qa 申請租約（`handoff/NETFLIX-SESSION.md`）。

### v0.4.0 的範圍與備註

多服務：Disney+ 播放、兩個服務合併的選片畫面、Netflix 設定檔選擇（使用者要求，2026-12-14）。改名為 omniplay，nfplay 併入單一執行檔（TD-RENAME、TD-ONEBIN）。

- 合併順序：TD-RENAME-CRATE 第 1 個合併（lead 決定 58）。之後是 D0、P0、X0 各研究、X1-macos-buildprobe（PR #119 在 PR #111 之後）。
- TD-MULTISRC、D1-HLS 在 TD-RENAME-CRATE 合併後才派。
- D1 拆分暫定，T1、T2 實測後 lead 定案（lead 決定 59）。
- TD-ONEBIN-RMSHELL 在 0.5.0（移除 `nfplay`、`nfview` 相容外殼）。
- TD-PSS-SIGTERM 低優先，排在其他任務之後。
- 研究任務（X0-*、X1-*、R-*）不列進任何版本的目標任務，platform 用 `--force` 合併（lead 決定 69）。理由：只有文件，不影響執行檔；列進版本會讓 promote 多出不需要的 qa 報告。
- DEF-RELEASE-LOG（PR #84）：license 釋放的 log 字串，0.4.0 的修正。排在 TD-MULTISRC（PR #122）之前合併（lead 決定 69）。
- G6-SEEK-FIX2：v0.3.1 的修正，合併到 main 就在 0.4.0（lead 決定 48）。
- 切線條件：上方「目標任務」全部合併到 main。
- Netflix 實測需要 qa 申請租約（`handoff/NETFLIX-SESSION.md`）。

### v0.3.0 的範圍與備註

瀏覽：首頁清單、詳細頁、選集、搜尋、海報快取、從瀏覽頁進入播放、觀看進度回報。另含 E123「重試」按鈕（REQ-PLAY-085）與切換音軌不停頓（TD-AUDIO-SWITCH-GAP）。

- 合併順序（lead 決定 43、45）：B0 → B1 → B2 → B-INJECT → B3。B0 已合併（1c6be4f）。
- B3-PLAY（issue #32）：同一個視窗內完成「瀏覽 → 播放 → 回到詳細頁」。依賴 B3。
- G7-RETRY（REQ-PLAY-085）：等 B3-PLAY 做出可嵌入的 Player 後派工，和 B3-PLAY 一起設計 E123 後的畫面，一起用 Netflix 實測（pm 決定，`handoff/KICKOFF-pm.md`）。
- B4（issue #37）只做協定模組。接到播放路徑的部分是 B4-WIRE，等 B3-PLAY 與 TD-AUDIO-SWITCH-GAP 合併後派工。REQ-BRW-023、050～052、070 在 B4-WIRE 驗收。B4-WIRE review N4（片尾後重播不送回報）、N5（單集 bookmark 過看完門檻時從頭播）由 B4-FIX 處理，B4-WIRE 合併後派（pm 決定）。
- TD-AUDIO-SWITCH-GAP（issue #36）：切換音軌時時鐘連續，`EventReport` 加 `gap_ms`。review N1（切換目標在片尾之後時切換不會完成）由 TD-SWITCH-END（issue #40）處理。
- DOC-USAGE：使用說明 `docs/usage.md`，只有文件，0.3.0 出版時給使用者看（pm 排入）。DOC-USAGE-2 在 G7-RETRY、B4-WIRE 合併後補重試與繼續觀看。
- DEF-CATALOG-SITE（issue #50，triage 調查中）：真實帳號的 `catalog home` 失敗，擋住 B1、B2、B3、B3-PLAY 的真實帳號驗收。瀏覽是 0.3.0 的主要範圍，所以列進目標任務。
- TD-PSS-BUDGET、TD-SEEK-LATENCY：研究文件（`docs/perf/`），PSS 接近 300 MiB 上限、fragment 開頭跳轉超過 1000 ms，先查清楚組成（pm 排入）。
- DEF-NFVIEW-CTRLC2：nfview release 期間的 Ctrl-C 只印提示，release 完成後才結束，避免連按 2 次占住名額（pm 決定，回覆 lead 決定 49）。
- DEF-BROWSE-CTRLC：browse「準備播放…」時的連按 Ctrl-C，同 DEF-NFVIEW-CTRLC2。DEF-BRAND-TEXT：畫面上的錯誤訊息不寫「Netflix」（REQ-BRW-072）（pm 決定）。
- TD-CLIPPY：清掉既有的 clippy 警告，不改行為（pm 排入）。
- DEF-MEASURE：`tools/measure.sh` 在程序中途結束時算出負值，低負載效能量測前先修（pm 登錄）。
- TD-REGRESS：回歸測試腳本 `tools/regress.sh`，取代每份報告手動跑 3 個指令、手動比對（pm 排入）。
- DEF-FLAKY-ROW：`browse` 單元測試在高負載偶發失敗，讓合併檢查不可靠（pm 登錄）。
- TD-LOADGATE：低負載量測工具 `tools/lowload.sh`，讓等低負載的量測（G6-SEEK、B3-PLAY、DEF-MEASURE）可以自動在低負載執行（pm 排入）。
- DOC-MEASURE：把量測工具用法與判定規則整理成 qa 與 platform 共用的 1 份文件（pm 排入）。
- DOC-MEASURE-2：把 lead 決定 53 寫進 `docs/workflow/measure.md`，修正 `regress.sh` 的 REQ 編號（pm 登錄）。
- DEF-E123-MSG：E123 訊息的動作改成指向「重試」按鈕（pm 判定）。
- G6-SEEK-FIX2：移出 0.3.0，改列 v0.3.1 與 0.4.0（pm 決定，2026-12-14）。理由見 `handoff/KICKOFF-pm.md`。
- DEF-SUB-BG：字幕背景預設全透明，可用命令列參數與環境變數調整（使用者要求的需求變更，凍結的例外）。
- DEF-RC2-SIGINT：nfplay 播放中收到 SIGINT 時 license 沒有釋放（v0.2.0 的缺陷，pick 到 `release/v0.2.0` 出 rc.3，lead 決定 48）。
- GitHub repo 改名（`wusung/netflix-player` 改成 `wusung/omniplay`）：coordinator 已完成（2026-12-14）。舊網址由 GitHub 自動轉址。`gh` 指令用 `-R wusung/omniplay`。release 附檔名稱 v0.3.0 起是 `omniplay-<tag>-x86_64-linux.tar.gz`，由 platform 改（lead 決定 67）。其他 `netflix-player` 字樣在 TD-ONEBIN-TOOLS 處理。
- DEF-SEARCH：真實帳號搜尋全部沒有結果、影集只有 1 季（B1、B3 的缺陷，triage 查根因）。
- 範圍凍結（pm，2026-12-14）：0.3.0 不再加新任務。剩下的任務合併後就切線。新任務排進下一版。 例外：0.3.0 任務的缺陷仍列進 0.3.0。
- Netflix 實測需要 qa 申請租約（`handoff/NETFLIX-SESSION.md`）。B3-PLAY、G7-RETRY、B4-WIRE 的 Netflix 驗收儘量排在同一張租約內。

#### 派工順序

```
B0 ─> B1 ─> B2 ─> B-INJECT ─> B3 ─> B3-PLAY ─┬─> G7-RETRY
                                             │
B4（協定）────────────────────────────────────┼─> B4-WIRE
TD-AUDIO-SWITCH-GAP ─────────────────────────┘
```

## 後續版號線

| 版本 | 範圍 | 任務 |
|---|---|---|
| 0.7.0 以後 | 依 `docs/multiservice/roadmap.md` 階段 2 起的順序，每個服務先做研究任務 | 其他任務等使用者回覆訂閱的服務後，pm 排序並登錄 |
| 1.0.0 | 待定 | 0.3.0 驗收後決定 |

- 瀏覽排在 0.3.0，不直接用 1.0.0。B0 研究可能判定部分功能不可行。1.0.0 等 0.3.0 驗收後再決定。
- 每條版號線切線後，pm 把 `**版本：**` 改成下一個 MINOR，並更新 `**目標任務：**`。
