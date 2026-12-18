# qa 報告：UX-STYLE-PLAYER

- **Issue：** #316（PR #318）
- **合併 commit：** `8d46be37`。執行檔：用 `git archive` 取出後 build，大小 30976672 bytes，和 platform 的報告相同。
- **日期：** 2026-12-17
- **方式：** REQ-STY-008 驗收 (1)～(5)。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 3 個 XDG 變數，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。只用 Sintel 與假資料，不送服務的請求。
  - `test-play 20`：第 4 秒按空白鍵暫停，移動滑鼠讓控制列出現，截圖。
  - `browse --fake tests/fixtures/browse`：播「音軌測試」第 1 集，用同樣的步驟截圖。這一部有返回鍵、下一集與選集按鈕。
  - 每種做法各用 `OMNIPLAY_WINDOW_SIZE=1888x951`（寬版）與 `1248x591`（窄版）執行 1 次。
  - 截圖只在 qa scratchpad，判讀後刪除。

## 結果：PASS

數值取自 `[ui] layout` 行（邏輯像素，`ppp=1`），寬版與窄版的值都和 REQ-STY-008 相同。

| 驗收 | 項目 | 寬版（1888x951） | 窄版（1248x591） |
|---|---|---|---|
| (1) | 按鈕大小 | `play=20,877..64,921`，44×44。其他按鈕相同 | `play=16,532..51,567`，35×35。其他按鈕相同 |
| (1) | 左邊的順序 | 播放、倒退 10 秒、快轉 10 秒、音量（`play`、`back10`、`fwd10`、`mute`） | 相同 |
| (1) | 右邊的順序 | 下一集 1548、選集 1630、音軌與字幕 1742、全螢幕 1824（`browse`）。沒有播放速度按鈕。`test-play` 沒有下一集與選集 | 下一集 978、選集 1043、音軌與字幕 1132、全螢幕 1197 |
| (1) | 片名 | 在左右 2 組按鈕的中間：`browse` 中心 988.5（音量右邊 428，下一集左邊 1548）。`test-play` 中心 1085 | `browse` 中心 659（340 與 978） |
| (2) | 間距 | 左邊 3 個都是 38，右邊 38、68（音軌與字幕的左邊）、38 | 左邊 3 個都是 30，右邊 30、54、30 |
| (3) | 按鈕列離左、右、下 | 20、20、30 | 16、16、24 |
| (3) | 返回鍵 | `back=30,30..74,74`，44×44，離左、上 30 | `back=24,24..59,59`，35×35，離左、上 24 |
| (4) | 進度列 | `track=20,851..1812,855`，高 4，左邊 20 和按鈕列對齊 | `track=16,511..1187,514`，高 3，左邊 16 |
| (4) | 截圖的顏色（進度列中線那 1 列） | 軌的底 `808080`，已播放 `FFFFFF`，拖拉點白色寬 15（x 17～32） | 軌的底 `808080`，拖拉點白色寬 12（x 10～22） |
| (4) | 紅色像素（R>150、G<100、B<100） | 控制列 0，返回鍵區 0。`test-play` 整張 0。`browse` 整張 10，都在影片畫面內 | 控制列 0，返回鍵區 0。`test-play` 整張 0。`browse` 整張 33，都在畫面中央的影片內 |
| (5) | 字級 | `font_time=16`，`font_title=20`。剩餘時間在進度列右邊（`time=1828,844..1868,862`） | `font_time=12.8`，`font_title=16`。`time=1200,506..1232,520` |
| — | layout 的 style 欄位 | `icon=ffffff`，`track_bg=808080`，`played=ffffff`，`knob_c=ffffff` | 相同 |
| log | 4 次執行 | 結束碼都是 0，`panic` 0 行 | — |

- 已緩衝部分的顏色 rgb(211, 211, 211)：本機的 Sintel 沒有已緩衝的區段，截圖中沒有這個顏色。layout 行也沒有它的欄位。REQ-STY-008 把這部分歸給 PLAY-BUFFER-BAR，這次沒有驗證。PLAY-BUFFER-BAR 合併後已補測，結果是 PASS，見 `docs/qa/PLAY-BUFFER-BAR.md`。
- 窄版的值是寬版的 0.8 倍：44→35、38→30、68→54、20→16、30→24、16→12.8、20→16，都符合（35 與 15→12 是四捨五入）。
- 數值和 platform 報告的 layout 行相同。

