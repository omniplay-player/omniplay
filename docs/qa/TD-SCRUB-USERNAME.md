# qa 報告：TD-SCRUB-USERNAME

- **Issue：** #311
- **說明：** 合併時不需要 qa 實測。本檔只記 rc 的確認（`handoff/RC-v0.5.0-pm.md` 第 11 節）。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **判定：** PASS（短確認，不用實測。`handoff/RC-v0.5.0-pm.md` 第 11 節）
- **日期：** 2026-12-18

| 項目 | 判定 | 證據 |
|---|---|---|
| rc.2 的檔案沒有本機使用者名稱 | PASS | `git grep -c -i <本機使用者名稱> a5726faa`：0 個檔 |
| 沒有真實姓名與 email | PASS | 對使用者的名字與 email 網域各 `git grep -c -i`：0 個檔 |
| 沒有 gmail 帳號 | PASS | `git grep -c -i -E '[a-z0-9._%+-]+@gmail\.com' a5726faa`：0 個檔。`@gmail` 只出現在 `docs/qa/R-youtube-free.md` 第 51 行，是過濾檢查的比對字串，不是帳號 |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
