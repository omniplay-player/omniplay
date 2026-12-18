# qa 報告：DEF-BRW-VWHEEL

- **Issue：** #264
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。負載 load1 在 5.63～61.77 之間

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 滑鼠在卡片上，往下 3 格 | PASS | 右 2 次（`focus row=0 col=2`），`hover=400,500`，`wheel=-1` 3 次：`scroll=40`、`scroll=80`、`scroll=120`，都是 `focus row=0 col=2 left=0` |
| 滑鼠在排外，往下 3 格 | PASS | `hover=1200,80`，`wheel=-1` 3 次：`scroll=160`、`200`、`240`，焦點不變 |
| 第 1 排捲出畫面 | PASS | `wheel=-8`：`scroll=560` 時 `focus row=2 col=2 via=wheel` |
| 捲出後按右鍵 | PASS | `focus row=2 col=3`，頁面不跳回。下一格從 `scroll=560` 往上：`wheel dy=-40 scroll=520` |
| 往上捲 | PASS | `wheel=14`：`scroll=80` 時 `focus row=0 col=3 via=wheel`，到 `scroll=0` 停止 |
| 頂端列「節目」頁 | PASS | 按鍵到頂端列，`Enter`：`nav=shows via=enter`。`wheel=-4`：`scroll` 40、80、120、160 |
| 3. 捲到一半的截圖 | PASS | 首頁 `scroll=560`：頂端列不動，焦點框在「新上架」第 3 張 |
| 2. 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`browse::tests::wheel_down_moves_focus_off_screen_only`、`wheel_up_moves_focus_to_last_full_row`、`wheel_focus_to_shorter_row_last_tile`、`wheel_billboard_and_bar_focus`、`wheel_view_stays_when_section_comes_above`、`line_wheel_unchanged` 都是 ok |
| 4. test、clippy | PASS | 引用 rc log：lib `811 passed; 0 failed; 4 ignored` |
| log | PASS | 2 次執行（vw、vw2）結束碼都是 0。`panic`、`error`、`warn` 0 行 |

- 結果的數字和 main 的報告相同。
- rc 的滑鼠停在卡片上時，卡片會展開（UX-CARD）。展開不影響捲動：`card open full row=0 col=1 id=81145` 期間的 `wheel` 行和上表相同。
- 沒有驗證：實體滑鼠與觸控板的手感（`Point` 事件）。無頭顯示只能送 `Line` 事件。由 qa 在實機確認。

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
