# 測試報告：TD-DEBUG-TEST-DELTA

- **Issue／PR：** issue #293，PR #297（head `54066f0`）
- **Review：** PASS（issue #293 lead 留言）
- **合併 commit：** `86a57b9`（`tools/issue.py merge 297 --force`）
- **版號線：** 只改測試，不列入版本（lead 指示）
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs         | 14 ++++++++------
 src/browse_details.rs |  5 ++++-
```

只改測試輔助函式 `pass` 與 `browse_details` 的測試。丟棄 egui 輸出前清除還沒套用的材質更新。debug profile 的 epaint assert 不再觸發。正式程式碼沒有改動。

## 檢查程序

1. 合併前確認 PR head 是 `54066f0`。`git merge-tree` 對 main 沒有衝突。
2. 第 1 次執行 `tools/issue.py merge 297`：`ISSUE FAIL TD-DEBUG-TEST-DELTA is not a target of v0.5.0 and the line is not cut yet`。lead 已指示不列版本，所以加 `--force` 再執行。
3. 在 `../wt/platform-merge` 用 debug profile 執行 `cargo test --locked --lib`。暫時的 `XDG_DATA_HOME`。build 前 `nfperf.lock` 沒有人持有。platform-merge 和合併 commit 的差異只有 `AGENTS.md` 與 `tools/` 的 2 個檔，`src` 相同。

這次只改測試，執行檔不變，所以沒有執行 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy（release） | `tools/issue.py merge 297 --force`（platform-merge） | 都通過。lib 742 passed，4 ignored，0 failed（和前次相同）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-297.log` |
| 合併與 push | 同上 | `MERGED PR #297 (TD-DEBUG-TEST-DELTA) as 86a57b9; pushed main` |
| debug profile 全部 lib 測試 | `cargo test --locked --lib` | `742 passed; 0 failed; 4 ignored`。PR #290 記錄的 10 個失敗都通過 |

## 注意事項

- PR #297 記錄 `browse::tests::start_flag_waiting_then_start` 在 debug 全部執行時失敗過 1 次。和材質無關，pm 已登錄 TD-FLAKY-START-FLAG。這次執行沒有失敗。
