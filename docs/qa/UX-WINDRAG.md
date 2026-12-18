# qa 報告：UX-WINDRAG

- **Issue：** #244
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（無頭顯示的範圍。真實桌面的視窗移動另記）
- **日期：** 2026-12-17 23:44～23:45
- **執行環境：** 暫時的 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`test-play 30`（Sintel）。Wayland 與 X11（`NF_HEADLESS_X11=1`）各跑視窗模式與全螢幕，共 4 次。load（1 分鐘值）9.82～6.49。
- **方法：** 照 `docs/test-reports/UX-WINDRAG.md`（PR #249 驗收 2 的腳本），最後加 `key=q`。
  - 視窗模式：`4:drag=400,200,100,0;8:tap=400,200;10:key=space;14:key=q`
  - 全螢幕：`2:key=f;6:drag=400,200,100,0;10:tap=400,200;12:key=space;16:key=q`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 視窗模式拖動，Wayland | PASS | `t=4.000 script drag=400,200,100,0`，`t=4.038 window drag start`。拖動後沒有暫停。`t=8.219 pause via=click`，`t=10.000 play via=space` |
| 視窗模式拖動，X11 | PASS | `t=4.001 script drag=...`，`t=4.008 window drag start`。`t=8.184 pause via=click`，`t=10.001 play via=space` |
| 全螢幕不拖動，Wayland | PASS | `t=2.005 ... fullscreen=true via=F`。`t=6.000 script drag=...` 之後沒有 `window drag start`。`t=10.219 pause via=click`，`t=12.000 play via=space` |
| 全螢幕不拖動，X11 | PASS | `t=2.062 ... fullscreen=true via=F ... inner=1920x1080+0+0`。沒有 `window drag start`。`t=10.185 pause via=click`，`t=12.000 play via=space` |
| `cargo test` | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`ui::tests::windrag_a_small_move_is_click`、`windrag_b_move_past_threshold_drags_once`、`windrag_c_double_click_fullscreen`、`windrag_d_drag_is_no_double_click_half`、`windrag_e_no_drag_in_fullscreen`、`windrag_f_no_drag_on_controls_and_menus`、`windrag_lost_release`、`windrag_script_action`、`windrag_threshold_is_egui_click_limit` 都是 ok |
| 結束碼與 `panic` | PASS | 4 次結束碼都是 0（`quit via=Q`），`panic` 0 行 |

- 沒有驗證：真實桌面的視窗移動。無頭 KWin 只能確認程式送出拖動要求（`window drag start`）。要使用者在 Wayland 桌面確認，和合併時相同。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3 重測

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** PASS（無頭顯示的範圍。真實桌面的視窗移動另記）
- **日期：** 2026-12-18 20:06～20:09
- **理由：** rc.3 加了 DEF-BACK-SHRINK（`src/ui.rs`，視窗最大化時不拖動）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節重跑，確認不是最大化時照舊拖動。
- **執行環境：**
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。
  - 加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。
  - 指令是 `test-play 30`（Sintel）。
  - Wayland 與 X11（`NF_HEADLESS_X11=1`）各跑視窗模式與全螢幕，共 4 次。
  - 腳本和 rc.1 重測相同。
- 最大化的情況寫在 `docs/qa/DEF-BACK-SHRINK.md`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 視窗模式拖動，Wayland | PASS | `t=4.042 window drag start` 1 行。拖動後沒有暫停。`t=8.225 pause via=click`，`t=10.000 play via=space` |
| 視窗模式拖動，X11 | PASS | `t=4.006 window drag start` 1 行。`t=8.186 pause via=click`，`t=10.001 play via=space` |
| 全螢幕不拖動，Wayland | PASS | `t=2.018 fullscreen=true via=F`。之後 `window drag start` 0 行。`t=10.235 pause via=click`，`t=12.000 play via=space` |
| 全螢幕不拖動，X11 | PASS | `t=2.005 fullscreen=true via=F`。`window drag start` 0 行。`t=10.188 pause via=click`，`t=12.001 play via=space` |
| `window drag skipped` | PASS | 4 次都是 0 行（都不是最大化） |
| `cargo test` | PASS | 引用 `docs/releases/v0.5.0-rc.3.log`：`windrag_a`～`windrag_g`、`windrag_lost_release`、`windrag_script_action`、`windrag_threshold_is_egui_click_limit` 都是 ok。lib `813 passed; 0 failed; 4 ignored` |
| 結束碼與 `panic` | PASS | 4 次結束碼都是 0（`quit via=Q`），`panic` 0 行 |

- X11 的全螢幕 log 是 `inner=1280x720+0+28`。rc.1 重測時是 `1920x1080+0+0`。驗收只看有沒有拖動，所以不影響判定。這個差異 qa 沒有查原因 **[不確定]**。
- 沒有驗證：真實桌面的視窗移動。lead 已轉給使用者確認，沒有回覆時記「未驗證」。
