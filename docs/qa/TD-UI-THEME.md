# qa 報告：TD-UI-THEME

- **Issue：** #303（PR #308）
- **合併 commit：** `b7584e5`。改前：`b7584e5^1`。
- **日期：** 2026-12-17
- **執行檔：** 用 `git archive` 取出後 build。改後是 `b7584e5`。改前用 `6a0f7a3` 的 build：`git diff 6a0f7a3 b7584e5^1 -- src Cargo.toml Cargo.lock` 是空的，原始碼和改前相同。
- **方式：** 只用假資料（`browse --fake tests/fixtures/browse`）與 Sintel（`test-play`）。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。不送服務的請求。截圖只在 qa scratchpad。

## 結果：PASS

| 驗收 | 指令或步驟 | 結果 |
|---|---|---|
| 2 顏色常數 | `rg -n 'Color32::from_' src --glob '!theme.rs'`（主 tree，`9bebec6`） | 0 行，exit 1 |
| 3 `1248x591` | `OMNIPLAY_WINDOW_SIZE=1248x591 browse --fake` | `[ui] window inner=1248x591 ppp=1`，截圖 1248x591 |
| 3 `1888x951` | 同上，`1888x951` | `[ui] window inner=1888x951 ppp=1`，截圖 1888x951 |
| 3 `abc` | 同上，`abc` | `[ui] window size: invalid abc`，`[ui] window inner=1280x720 ppp=1`，截圖 1280x720 |
| 3 `test-play` | `OMNIPLAY_WINDOW_SIZE=1248x591 test-play 10` | `[ui] window inner=1248x591 ppp=1` |
| 4 設定檔畫面 | 改前改後同一個腳本，`magick compare -metric AE` | 0 |
| 4 首頁 | 同上 | 0 |
| 4 詳細頁 | 同上（`page=details open id=81014`） | 0 |
| 4 展開的卡片 | 同上（`card open full row=1 col=0 id=81014`） | 0 |
| 4 音軌與字幕面板 | `test-play 20`，暫停後開面板 | 2 個像素各差 1 級（`#010101`），在 (12,665) 與 (13,667) |
| 4 播放控制列 | `test-play 20`，暫停後滑鼠移到下方 | 同上 2 個像素 |
| log | 10 次執行 | 結束碼都是 0。`panic` 0 行 |

- 面板與控制列的 2 個像素在進度條的左端。改前暫停在 `pos=1.355s`，改後暫停在 `pos=1.359s`，進度條填滿的邊緣差 4 ms。這是暫停時間不同造成的，不是常數改變。其他像素都相同。
- 截圖的時間點和 platform 不同（platform 用跳到 60 秒後的畫面），結果一致：控制列的顏色與位置沒有改變。

## 原始資料

- qa scratchpad 的 `theme/run.sh` 與各次的 log（本機，沒有 commit）。截圖驗收後已刪除。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（驗收 2、3。驗收 4 的改前改後像素比較沒有重做）
- **日期：** 2026-12-17 23:50～23:52
- **執行環境：** 暫時的 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`browse --fake tests/fixtures/browse`（rc commit 的假資料）與 `test-play 10`（Sintel）。原始碼用 `git archive 0121c5a4 src` 取出。load（1 分鐘值）6.25～5.65。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 2 顏色常數 | PASS | `rg -n 'Color32::from_' src --glob '!theme.rs'`（rc commit 的 `src`）：0 行，exit 1。`src/theme.rs` 有 95 行 |
| 3 `1248x591` | PASS | `OMNIPLAY_WINDOW_SIZE=1248x591 browse --fake`：`[ui] window inner=1248x591 ppp=1`，截圖 1248x591 |
| 3 `1888x951` | PASS | 同上，`1888x951`：`[ui] window inner=1888x951 ppp=1`，截圖 1888x951 |
| 3 `abc` | PASS | 同上，`abc`：`[ui] window size: invalid abc`，`[ui] window inner=1280x720 ppp=1`，截圖 1280x720 |
| 3 `test-play` | PASS | `OMNIPLAY_WINDOW_SIZE=1248x591 test-play 10`：`[ui] window inner=1248x591 ppp=1` |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`theme::tests::window_size_parse`、`width_band`、`player_bar_style` 都是 ok |
| log | PASS | 4 次結束碼都是 0，`panic` 0 行 |

- 範圍較寬的搜尋 `rg -n 'from_rgb\|from_gray\|from_rgba\|from_black_alpha\|from_white_alpha' src --glob '!theme.rs'` 有 1 行：`src/browse.rs:3567` 的 `egui::ColorImage::from_rgba_unmultiplied(...)`。這是把海報的像素資料轉成影像，不是顏色常數。
- 驗收 4（改前改後逐像素比較）：照指示不重做，以 main 上的結果為準。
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