## 原始資料

- qa scratchpad 的 `sty/run.sh` 與各次的 log（本機，沒有 commit）。截圖判讀後已刪除。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS
- **日期：** 2026-12-17 23:37～23:42
- **執行環境：** 暫時的 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_UI_LAYOUT=1`。`test-play 20`（Sintel）與 `browse --fake tests/fixtures/browse`（rc commit 的假資料，播「音軌測試影集」第 1 季第 1 集）。寬版 `1888x951`、窄版 `1248x591` 各 1 次，共 4 次。load（1 分鐘值）60.68～23.87。
- **方法：** 照本報告的方法。`test-play`：第 4 秒按空白鍵暫停，移動滑鼠，第 6.5 秒截圖。`browse`：`2:key=enter;4:key=slash;5:text=音軌測試;8:key=down;9:key=enter;12:key=enter`，第 18 秒暫停，移動滑鼠，第 20.5 秒截圖。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 按鈕大小 | PASS | 寬版 `play=20,877..64,921`（44×44），窄版 `play=16,532..51,567`（35×35）。其他按鈕相同 |
| (1) 左邊的順序 | PASS | `play`、`back10`、`fwd10`、`mute`，2 種版面相同 |
| (1) 右邊的順序 | PASS | 寬版 `browse`：`next=1466`、`episodes=1548`、`panel=1660`、`speed=1742`、`fullscreen=1824`。窄版：913、978、1067、1132、1197。順序和 REQ-STY-008 相同（下一集、選集、音軌與字幕、播放速度、全螢幕）。`test-play` 沒有下一集與選集 |
| (1) 片名 | PASS | 寬版 `browse` `title=738..1156`，中心 947＝(428＋1466)/2。窄版 `title=460..793`，中心 626.5＝(340＋913)/2。寬版 `test-play` `title=1019..1069`，中心 1044＝(428＋1660)/2 |
| (2) 間距 | PASS | 寬版：左邊 38、38、38，右邊 38、68（音軌與字幕的左邊）、38、38。窄版：左邊 30、30、30，右邊 30、54、30、30 |
| (3) 按鈕列離左、右、下 | PASS | 寬版 20、20、30（1888−1868、951−921）。窄版 16、16、24 |
| (3) 返回鍵 | PASS | 寬版 `back=30,30..74,74`（44×44）。窄版 `back=24,24..59,59`（35×35） |
| (4) 進度列 | PASS | 寬版 `track=20,851..1812,855`，高 4。窄版 `track=16,511..1187,514`，高 3。左邊和按鈕列對齊 |
| (4) 進度列中線的顏色 | PASS | 寬版 `test-play`（y=853）：`FFFFFF` x 13–26（拖拉點），`808080` x 28–1810。窄版 `test-play`（y=512）：`FFFFFF` x 12–22，`D3D3D3` x 24–30，`808080` x 33–1185 |
| (4) 紅色像素（R>150、G<100、B<100） | PASS | 4 張截圖整張都是 0（影片在第 0～1 秒，畫面全黑） |
| (5) 字級 | PASS | 寬版 `font_time=16`，`font_title=20`。窄版 `font_time=12.8`，`font_title=16` |
| layout 的 style 欄位 | PASS | `icon=ffffff,track_bg=808080,played=ffffff,knob_c=ffffff`，4 次相同 |
| log | PASS | `test-play` 2 次結束碼 0。`browse` 2 次結束碼 124，是我設的 `timeout 120`（腳本的 `key=q` 在播放器中回到詳細頁，`play end id=89000301 via=Q license released`，之後沒有再送 `q`）。`panic` 0 行 |

- 和 main 上的結果不同的地方：右邊多了播放速度按鈕（`speed=`）。原因是 UX-SPEED（#329）在本報告之後合併，REQ-STY-008 的按鈕順序已經包含播放速度。下一集、選集、音軌與字幕的 x 往左移 82（寬版）或 65（窄版），片名中心跟著移動。尺寸、間距、邊距、顏色、字級都和 main 上的值相同。
- 已緩衝的 `D3D3D3`：窄版 `test-play` 的截圖有（`buffered=12.000`）。完整的驗證見 PLAY-BUFFER-BAR 的 rc 重測。
- 截圖判讀後已刪除。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
