# qa 報告：DEF-FLAKY-ROW

- **Issue：** issue #71（合併 `d7a0fc4`）
- **版本：** main `d5ff8a7`
- **日期：** 2026-12-14
- **執行環境：** 主 tree。不開視窗，不連 Netflix。load average 約 22。
- **結論：** PASS。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 只改測試 | PASS | diff 的 2 個區塊都在 `src/browse.rs` 的 `mod tests`（第 2590 行起）之內 |
| 一行試播 | PASS | `cargo test --release --locked --lib refreshed_row_empties_queue`：`1 passed; 0 failed` |
| 連跑 100 次 | PASS | 0 次失敗。platform 另跑 200 次，0 次失敗 |

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **檢查對象：** `docs/releases/v0.3.0-rc.1.log`（platform 出 rc 時的 build 與 test）
- **日期：** 2026-12-14
- **結論：** PASS。

| 項目 | 結果 | 證據 |
|---|---|---|
| `cargo test` | PASS | rc build log：lib 265 passed，0 failed |
| 一行試播的測試 | PASS | rc build log：`browse::tests::refreshed_row_empties_queue ... ok` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
