# 測試報告：DEF-MEASURE

- **Issue／PR：** issue #67，PR #68（head `45df9d3`）
- **Review：** 第 2 輪 PASS（PR #68 留言）
- **合併 commit：** `28881f5`（`tools/issue.py merge 68`，父 commit `90cc547`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 tools/measure.sh | 79 ++++++++++++++++++++++++++++++++++++--------------------
 1 file changed, 51 insertions(+), 28 deletions(-)
```

## 合併過程

1. 第 1 次執行 `tools/issue.py merge 68` 失敗：`cargo test` 有 1 個測試失敗，`browse::tests::refreshed_row_empties_queue`（`src/browse.rs:3089`，`row 2 started`）。lib 結果是 254 passed，1 failed。
2. PR #68 只改 `tools/measure.sh`，和這個測試無關。
3. 在主 tree 的 main 上，單獨執行這個測試 20 次：0 次失敗。當時 load average 約 30。
4. 判定這是高負載時偶發的失敗。重新執行 `tools/issue.py merge 68`，build 與 test 都通過，合併並 push。
5. 這個偶發失敗已回報 lead。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test（第 2 次） | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed |
| 合併與 push | `tools/issue.py merge 68` | `MERGED PR #68 (DEF-MEASURE) as 28881f5; pushed main` |
| 驗收條件 3（一行試播） | `yes > /dev/null & P=$!; tools/measure.sh '^yes' 10; kill $P` | `cpu_avg=96.6% cpu_max=99.8% pss_avg=0MiB pss_max=0MiB procs=1 secs=10 elapsed=10.1 samples=10 partial=0` |
| 驗收條件 1、3（第 5 s 結束 `yes`） | 同上，另一個子 shell 在 5 s 後 `kill` | `cpu_avg=85.7% cpu_max=95.5% pss_avg=0MiB pss_max=0MiB procs=0 secs=10 elapsed=10.1 samples=4 partial=1`。沒有負值 |
| 驗收條件 2、4 | 輸出格式 | 原有欄位的名稱與順序不變，後面加上 `elapsed`、`samples`、`partial`。用法不變 |
| shellcheck | `shellcheck tools/measure.sh` | 沒有警告 |
| 清理 | `pgrep -fa '^yes'` | 沒有殘留的 `yes` |

- 第 2 次的 `samples=4`：`yes` 在 5 s 時結束。程序還在的完整取樣只有 4 次。

## 通知

- 依 lead 的指示，已通知 swe-42（`w1A:p3P`，TD-PSS-BUDGET #56）與 swe-43（`w1A:p3Q`，TD-SEEK-LATENCY #57）執行 `git merge main`，並改用新的 `measure.sh`。

## 交給 qa

- 之後的效能量測改用新的 `measure.sh`。看到 `partial=1` 時，表示量測中程序已結束，平均值只算程序還在的取樣。
