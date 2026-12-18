# qa 報告：PLAY-BUFFER-BAR

- **Issue：** #323（PR #324）
- **合併 commit：** `7d5a769b`。執行檔：用 `git archive` 取出後 build，大小 31011632 bytes，和 platform 的報告相同。
- **日期：** 2026-12-17
- **方式：** REQ-STY-008 驗收 (4) 的已緩衝部分（lead 在 #323 的留言）。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 3 個 XDG 變數，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。只播 Sintel，不送服務的請求。
  - 指令：`test-play 30`。寬版 `OMNIPLAY_WINDOW_SIZE=1888x951`，窄版 `1248x591`，各 1 次。
  - 腳本：第 5 秒暫停，移動滑鼠，第 8 秒截圖。第 9 秒播放，第 10 秒跳到 300 秒。第 14 秒暫停，移動滑鼠，第 15.5 秒截圖。
  - 用 ImageMagick 讀進度列中線（寬版 y=853，窄版 y=512）的像素。截圖只在 qa scratchpad，判讀後刪除。
  - 預期結束點 = 已緩衝秒數 / 888 × 軌寬 + 軌左邊。Sintel 長 888 秒。

## 結果：PASS

| 版面 | 時間點 | log | 進度列中線的像素 | 預期的結束點 |
|---|---|---|---|---|
| 寬版 | 暫停（`pos=3.275s`） | `buffered=16.000` | 已播放 `FFFFFF` x 20–33，已緩衝 `D3D3D3` x 35–50，軌的底 `808080` x 52–1810 | 52.3 |
| 寬版 | 跳轉後暫停（`pos=303.667s`） | `buffered=316.000` | 已播放 x 21–639，已緩衝 `D3D3D3` x 641–656，軌的底 x 658–1810 | 657.7 |
| 窄版 | 暫停（`pos=3.467s`） | `buffered=16.000` | 已播放 x 15–25，已緩衝 `D3D3D3` x 27–35，軌的底 x 38–1185 | 37.1 |
| 窄版 | 跳轉後暫停（`pos=303.642s`） | `buffered=312.000` | 已播放 x 17–421，已緩衝 `D3D3D3` x 423–425，軌的底 x 428–1185 | 427.4 |

- `D3D3D3` 是 rgb(211, 211, 211)。它在已播放（白色，包含拖拉點）的右邊。
- log 的順序，2 種版面相同：開始時 `buffered=none`，接著是 4、8、12、16。`seek to 300.000s (... generation 1)` 後先是 `buffered=none`，再依序是 304、308、312（寬版到 316）。跳轉後沒有出現舊的位置。
- 2 次執行的結束碼都是 0，`panic` 0 行。
- `docs/qa/UX-STYLE-PLAYER.md` 中沒有驗證的已緩衝顏色，改成引用本報告。

## 原始資料

- qa scratchpad 的 `buf/run.sh` 與各次的 log（本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS
- **日期：** 2026-12-17 23:42
- **執行環境：** 暫時的 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_UI_LAYOUT=1`。`test-play 30`（Sintel），寬版 `1888x951` 與窄版 `1248x591` 各 1 次。load（1 分鐘值）23.87～14.34。
- **方法：** 照本報告的方法。腳本 `5:key=space;6:move=600,400;6.5:move=620,420;8:shot=paused.png;9:key=space;10:seek=300;14:key=space;15:move=600,400;15.2:move=620,420;15.5:shot=seek.png;16:key=space;17:key=q`。讀進度列中線（寬版 y=853，窄版 y=512）的像素。預期結束點 = 截圖前最後 1 行的 `buffered` / 888 × 軌寬 + 軌左邊（寬版軌 20..1812，窄版 16..1187）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 寬版，暫停（`pos=3.514s`） | PASS | `buffered=16.000`。已播放 `FFFFFF` x 20–33，已緩衝 `D3D3D3` x 35–50，軌的底 `808080` x 52–1810。預期結束點 52.3 |
| 寬版，跳轉後暫停（`pos=302.945s`） | PASS | `buffered=308.000`。已播放 x 21–637，已緩衝 `D3D3D3` x 639–640，軌的底 x 642–1810。預期結束點 641.5 |
| 窄版，暫停（`pos=3.607s`） | PASS | `buffered=16.000`。已播放 x 15–25，已緩衝 `D3D3D3` x 27–35，軌的底 x 38–1185。預期結束點 37.1 |
| 窄版，跳轉後暫停（`pos=303.683s`） | PASS | `buffered=316.000`。已播放 x 17–421，已緩衝 `D3D3D3` x 423–431，軌的底 x 434–1185。預期結束點 432.7 |
| 已緩衝的顏色與位置 | PASS | `D3D3D3`＝rgb(211, 211, 211)，在已播放（白色，含拖拉點）的右邊 |
| log 的順序 | PASS | 2 種版面：開始 `buffered=none`，接著 4、8、12、16。`[engine] seek to 300.000s (asked 300.000s, generation 1)` 後先 `buffered=none`，再 304、308、312（窄版到 316）。跳轉後沒有出現舊的位置 |
| 結束碼與 `panic` | PASS | 2 次結束碼都是 0，`panic` 0 行 |

- 寬版跳轉後的截圖時間點，已緩衝只到 308（main 上是 316），所以 `D3D3D3` 的寬度較小。結束點和預期相符。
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
