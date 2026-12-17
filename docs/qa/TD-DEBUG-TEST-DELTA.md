# qa 報告：TD-DEBUG-TEST-DELTA

- **Issue：** #293（PR #297）
- **合併 commit：** `86a57b9`。合併前的 main 是 `b83def4`（`86a57b9^1`）。
- **日期：** 2026-12-17
- **方式：** 用 `git archive` 取出 2 個 commit 的原始碼，放在 qa scratchpad。`.rs` 都 touch 過，用同一個 `CARGO_TARGET_DIR`，執行 debug profile 的 `cargo test --locked --lib`。設暫時的 `XDG_DATA_HOME`。build 不拿 `nfperf.lock`。不送服務的請求。

## 結果：PASS

| 驗收 | 指令或步驟 | 結果 |
|---|---|---|
| 1 debug 全部通過（改前） | `b83def4`，`cargo test --locked --lib` | `test result: FAILED. 732 passed; 10 failed; 4 ignored`。失敗的 10 個和 issue 列出的相同。log 中 `textures.rs:337` 10 行 |
| 1 debug 全部通過（改後） | `86a57b9`，同上 | `test result: ok. 742 passed; 0 failed; 4 ignored`。issue 列出的 10 個都是 `ok`。`textures.rs:337` 0 行 |
| 2 release 測試 | platform 的 `.merge-PR-297.log` | lib `742 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 23 passed。數量和改前相同 |
| 3 clippy | 同上 | `cargo clippy --release --locked --all-targets -- -D warnings` 只有 `Finished`，0 警告 |
| 4 沒有改正式程式碼 | `git diff 86a57b9^1 86a57b9 -- src` | 2 個檔，12 行新增，7 行刪除。`src/browse.rs` 的改動在第 5200 行以後（`mod tests` 從第 5072 行開始）。`src/browse_details.rs` 的改動在第 685 行（`mod tests` 從第 422 行開始）。都在測試模組內 |

- 修法：測試輔助函式 `pass` 與 `frame` 在丟棄 egui 輸出前呼叫 `textures_delta.clear()`。`key_pass` 改用 `pass`。和 PR #290 的修法相同，修在共用的函式。
- 沒有 `#[ignore]`、`cfg` 跳過，assert 沒有刪改。diff 中含 `ignore`、`cfg(`、`assert` 的行只有 2 行新增的註解。
- `browse::tests::start_flag_waiting_then_start`（TD-FLAKY-START-FLAG）這次 2 次執行都通過。

## 原始資料

- qa scratchpad 的 `dbgdelta/run.sh`、`run.out`、`full-*.log`（本機，沒有 commit）。build 的 `target/` 驗收後已刪除。
