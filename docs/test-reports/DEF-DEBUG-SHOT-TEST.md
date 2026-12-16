# 測試報告：DEF-DEBUG-SHOT-TEST

- **Issue／PR：** issue #288，PR #290（head `a6c2d54`）
- **Review：** PASS（issue #288 lead 留言）
- **合併 commit：** `a3cec0a`（`tools/issue.py merge 290`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/ui.rs | 5 ++++-
```

只改測試輔助函式 `shot_commands`。丟棄 egui 輸出前清除還沒套用的材質更新，debug profile 的 epaint assert 不再觸發。正式程式碼沒有改動。

## 檢查程序

1. 合併前確認 PR head 是 `a6c2d54`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 290`。
3. 在 `../wt/platform-merge`（`src` 和合併 commit 相同）用 debug profile 執行 `cargo test --locked --lib ui::tests::shot_only_for_test_content`。暫時的 `XDG_DATA_HOME`。build 前 `nfperf.lock` 沒有人持有。

這次只改測試，執行檔不變，所以沒有執行 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy（release） | `tools/issue.py merge 290`（platform-merge） | 都通過。lib 733 passed，4 ignored，0 failed（和前次相同）。`omniplay` 執行檔 23 passed。`shot_only_for_test_content ... ok`。log `docs/test-reports/.merge-PR-290.log` |
| 合併與 push | 同上 | `MERGED PR #290 (DEF-DEBUG-SHOT-TEST) as a3cec0a; pushed main` |
| debug profile | `cargo test --locked --lib ui::tests::shot_only_for_test_content` | `test ui::tests::shot_only_for_test_content ... ok`，`1 passed; 0 failed`。build 2m 37s |

## 沒有驗證的項目

- debug profile 的整套 `cargo test --lib`：PR #290 記錄還有 10 個測試因同一個 assert 失敗（`browse.rs` 9 個、`browse_details.rs` 1 個），不在 Scope。PR 建議另開任務。
