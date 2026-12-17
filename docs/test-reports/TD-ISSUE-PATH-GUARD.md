# 測試報告：TD-ISSUE-PATH-GUARD

- **Issue／PR：** issue #319，PR #320（head `49f8ad0`）
- **Review：** PASS（issue #319 lead 留言）
- **合併 commit：** `8225d58c`（`tools/issue.py merge 320 --force`）
- **版號線：** 工具任務，不列入版本（lead 同意豁免版本範圍檢查）
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/workflow/issues.md |   5 ++
 tools/issue.py          |  30 ++++++++--
 tools/test_issue.py     | 153 ++++++++++++++++++++++++++++++++++++++++++++++++
```

`tools/issue.py` 送到 GitHub 前檢查內文與標題。有家目錄的完整路徑或 scratchpad 的完整路徑時，拒絕送出，印行號，exit 1（決定 116 補充 8）。

## 檢查程序

1. 合併前確認 PR head 是 `49f8ad0`，分支的基底是新歷史。`git merge-tree` 對 main 沒有衝突。主 tree 未 push 的 commit 作者都是 `wusung`。
2. 第 1 次執行 `tools/issue.py merge 320`：`ISSUE FAIL TD-ISSUE-PATH-GUARD is not a target of v0.5.0 and the line is not cut yet`。lead 同意豁免後，加 `--force` 再執行。
3. 執行 `tools/` 的 Python 測試。
4. 不送請求，在本機載入 `tools/issue.py`，用 `check_local_paths` 檢查 5 種內文。

這次沒有改 `src`，執行檔不變，所以沒有執行 regress。用真的 issue 實測擋下的步驟沒有做：檢查失效時，含家目錄路徑的文字會公開。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 320 --force`（platform-merge） | 都通過。lib 782 passed，4 ignored，0 failed（和前次相同）。`omniplay` 執行檔 24 passed。log `docs/test-reports/.merge-PR-320.log` |
| 合併與 push | 同上 | `MERGED PR #320 (TD-ISSUE-PATH-GUARD) as 8225d58c` |
| `test_issue.py` | `python3 -I tools/test_issue.py` | `Ran 7 tests`，`OK` |
| 其他工具測試 | `test_patrol.py`、`test_release.py`、`test_nflease.py`、`tools/hooks` | 都是 OK |
| 家目錄路徑（第 2 行） | `check_local_paths` | 擋下：`body has local path (line 2)`，exit 1 |
| scratchpad 路徑 | 同上 | 擋下：`line 1`，exit 1 |
| `~/a.md`、`wide.png`、網址中的 home 路徑 | 同上 | 放行 |
