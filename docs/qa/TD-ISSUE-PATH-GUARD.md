# qa 報告：TD-ISSUE-PATH-GUARD

- **Issue：** #319（PR #320）
- **合併 commit：** `8225d58c`。主 tree `3c588a30` 的 `tools/issue.py`。
- **日期：** 2026-12-17
- **方式：** 工具任務，不需要帳號實測（lead 在 #319 的留言）。在主 tree 對 issue #319 送 2 個含本機路徑的內文，確認工具拒絕送出，GitHub 上沒有新留言。路徑用假的名稱，檢查失效時也不會公開真實的使用者名稱。

## 結果：PASS

| 項目 | 指令或內文 | 結果 |
|---|---|---|
| 單元測試 | `python3 -I tools/test_issue.py` | `Ran 7 tests`，`OK` |
| 家目錄路徑 | `tools/issue.py comment 319 --role qa --body-file <檔>`，第 2 行是 `/home/example/x.md` | `issue.py: body has local path (line 2): use ~/ or a file name`，exit 1。訊息沒有該行的內容 |
| scratchpad 路徑 | 同上，第 2 行是 `/tmp/claude-0/s/x.png` | 同上，exit 1 |
| GitHub 上的留言 | `gh issue view 319 --json comments` | 2 次都沒有 qa 的新留言。這段時間只有 lead（12:40:41Z）與 pm（12:40:48Z）的留言 |
| 正常送出 | 本報告的結果留言（只有 `~/` 與檔名） | 送出成功 |

## 原始資料

- qa scratchpad 的 `pg/b1.md`、`pg/b2.md`（本機，沒有 commit）。
