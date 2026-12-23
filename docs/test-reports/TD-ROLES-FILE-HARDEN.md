# 測試報告：TD-ROLES-FILE-HARDEN

- **Issue／PR：** issue #516，PR #519（head `ffe45971`）
- **Review：** PASS（head `ffe45971`）
- **合併 commit：** `51e5a2ff`（`tools/issue.py merge 519`）
- **版號線：** v0.17.0（pm 在 `35dec2ae` 列入目標任務）。只合併到 main
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/notify_roles.py  | 57 ++++++++++++++++++++++++++++++++++++--------
 tools/hooks/test_hooks_io.py | 17 +++++++++++++
 tools/issue.py               |  6 ++++-
 tools/test_issue.py          | 52 +++++++++++++++++++++++++++++++++++++++-
 tools/test_nflease.py        | 22 ++++++++++++++++-
 5 files changed, 141 insertions(+), 13 deletions(-)
```

- `NF_ROLES_FILE` 的 pane 值要是字串、最多 64 字元、符合 pane 格式。不合格時用預設 pane，並在 stderr 印 1 次警告。
- `tools/issue.py` 改用同一個函式。檔案裡多出的角色不能用在 `--notify`。
- 只改工具，不改執行檔。

## 檢查程序

1. 合併前確認 PR head 是 `ffe45971`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.17.0 目標任務中（`35dec2ae`）。沒有用 `--force`。
3. 確認 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 519`。在 PR #523 之後合併。
5. 在主 tree（`51e5a2ff`）執行改到的 3 個測試檔。
6. 只改工具，不執行 regress。用 `git diff` 確認 `src`、`tests`、`cdm`、`Cargo.toml`、`Cargo.lock` 和 PR #523 的合併 commit 相同。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 519`（platform-merge） | 都通過。合計 passed 1163＋31＝1194，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-519.log` |
| 工具的測試 | 第 5 步 | `test_issue.py` Ran 23 OK，`test_nflease.py` Ran 53 OK，`test_hooks_io.py` Ran 23 OK |
| 執行檔的程式碼 | 第 6 步 | `git diff 44137dc3 51e5a2ff` 在上述路徑沒有差異 |
| PR 的 Actions | `gh pr checks 519` | `linux` pass（8m36s），`windows` pass（4m16s） |
| 合併與 push | 同 build | `MERGED PR #519` 為 `51e5a2ff`，已 push main。作者都是 `wusung`。issue #516 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 19.78）。
- `tools/patrol.py` 也讀 `NF_ROLES_FILE`，不在本任務範圍，沒有改（PR 內文）。
- home 的 PR，本機沒有 worktree。
