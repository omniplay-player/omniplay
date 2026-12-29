# Y-SUBS-LANG 合併後的實測（qa）

- issue：#1203（重新開啟）。PR #1204，合併 commit `6e49d32a`。
- 測試的版本：主 tree `6e49d32a` 的 build，`/var/tmp/omniplay-build/qa/pc-6e49d32a/bin`（決定 264）。`--version` 印 `0.28.0 (unknown)`，這是 git archive 建置的正常輸出。
- 日期：2026-12-29。
- 測試影片：`TvNYRR_Q-ow`（有 `zh-TW` 人工字幕的公開影片，REQ-YT-210 指定）。
- 本輪只做未登入的項目。未做的項目與原因寫在第 3 節。

## 結論：部分完成（4 項中 1 項通過，1 項未確認，2 項未做）

| 條目 | 結果 |
|---|---|
| REQ-YT-210 (5)：`omniplay yt-play` 同一部影片，log 有 `pick=zh-TW`，結束碼 0 | 通過（未登入） |
| REQ-YT-211 (4)：「台灣用語」項目不是灰色 | 未確認。log 沒有項目的顏色，需要看畫面 |
| REQ-YT-210 (4)：展開卡、觀看頁、全螢幕、另開的播放視窗各播 30 s，不按鍵就有字幕 | 未做 |
| REQ-YT-212 (6)：已登入，2 部以上有字幕的公開播放清單，第 2 部 log 有 `subs=en` | 未做（缺播放清單 id，且需要已登入的測試瀏覽器） |

## 1. REQ-YT-210 (5)：yt-play，未登入

- 指令：`tools/headless.sh <build>/omniplay yt-play TvNYRR_Q-ow 30`。
- 暫時的 HOME 與 XDG 目錄，不登入，`NF_HEADLESS_TIMEOUT=150`。
- 字幕選擇的 log（節錄）：
  - `[ui] subtitles: default want=zh-Hant waiting for the track list`
  - `[youtube_subs] tracks n=1`
  - `[ui] subtitles: default want=zh-Hant pick=zh-TW kind=regular step=2`
  - `[ui] t=0.013 subtitles=zh-TW via=default`
  - `[youtube_subs] zh-TW: ok`
  - `[ui] t=0.076 subtitles=zh-TW shown cues=128 latency=62.2ms`
- 畫面：`frames: shown=877 dropped=1 (0.11%) span=29.77s avg_fps=29.43`。
- 結束碼：0。
- 字幕網址與字幕內容沒有記錄（硬界線）。

## 2. REQ-YT-211 (4)：台灣用語項目

- log 的選單行是 `subtitle menu: 關閉 zh-TW`。這一行只有項目名稱，沒有灰色的狀態。
- 項目是否灰色要看畫面，這一輪沒有做。未確認，不算通過。
- log 有 `[subs] subs twterms on lang=zh-TW changed=2`，表示 zh-TW 字幕的台灣用語轉換有執行。轉換後的字幕內容沒有記錄。

## 3. 未做的項目與原因

- REQ-YT-210 (4)：4 個地方各播 30 s 的實測沒有做。需要用 `browse` 的 UI 流程點 4 個地方，留到下一輪。
- REQ-YT-212 (6)：需要公開播放清單的 id。目前沒有。已登入的測試瀏覽器也沒有開（`tools/cred_browser.py status` 顯示沒有開著的瀏覽器）。這一項需要 pm 提供播放清單，並由使用者登入測試瀏覽器。
- 登入、Cookie、token、帳密的值都沒有讀取或記錄。

## 4. 補做的狀態（2026-12-29，第 2 次）

- REQ-YT-210 (4) 與 REQ-YT-211 (4) 這一輪沒有完成。
- 未登入：首頁沒有影片卡片（`loggedOut=true`，`cards=0`），不能從首頁進入展開卡、觀看頁、全螢幕與另開的播放視窗。
- 已登入：測試瀏覽器沒有開著（`tools/cred_browser.py status`）。登入要使用者在可見的瀏覽器裡輸入。qa 不輸入、不讀登入資料。
- 4 個地方的操作（點選座標與按鍵）還沒對應到目前的版面，需要先做 1 次試跑。
- 等待：使用者的登入（已登入的測試）、lead 提供的播放清單 id（REQ-YT-212 (6)）。

## 5. REQ-YT-212 (6) 的狀態（2026-12-29，第 3 次）

- 播放清單：lead 提供 `PLJicmE8fK0EjW2AVwcSc4NvGyJJaw7bzh`（公開清單）。前 3 部的人工字幕見 lead 交接單 `wt/lead-build/qa-1203-playlist.md`。
- 登入狀態：`tools/headless.sh <build>/omniplay browse` 不帶登入資料，首頁回應 `loggedOut` 不是 true，`youtube reply page=home cards=21`，有 Shorts 區塊。omniplay 用自己的登入狀態，不需要開 `tools/cred_browser.py`。
- 還沒完成：`browse` 裡打開這個清單的操作路徑（搜尋或清單入口，再進入第 1 部）還沒對應到版面。沒有截圖真的服務畫面，只用 `NFVIEW_UI_LAYOUT=1` 的版面 log 來找點選位置。
- 下一步：用版面 log 找到清單入口，再跑第 1 部播放，把字幕改成 `en`，等它接到第 2 部。

## 6. 第 4 次（2026-12-29，已登入）

- 版本：主 tree `6e49d32a`，build `pc-6e49d32a`。
- 畫面用 `browse`，視窗 1920x1080，設 `NFVIEW_UI_LAYOUT=1`。
- 不開 `tools/cred_browser.py`。omniplay 用自己的登入狀態，首頁 `cards=22`。
- YouTube 分頁的點選位置：`tap=643,40`（版面的 `youtube@608,18,71,44`）。
- 展開卡：焦點移到第 2 張，按 `Enter`。log `[ui] player overlay open service=youtube`，`size=card rect=24,104,1152x793`。
- 測試過的卡片（第 2、3、4、5 張）：字幕都是 `pick=off kind=- step=4`。第 2 張的字幕軌是 `en`，其他張的字幕選單只有 `en`、`zh-CN` 或沒有。沒有找到有 `zh-TW` 人工字幕的卡片。
- 結論：REQ-YT-210 (4) 未完成。需要 `zh-TW` 影片（例如 `TvNYRR_Q-ow`）進入展開卡，目前的首頁卡片沒有。
- REQ-YT-211 (4)：未確認（需要畫面，看「台灣用語」項目是否灰色）。
- REQ-YT-212 (6)：未完成（播放清單入口尚未對應到版面）。
- 「另開的播放視窗」：目前的設計只有 1 個視窗（REQ-YT-150），所以這一項解讀為 `yt-play` 的獨立視窗，已在第 1 節（test 5）實測。
- Netflix：`pick=zh-Hant` 已記錄在 `nf-new.log` 第 39 行，但播放在 MSL 205064（renewal 裝置狀態）失敗，`shown=0`，沒有 `license released`。依交接，之後不再試。
