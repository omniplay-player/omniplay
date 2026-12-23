# 測試報告：TD-AGENTTAB-CP950

- **Issue／PR：** issue #492，PR #493（head `5f97ef6c`）
- **Review：** PASS（head `5f97ef6c`）
- **合併 commit：** `0697f860`（`tools/issue.py merge 493`）
- **版號線：** v0.13.0（pm 在 `3737f0b7` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 tools/agent_tab.py      |  8 ++++-
 tools/test_agent_tab.py | 83 +++++++++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 90 insertions(+), 1 deletion(-)
```

- `agent_tab.py` 用 UTF-8 讀 `herdr` 的輸出。不是 UTF-8 的位元組改成取代字元，不再丟出例外。
- stdout 與 stderr 改成 UTF-8。Windows 的預設字碼頁（CP950）不再造成錯誤。
- 測試加 3 個。測試用假的 `herdr` 程式輸出中文的 UTF-8 位元組。

## 檢查程序

1. 合併前確認 PR head 是 `5f97ef6c`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main 沒有衝突。
3. pm 在 `3737f0b7` 列入目標任務後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 493`。
6. 合併後在主 tree 執行 `python3 -I tools/test_agent_tab.py`。

改動只有 `tools/`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 單元測試 | 第 6 步 | `Ran 15 tests`，`OK`（合併前 12 個） |
| build、test、clippy | `tools/issue.py merge 493`（platform-merge） | 都通過。合計 passed 1125＋30＝1155，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-493.log` |
| PR 的 Actions | `gh pr checks 493` | `linux` pass（5m41s），`windows` pass（1m53s） |
| 合併與 push | 同 build | `MERGED PR #493` 為 `0697f860`，已 push main。作者都是 `wusung`。issue #492 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 27.79）。build、test、clippy 仍然通過。
- 本任務先於 TD-HOOKS-HOME-NOTIFY（PR #495）合併。
- swe 與 review 的 tab、worktree 在 home。platform 沒有關，也沒有刪除。
