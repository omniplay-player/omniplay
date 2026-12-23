# 測試報告：TD-MERGE-DEBUG-TEST

- **Issue／PR：** issue #490，PR #491（head `b1813525`）
- **Review：** PASS（head `b1813525`）
- **合併 commit：** `9cf075ac`（`tools/issue.py merge 491`）
- **版號線：** v0.12.0（0.11.0 切線後，pm 在 `5930fb93` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 .github/workflows/build.yml |  2 ++
 docs/workflow/issues.md     | 10 ++++--
 tools/issue.py              | 25 +++++++++++++-
 tools/test_issue.py         | 84 +++++++++++++++++++++++++++++++++++++++++++++
 4 files changed, 117 insertions(+), 4 deletions(-)
```

- CI 的 `linux` job 加跑 debug 編譯的 `cargo test --locked`（lead 決定 153）。
- `issue.py merge` 先確認 PR 目前 head 的 `linux` check 通過。check 失敗、還在跑或沒有 check 時拒絕。`--force` 不略過這項檢查。
- `docs/workflow/issues.md` 的 merge 步驟改成 5 步。

## 檢查程序

1. 合併前確認 PR head 是 `b1813525`，最新 review 的 head 也是它。分支的基底是新歷史。`git merge-tree` 對 main 沒有衝突。
2. 依交接單，0.11.0 切線（main `cb34ccc1`）與 `v0.11.0-rc.1` 完成後才合併。pm 在 `5930fb93` 列入 0.12.0 目標任務。沒有用 `--force`。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 491`。這一次用的是合併前的 `issue.py`。
5. 用 `gh run view --job <linux job> --log` 讀 PR #491 的 `linux` job，確認 debug 編譯的 `cargo test --locked` 有執行。
6. 合併後在主 tree 執行 `python3 -I tools/test_issue.py`。
7. 合併後在主 tree 用 Python 呼叫新的 `linux_ci()`。只讀 PR 資料，不合併。
   - PR #491，傳入目前的 head。
   - PR #489，傳入錯的 head（40 個 `0`）。

改動只有 CI 設定、文件與 `tools/`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| CI 的 debug 測試 | 第 5 步 | `Run cargo test --locked`：lib `1120 passed; 0 failed`，`omniplay` `30 passed; 0 failed` |
| 單元測試 | 第 6 步 | `Ran 19 tests`，`OK` |
| `linux_ci()`：check 通過 | 第 7 步，PR #491 | 回傳 `None`（放行） |
| `linux_ci()`：head 不同 | 第 7 步，PR #489 | `PR #489 head 5ee49198b changed after review of 000000000; review again` |
| build、test、clippy | `tools/issue.py merge 491`（platform-merge） | 都通過。合計 passed 1120＋30＝1150，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-491.log` |
| PR 的 Actions | `gh pr checks 491` | `linux` pass（4m58s），`windows` pass（2m7s） |
| 合併與 push | 同 build | `MERGED PR #491` 為 `9cf075ac`，已 push main。作者都是 `wusung`。issue #490 已關閉 |

## 其他

- 新的 CI 檢查從下一次 `issue.py merge` 開始生效。
- check 失敗與還在跑的路徑由 `test_issue.py` 的假資料測試涵蓋，platform 沒有對真的 PR 觸發。
- worktree `TD-MERGE-DEBUG-TEST-swe-238` 已刪除，分支保留。swe 的 scratchpad 沒有 `target/` 與 ELF 執行檔。
- 合併時 `lowload=1`（`load_max` 15.48）。
