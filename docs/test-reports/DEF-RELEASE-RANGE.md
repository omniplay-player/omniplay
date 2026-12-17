# 測試報告：DEF-RELEASE-RANGE

- **Issue／PR：** issue #337，PR #339（head `c79d30e`）
- **Review：** PASS（issue #337 lead 留言）
- **合併 commit：** `3b29bb05`（`tools/issue.py merge 339 --force`）
- **版號線：** v0.5.0 的修正，只進 main。lead 同意用 `--force` 跳過版本範圍檢查。照 `handoff/RC-v0.5.0-pm.md` 第 7 節，不 pick 到 `release/v0.5.0`
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/workflow/release.md |   8 +++
 tools/release.py         |  54 ++++++++++++++------
 tools/test_release.py    | 125 ++++++++++++++++++++++++++++++++++++++-
```

`tools/release.py` 的 2 個修正：

- `check_base()`：算任務範圍前，確認 base 與 rev 有共同的歷史。沒有時停下，提示執行 `git fetch --force --tags origin`。`rc` 在 build、安裝、打 tag 前檢查，失敗時不留下一半的 rc。
- `tilde()`：報告與輸出中家目錄下的路徑寫成 `~/`。

## 檢查程序

1. 合併前確認 PR head 是 `c79d30e`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 339 --force`。
4. 在主 tree 執行 `python3 -I tools/test_release.py -v`。
5. 用 `release.tasks_in('release/v0.5.0', 'v0.4.0')` 乾跑任務清單。本機 tag 已在 2026-12-17 更新成新歷史。
6. 執行 `python3 -I tools/release.py promote 0.5.0 --check` 與 `status`，確認沒有錯誤。

只改 `tools/` 與文件，執行檔不變，所以不跑 regress。platform 沒有打 tag、沒有安裝。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 單元測試 | `tools/test_release.py -v` | `Ran 23 tests`，`OK`（前次 19 個）。新增的測試：`test_stale_base_stops_before_build`、`test_base_with_picks_is_valid`、`test_tasks_only_in_range_and_tilde_paths`、`Tilde.test_paths`，都是 ok |
| 2. 乾跑任務清單 | `tasks_in('release/v0.5.0', 'v0.4.0')` | 45 個，和 2026-12-17 本機 tag 更新後的結果相同，沒有 0.4.0 以前的任務。和 next.md 的 41 個差 8 個，原因見 `docs/releases/v0.5.0-rc.1.md` 的「注意」 |
| 2. promote 檢查 | `promote 0.5.0 --check` | `PROMOTE WAIT`，結束碼 2（等 qa 報告、pm 判定、changelog），沒有錯誤 |
| 3. PR 的 Actions | `gh pr checks 339` | `linux` pass（3m2s），`windows` pass（1m25s） |
| build、test、clippy | `tools/issue.py merge 339 --force`（platform-merge） | 都通過。lib 814 passed，4 ignored，0 failed（前次 814）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-339.log` |
| 合併與 push | 同上 | 合併與 push 都完成（`origin/main` 是 `3b29bb05`），PR 是 MERGED，issue #337 已關閉 |

## 合併工具的錯誤

`issue.py merge` 在 push 之後更新 issue #337 的 label 時，GitHub 回傳 GraphQL 錯誤（`Something went wrong while executing your query`），工具停下，沒有印 `MERGED` 行。platform 用 `gh issue edit 337 --add-label role:qa --add-label status:merged` 重試，GitHub 仍回傳同一個錯誤，但 label 已經加上。lead 先前更新這個 issue 的 label 時，也遇到同樣的錯誤。

## rc.2 時要確認的事

- 報告的任務清單只有 0.5.0 的任務。
- 報告與輸出的路徑寫成 `~/`。

## 其他

- qa 不用帳號實測：只改 `tools/` 與文件。
