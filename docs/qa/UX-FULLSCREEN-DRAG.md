# qa：UX-FULLSCREEN-DRAG（#1187，PR #1188）

- 日期：2026-12-28
- 版本：main 1918f13e 的 release build（用 `git archive` 取出後建置）。1918f13e 到目前的 main 沒有改 `src/`。
- qa-p 沒有起（API 額度不足，`lead-api-billing.md`），所以由 qa 實測。
- 範圍：驗收 2。驗收 1 是 `cargo test`，看 PR 的 CI。驗收 3 由使用者確認。
- 本機負載：開始時 `uptime` 的 1 分鐘值是 11.47。

## 驗收 2：test-play 的最大化與全螢幕拖動

- 指令：`tools/headless.sh <build>/omniplay test-play 30`，用暫時的 HOME，設 `NFVIEW_UI_LAYOUT=1`。
- `NFVIEW_UI_SCRIPT`：`2:maximize=on;5:drag=400,300,120,240;9:key=f;12:drag=400,300,100,0;16:key=q`。
- 開啟時的視窗：`window inner=1280x720`。

| 時間 | 操作 | log |
|---|---|---|
| 2.001 | `maximize=on` | 控制列移到 `bar=0,938..1920,1052`，視窗最大化 |
| 5.001 | 最大化時拖動 | `t=5.022 window drag start` |
| 9.001 | `F` | `fullscreen=true via=F`，`geometry fs=true size=1920x1080` |
| 12.001 | 全螢幕時拖動 | `t=12.022 window drag start`，`t=12.039 fullscreen=false via=drag` |
| 12.055 | — | `geometry fs=false size=1920x1052`，回到進全螢幕前的最大化大小 |
| 16.001 | `Q` | `quit via=Q`，結束碼 0 |

- 最大化時：有 `window drag start` 1 行，沒有 `window drag skipped (maximized)`。
- 全螢幕時：同一次拖動先離開全螢幕，再送移動要求。
- 腳本的事件沒有真的輸入序號，視窗沒有真的移動（`docs/usage.md` 的 `drag=` 說明）。實際移動是驗收 3。

### 播放狀態

- 整段 log 沒有 `pause`、`click`、`skipped` 的行。2 次拖動都沒有算成點一下。
- `sync t=5.0s` 與 `sync t=10.0s` 照時間出現，`pts-clock=-0.6ms`。
- 畫格：shown=351，dropped=0（0.00%），15.12 s。`decode_errors=0`。
- 判定：通過。

## 沒有驗證的項目

- 展開卡（REQ-YT-151 (h)）的拖動：驗收 2 沒有要求，這次沒有測。
- 使用者桌面的實際移動：驗收 3，由使用者確認。
