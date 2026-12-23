# 測試報告：TD-ISSUE-UTF8

- **Issue／PR：** issue #481，PR #482（head `a77a82f2`）
- **Review：** PASS（head `a77a82f2`）
- **合併 commit：** `5dd396c1`（`tools/issue.py merge 482`）
- **版號線：** v0.11.0（pm 在 `6ff594be` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 tools/issue.py      | 21 ++++++++++-----
 tools/test_issue.py | 74 +++++++++++++++++++++++++++++++++++++++++++++++++++--
 2 files changed, 86 insertions(+), 9 deletions(-)
```

- `issue.py` 讀寫 `gh` 與 `git` 的輸出、`roles.json`、`next.md`、merge log 時，明確用 UTF-8。
- stdout 與 stderr 改成 UTF-8。`gh` 與 `git` 輸出的非 UTF-8 位元組改成取代字元，不再丟出例外。

## 檢查程序

1. 合併前確認 PR head 是 `a77a82f2`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 依交接單的順序，從 origin/main 依序模擬合併 6 個 PR。`git merge-tree` 都沒有衝突。
3. pm 在 `6ff594be` 列入目標任務後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 482`。
6. 合併後在主 tree 執行 `python3 -I tools/test_issue.py`。
7. 合併後的 `issue.py` 在下一個 PR（#484）的合併、本報告後的 `comment` 都用到。

改動只有 `tools/`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 單元測試 | 第 6 步 | `Ran 13 tests`，`OK` |
| 實際使用 | 第 7 步 | `tools/issue.py merge 484` 正常完成（`MERGED PR #484`） |
| build、test、clippy | `tools/issue.py merge 482`（platform-merge） | 都通過。合計 passed 1118＋30＝1148，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-482.log` |
| PR 的 Actions | `gh pr checks 482` | `linux` pass（3m35s），`windows` pass（1m45s） |
| 合併與 push | 同 build | `MERGED PR #482` 為 `5dd396c1`，已 push main。作者都是 `wusung`。issue #481 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 28.67）。build、test、clippy 仍然通過。
- 合併後，主 tree 上所有 agent 用的 `issue.py` 立刻改用新版。
- swe 與 review 的 tab 在 home，platform 沒有關。
