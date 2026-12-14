# 測試報告：DEF-FLAKY-ROW

- **Issue／PR：** issue #71，PR #72（head `48a0327`）
- **Review：** PASS（PR #72 留言）
- **合併 commit：** `d7a0fc4`（`tools/issue.py merge 72`，父 commit `4b8077e`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs | 51 ++++++++++++++++++++++++++++++++++++++++++++++++++-
 1 file changed, 50 insertions(+), 1 deletion(-)
```

只改測試。`Loader` 的正式程式沒有改。

## 背景

DEF-MEASURE 第 1 次合併時，`browse::tests::refreshed_row_empties_queue` 失敗 1 次（`src/browse.rs:3089`，`row 2 started`），見 `docs/test-reports/DEF-MEASURE.md`。

PR #72 寫的原因：`Loader::poll()` 收到 1 個 `Done` 後，會立刻啟動下一個 row 工作，並在同一次呼叫中繼續收通道。`FakeSource` 沒有延遲，row 2 的執行緒可能在同一次 `poll()` 中就完成並被收走。這時 `idle()` 已經是 true，`assert!(!l.idle())` 就失敗。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 72` | `MERGED PR #72 (DEF-FLAKY-ROW) as d7a0fc4; pushed main` |
| 一行試播 | `cargo test --release --locked --lib refreshed_row_empties_queue` | 1 passed |
| 驗收條件 2 | 同一個測試連跑 200 次（主 tree） | 0 次失敗。開始時 load average 28.94，結束時 28.83 |
| 驗收條件 4（clippy） | `cargo clippy --release --all-targets` | 只有 `src/engine.rs:2853`，和合併前相同（TD-SEEK-LATENCY 修正） |

## 交給 qa

- 只改測試，沒有可執行的驗收項目。是否需要 qa 核對，由 pm 判定。
