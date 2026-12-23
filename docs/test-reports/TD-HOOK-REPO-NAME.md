# 測試報告：TD-HOOK-REPO-NAME

- **Issue／PR：** issue #518，PR #520（head `218a0783`）
- **Review：** PASS（head `218a0783`）
- **合併 commit：** `c917cc13`（`tools/issue.py merge 520`）
- **版號線：** v0.14.0（pm 在 `db7c622d` 列入目標任務）
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/display_guard.py      | 26 ++++++++++---
 tools/hooks/test_display_guard.py | 78 +++++++++++++++++++++++++++++++++++++++
 2 files changed, 99 insertions(+), 5 deletions(-)
```

- `display_guard` 的舊規則不讀 `gh` 與 `tools/issue.py` 開頭的指令段。這 2 種指令只送出給它們的文字，例如 repo 名稱與內文。
- 只讀文字再印到 stdout 的 heredoc（例如 `cat <<EOF`）不當成指令。有 `>` 時仍然檢查，因為內容可能寫成腳本檔。
- 唯讀指令加上 `head`、`tail`、`jq`、`wc`、`sleep`、`start-sleep`。
- PowerShell 的 `&&` 與 `||` 算成指令的分隔。

## 檢查程序

1. 合併前確認 PR head 是 `218a0783`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #517 都沒有衝突。
3. pm 在 `db7c622d` 列入目標任務後才合併。沒有用 `--force`。合併順序在 PR #517 之後。
4. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 520`。
6. 合併後在主 tree 執行 `python3 -I -B tools/hooks/test_display_guard.py`。
7. 合併後的 hook 在本報告之後的指令都會用到。

改動只有 `tools/hooks/`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 單元測試 | 第 6 步 | `Ran 98 tests`，`OK`。`def test_` 從 65 個加到 70 個 |
| build、test、clippy | `tools/issue.py merge 520`（platform-merge） | 都通過。合計 passed 1147＋31＝1178，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-520.log` |
| PR 的 Actions | `gh pr checks 520` | `linux` pass（7m4s），`windows` pass（5m24s） |
| 合併與 push | 同 build | `MERGED PR #520` 為 `c917cc13`，已 push main。作者都是 `wusung`。issue #518 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 23.57，等了 165 秒）。build、test、clippy 仍然通過。
- 合併後，主 tree 上所有 agent 的 hook 立刻改用新版。
- 已刪除 worktree `../wt/TD-HOOK-REPO-NAME-swe-246/`，分支保留。
