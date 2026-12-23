# 測試報告：TD-WIN-CI-IMPL

- **Issue／PR：** issue #498，PR #499（head `5e81c046`）
- **Review：** PASS（head `5e81c046`）
- **合併 commit：** `e6e720b9`（`tools/issue.py merge 499`）
- **版號線：** v0.13.0（pm 在 `71272b7c` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 .github/workflows/build.yml | 29 +++++++++++++++++++++++++++--
 1 file changed, 27 insertions(+), 2 deletions(-)
```

- linux job 加「Python tool tests」步驟。步驟逐一執行 `tools/test_*.py` 與 `tools/hooks/test_*.py`。
- windows job 在上傳 exe 後加 `cargo test --release --locked`，再加同樣的 Python 測試步驟。Windows 不跑 `tools/test_release.py`（決定 155：只在 Linux 切線）。
- windows job 的 cache key 加 `test`。windows job 不擋合併（決定 153、155）。

## 檢查程序

1. 合併前確認 PR head 是 `5e81c046`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #501 都沒有衝突。
3. pm 在 `71272b7c` 列入目標任務後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 499`。
6. 用 `gh run view` 讀 PR 的 Actions 各步驟結果。
7. 合併 PR #501 後，用 `gh run view` 讀 main（`a65fdac1`）的 Actions 結果。

改動只有 CI 設定。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | 第 6 步（run 51350401538） | `linux` pass（8m20s），`windows` pass（8m44s）。新步驟都是 success：linux 的 Python tool tests、windows 的 `cargo test --release --locked`、windows 的 Python tool tests |
| main 的 Actions | 第 7 步（run 51368320053） | `linux` success（7m34s），`windows` success（11m16s）。新步驟都是 success |
| build、test、clippy | `tools/issue.py merge 499`（platform-merge） | 都通過。合計 passed 1125＋30＝1155，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-499.log` |
| 合併與 push | 同 build | `MERGED PR #499` 為 `e6e720b9`，已 push main。作者都是 `wusung`。issue #498 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 19.65，等了 261 秒）。
- 本任務先於 TD-WIN-TOOLFIX（PR #501）合併。
- swe 與 review 的 tab、worktree 在 home。platform 沒有關，也沒有刪除。
