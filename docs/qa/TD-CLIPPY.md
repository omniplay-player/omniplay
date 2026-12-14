# qa 報告：TD-CLIPPY

- **Issue：** issue #65（合併 `f39a56d`）
- **版本：** main `9556a58`（執行檔 13:33:17 build，含 `f39a56d`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree。不開視窗，不連 Netflix。
- **結論：** PASS。沒有看到行為改變。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 clippy | PASS | `cargo clippy --release --all-targets`：只剩 1 個警告，`src/engine.rs:2853`。issue 把它除外，交給 TD-SEEK-LATENCY |
| 2 改動內容 | PASS | 逐行讀 diff：`if let` 合併成 let chain、`div_ceil`、`is_multiple_of`、`rsplit` 的字元陣列、刪除多餘的 `mut` 與 `- 0`。執行順序與條件不變 |
| 3 `test-index video` | PASS | 和 v0.2.0-rc.1 的輸出比對，18 行中只有第 1 行的 `load=` 耗時不同（501 ms 與 422 ms）。`tfdt: 10/10 match; range requests: 11 (all 206)` |
| 3 播放回歸 | 引用 | platform 的 `test-play 30`（`dropped=0`、`nonmono=0`）與 `test-audio 20`（`diff=+0.00ms`）。qa 沒有重跑 |

## 觀察

- `audio.rs` 的 `swr_convert` 第 2 個參數從 `&mut optr` 改成 `&optr`。這個參數是指向輸出緩衝區的指標陣列，函式不改陣列本身，只寫入緩衝區，所以結果相同。`test-audio` 的結果佐證。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **檢查對象：** tag `v0.3.0-rc.1` 的原始碼，在暫時的 worktree（`git worktree add --detach`）執行。之後刪除 worktree
- **日期：** 2026-12-14
- **結論：** PASS。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 clippy | PASS | `cargo clippy` 加 `-D warnings`：`clippy rc=0` |
| 3 回歸 | PASS | `tools/regress.sh`（rc 對 main 的基準）：`summary pass=16 diff=0`，見 `docs/qa/TD-REGRESS.md` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/clippy030.log`（本機，沒有 commit）。
