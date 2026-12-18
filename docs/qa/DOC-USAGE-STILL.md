# qa 報告：DOC-USAGE-STILL

- **Issue：** #265
- **說明：** 合併時不需要 qa 實測。本檔只記 rc 的確認（`handoff/RC-v0.5.0-pm.md` 第 11 節）。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **判定：** PASS（短確認，不用實測。`handoff/RC-v0.5.0-pm.md` 第 11 節）
- **日期：** 2026-12-18

| 項目 | 判定 | 證據 |
|---|---|---|
| rc.2 的 `docs/usage.md` 有本任務改的段落 | PASS | `git show a5726faa:docs/usage.md` 第 523 行：「還在觀看嗎」的條件是「同一部影集連續播放 3 集（第 1 集可以是手動開始的），而且這 3 集中沒有按鍵或滑鼠操作時」 |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
