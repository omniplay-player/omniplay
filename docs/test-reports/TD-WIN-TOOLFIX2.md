# 測試報告：TD-WIN-TOOLFIX2

- **Issue／PR：** issue #503，PR #507（head `28445df6`）
- **Review：** PASS（head `28445df6`）
- **合併 commit：** `b87609a4`（`tools/issue.py merge 507`）
- **版號線：** v0.14.0（pm 在 `537d7589` 列入目標任務）。只合併到 main，不 pick 到 `release/v0.13.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 .github/workflows/build.yml  |  2 ++
 tools/hooks/ask_guard.py     |  2 ++
 tools/hooks/common.py        |  7 ++--
 tools/hooks/display_guard.py |  8 +++--
 tools/hooks/notify_roles.py  | 29 ++++++++++++++++
 tools/hooks/stop_guard.py    |  3 +-
 tools/hooks/test_hooks_io.py | 82 +++++++++++++++++++++++++++++++++++++++++++-
 tools/nflease.py             | 29 ++++++++++------
 tools/patrol.py              |  8 +++--
 tools/test_nflease.py        | 82 ++++++++++++++++++++++++++++++++++++++++++++
 tools/test_patrol.py         | 36 +++++++++++++++++++
 11 files changed, 269 insertions(+), 19 deletions(-)
```

- 新增 `tools/hooks/notify_roles.py`。`NF_ROLES_FILE` 只改通知的 pane 與提示訊息中的 pane。
- 權限檢查（租約的核准、收回、`display_guard` 的判定）仍只讀 `tools/hooks/roles.json`。
- `patrol.py` 在 Windows 上不做 HUNG 檢查，並在 stderr 說明。子程式改用 `sys.executable`。
- CI 的 checkout 改成 `fetch-depth: 0`，因為 `test_nflease.py` 要比對 `nflease.py` 的舊版。

## 檢查程序

1. 合併前確認 PR head 是 `28445df6`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main 沒有衝突。
3. pm 在 `537d7589` 列入 0.14.0 目標任務後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 507`。
6. 合併後在主 tree 用 `python3 -I -B` 執行 PR 改到的 3 個測試檔。
7. 確認本機沒有設定 `NF_ROLES_FILE`。

改動只有 CI 設定與 `tools/`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| `test_nflease.py` | 第 6 步 | `Ran 52 tests`，`OK`（合併前 48 個） |
| `test_patrol.py` | 第 6 步 | `Ran 27 tests`，`OK`（合併前 26 個） |
| `test_hooks_io.py` | 第 6 步 | `Ran 21 tests`，`OK`（合併前 15 個） |
| 本機設定 | 第 7 步 | 沒有設定。通知照舊送到 `roles.json` 的 pane |
| build、test、clippy | `tools/issue.py merge 507`（platform-merge） | 都通過。合計 passed 1132＋30＝1162，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-507.log` |
| PR 的 Actions | `gh pr checks 507` | `linux` pass（23m19s），`windows` pass（5m4s） |
| 合併與 push | 同 build | `MERGED PR #507` 為 `b87609a4`，已 push main。作者都是 `wusung`。issue #503 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 32.99，等了 980 秒）。build、test、clippy 仍然通過。
- platform 在等待期間又啟動了 1 次 `merge 507`，這次在負載佇列中就停止，沒有執行。main 只有 1 個合併 commit。
- swe 與 review 的 tab、worktree 在 home。platform 沒有關，也沒有刪除。
