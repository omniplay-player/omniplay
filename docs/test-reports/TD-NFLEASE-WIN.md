# 測試報告：TD-NFLEASE-WIN

- **Issue／PR：** issue #469，PR #473（head `d107ec4d`）
- **Review：** PASS（head `d107ec4d`）
- **合併 commit：** `156ad297`（`tools/issue.py merge 473`）
- **版號線：** v0.11.0（pm 在 `6ff594be` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/display_guard.py      |  24 ++
 tools/hooks/test_display_guard.py |  20 ++
 tools/nflease.py                  | 684 +++++++++++++++++++++++++++++++++++---
 tools/test_nflease.py             | 423 ++++++++++++++++++++++-
 4 files changed, 1113 insertions(+), 38 deletions(-)
```

- `tools/nflease.py` 加 home 的租約：本機有 `grant --machine home`、`collect`、`revoke`、`confirm`，home 有 `status`、`run`、`return`。
- `display_guard.py` 在 Windows 上擋 `nflease.py receive` 與 `withdraw`。Linux 的訊息不變。

## 檢查程序

1. 合併前確認 PR head 是 `d107ec4d`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。
2. 依交接單的順序，從 origin/main 依序模擬合併 6 個 PR（#473、#477、#483、#478、#482、#484）。`git merge-tree` 都沒有衝突。
3. pm 在 `6ff594be` 列入目標任務後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions（`linux`、`windows`）都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 473`。
6. 6 個 PR 都合併後，在主 tree 執行 `python3 -I tools/test_nflease.py`、`python3 -I tools/hooks/test_display_guard.py`、`python3 -I tools/hooks/test_hooks_io.py`。

改動只有 `tools/`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 租約工具測試 | 第 6 步 `test_nflease.py` | `Ran 48 tests`，`OK` |
| hook 測試 | 第 6 步 `test_display_guard.py`、`test_hooks_io.py` | `Ran 65 tests`，`OK`。`Ran 7 tests`，`OK` |
| build、test、clippy | `tools/issue.py merge 473`（platform-merge） | 都通過。合計 passed 1104＋29＝1133，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-473.log` |
| PR 的 Actions | `gh pr checks 473` | `linux` pass（3m7s），`windows` pass（1m40s） |
| 合併與 push | 同 build | `MERGED PR #473` 為 `156ad297`，已 push main。作者都是 `wusung`。issue #469 已關閉 |

## 其他

- 第 6 步在 6 個 PR 都合併後執行，所以 hook 測試數含 #477 加的測試。
- 2 台實跑（真的 ssh 與 home 的播放）沒有在本機做。PR 說明列為沒有驗到的項目。
- 合併時 `lowload=0`（`load_max` 31.39）。build、test、clippy 仍然通過。
- swe 與 review 的 tab 在 home，platform 沒有關。
