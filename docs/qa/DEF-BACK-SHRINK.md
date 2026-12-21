# qa 報告：DEF-BACK-SHRINK

- **Issue：** #358（PR #361）
- **需求：** REQ-PLAY-044 驗收 (g)。triage `docs/triage/DEF-BACK-SHRINK.md` 第 4 節的驗收 1～3。
- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **日期：** 2026-12-18 20:06～20:09
- **執行環境：**
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。
  - 加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。
  - 指令是 `test-play 30`（Sintel）。只用測試內容，沒有送服務的請求。
  - 最大化的腳本：`2:maximize=on;4:drag=400,200,100,0;8:tap=400,200;10:key=space;14:key=q`。
  - 不最大化的腳本：同上，拿掉 `2:maximize=on`。

## 結果：PASS（驗收 3 未驗證）

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 單元測試 | PASS | 引用 `docs/releases/v0.5.0-rc.3.log`：`ui::tests::windrag_g_no_drag_when_maximized ... ok`。其他 9 個 `windrag_*` 都是 ok。lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed |
| 2. 最大化，Wayland | PASS | `t=2.003 script maximize=on`。`window drag start` 0 行，`t=4.052 window drag skipped (maximized)` 1 行。`t=8.233 pause via=click`，`t=10.000 play via=space`，`t=14.000 quit via=Q` |
| 2. 最大化，X11 | PASS | `t=2.001 script maximize=on`。`window drag start` 0 行，`t=4.009 window drag skipped (maximized)` 1 行。`t=8.185 pause via=click`，`t=10.000 play via=space`，`t=14.001 quit via=Q` |
| 2. 不最大化，Wayland | PASS | `t=4.042 window drag start` 1 行，`window drag skipped` 0 行。`t=8.225 pause via=click`，`t=10.000 play via=space` |
| 2. 不最大化，X11 | PASS | `t=4.006 window drag start` 1 行，`window drag skipped` 0 行。`t=8.186 pause via=click`，`t=10.001 play via=space` |
| 最大化後視窗沒有縮小 | PASS | 最大化的 2 次，控制列的版面在 `maximize=on` 後從 `bar=0,606..1280` 變成 `bar=0,938..1920`。拖動之後到結束都是 `1920`，沒有回到 `1280` |
| 結束碼與 `panic` | PASS | 4 次結束碼都是 0，`panic` 0 行 |
| 3. 使用者桌面 | 未驗證 | 要在使用者的 Wayland 桌面用 `omniplay-rc` 確認。qa 不在使用者桌面開視窗。已請 lead 轉給使用者。沒有回覆時維持「未驗證」 |

- 驗收 3 的內容：
  1. 視窗最大化，播放，在影片畫面按住拖動。
  2. 視窗不移動，不縮小。
  3. 按 `Esc` 或 `Q` 返回後仍是最大化。
  4. 不是最大化時，拖動照舊移動視窗。
- 不是最大化時的拖動與全螢幕，也寫在 `docs/qa/UX-WINDRAG.md` 的「v0.5.0-rc.3 重測」。

## 原始資料

- qa scratchpad 的 `rc3/wd.sh`、`rc3/run.sh` 與 `rc3/logs/`（本機，沒有 commit）。

## v0.6.0-rc.1

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** 引用 v0.5.0-rc.3 的結果（上面，PASS，驗收 3 未驗證）。
- **日期：** 2026-12-21
- **理由：** 本任務已在 v0.5.0 出版。照 `handoff/RC-v0.6.0-pm.md` 第 2 節第 3 點，不重跑。驗收 3（使用者桌面上的確認）仍是未驗證。
- **rc.1 的 `cargo test`：** `docs/releases/v0.6.0-rc.1.log`，lib `925 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
