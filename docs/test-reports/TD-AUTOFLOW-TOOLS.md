# 測試報告：TD-AUTOFLOW-TOOLS

- **Issue／PR：** issue #582，PR #590（分支 `TD-AUTOFLOW-TOOLS`，head `7188b62c`）
- **Review：** 第 1 次 FAIL（head `e26ae474`，缺 `--self --slot trial` 的測試）。重審 PASS（head `7188b62c`）
- **合併 commit：** `f5ce1736`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 tools/issue.py         |  20 +++++---
 tools/nflease.py       |  57 ++++++++++++++++++++-
 tools/rereview.py      | 131 +++++++++++++++++++++++++++++++++++++++++++++++++
 tools/test_issue.py    |  10 ++++
 tools/test_nflease.py  |  91 +++++++++++++++++++++++++++++++++-
 tools/test_rereview.py |  88 +++++++++++++++++++++++++++++++++
 6 files changed, 385 insertions(+), 12 deletions(-)
```

- `tools/rereview.py`：合併 main 後的重審比對。`nflease.py grant --self`。`issue.py pr` 通知 platform。

## 檢查程序

決定 186 與 191（`docs/process/autoflow.md` 第 4.2、4.4 節）：只改 `tools/` 的 PR 不跑 `cargo build`、`cargo test`、`tools/regress.sh`。測試結果看 PR 的 CI。

1. 確認 PR head 是 `7188b62c`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認改動只在 `tools/`。目標任務行有 TD-AUTOFLOW-TOOLS。
3. 確認 PR 的 Actions 都通過。
4. 在暫時的 worktree 把分支合進 main，執行改動的 Python 測試。
5. 在主 tree 合併，檢查作者與本機路徑後 push。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 590` | `linux` pass（9m17s），`windows` pass（6m7s） |
| 暫時合併的測試 | `tools/test_issue.py` | `Ran 25 tests`，`OK` |
| 暫時合併的測試 | `tools/test_nflease.py` | `Ran 63 tests`，`OK` |
| 暫時合併的測試 | `tools/test_rereview.py` | `Ran 4 tests`，`OK` |
| 合併與 push | 第 5 步 | `f5ce1736`，已 push main。作者都是 `wusung` |

## 其他

- 合併後 TD-CI-MERGE-FLOW（PR #639）的 `tools/issue.py` 和 main 衝突（`build_parser()`），已退回作者合併 main。
