# qa 報告：DEF-TEST-PROGRESSBAR

- **Issue：** #488（PR #489）
- **合併 commit：** `05545e63`（0.11.0）。測試報告 `docs/test-reports/DEF-TEST-PROGRESSBAR.md`（`c8c01d5d`）。
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** PASS

## 結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| rc.1：release 連跑 10 次 | `release/v0.11.0` 的暫時 worktree，`cargo test --release --locked --lib player_bar::tests::progress_bar_left_button_only` 10 次 | 10 次都是 `1 passed; 0 failed` |
| rc.1：debug 連跑 10 次 | 同上，不加 `--release` | 10 次都是 `1 passed; 0 failed` |
| 合併後：單獨連跑 10 次 | `05545e63`，debug，`cargo test --locked --lib progress_bar_left_button_only` 10 次 | 10 次都是 `1 passed; 0 failed` |
| 合併後：整批連跑 3 次 | `05545e63`，debug，`cargo test --locked` 3 次 | 3 次都是 passed 1150，failed 0 |
| 斷言沒有放寬 | `git diff 05545e63^1 05545e63 -- src/player_bar.rs`：只在測試的每個畫格後清掉 `textures_delta`（沒有 renderer 時，epaint 的 `debug_assert` 會 panic）。斷言沒有改 | PASS |

- 執行環境：qa 用 `git archive` 取出的原始碼與自己的 `CARGO_TARGET_DIR`，不在主 tree 編譯。
- `05545e63` 到 `cb34ccc1` 之間 `src/` 沒有改動。
