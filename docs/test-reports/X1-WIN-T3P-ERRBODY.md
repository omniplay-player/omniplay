# 測試報告：X1-WIN-T3P-ERRBODY

- **Issue／PR：** issue #479，PR #483（head `987e5620`）
- **Review：** PASS（head `987e5620`）
- **合併 commit：** `a7d44d84`（`tools/issue.py merge 483`）
- **版號線：** v0.11.0（pm 在 `6ff594be` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 src/msl.rs                        | 80 +++++++++++++++++++++++++++++++++++----
 src/platform/windows/mfnetflix.rs |  3 +-
 src/platform/windows/nfprobe.rs   |  8 +++-
 3 files changed, 82 insertions(+), 9 deletions(-)
```

- `Msl::keep_license_error_body()`：只有探測程式開啟。開啟後，license 請求的 HTTP 4xx、5xx 回應內文保留全文。
- `nfprobe` 先遮蔽 token，再把錯誤行截到 2000 字。
- 其他請求與 Linux 播放仍是 300 字。

## 檢查程序

1. 合併前確認 PR head 是 `987e5620`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 分支包含 #477 的 commit。依交接單，#477 合併後才合併本 PR。合併 commit 相對 main 只有本項的 3 個檔。
3. 從 origin/main 依序模擬合併 6 個 PR，`git merge-tree` 都沒有衝突。
4. pm 在 `6ff594be` 列入目標任務後才合併。沒有用 `--force`。
5. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
6. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 483`。
7. 確認 platform-merge 的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同，再複製執行檔。
8. 用 `tools/regress.sh` 比較本次的執行檔與 #477 的結果。

platform 不播 Netflix，所以沒有實跑探測模式。Linux 上的影響範圍是 `msl.rs`，用單元測試與 regress 確認。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 483`（platform-merge） | 都通過。合計 passed 1118＋30＝1148，failed 0（前次 1147，新增 1 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-483.log` |
| regress | 第 8 步 | `summary pass=16 diff=0`，`lowload=1` |
| PR 的 Actions | `gh pr checks 483` | `linux` pass（3m45s），`windows` pass（1m32s） |
| 合併與 push | 同 build | `MERGED PR #483` 為 `a7d44d84`，已 push main。作者都是 `wusung`。issue #479 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 15.65）。
- swe 與 review 的 tab 在 home，platform 沒有關。
