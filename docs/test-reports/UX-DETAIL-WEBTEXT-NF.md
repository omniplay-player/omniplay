# 測試報告：UX-DETAIL-WEBTEXT-NF

- **Issue／PR：** issue #485，PR #487（head `a936d914`）
- **Review：** PASS（head `a936d914`）
- **合併 commit：** `2ce2f4de`（`tools/issue.py merge 487`）
- **版號線：** v0.11.0（pm 在 `f9a483a8` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-WEBTEXT-NF.md | 13 ++++++
 docs/usage.md                       |  2 +-
 src/browse.rs                       |  6 +--
 src/browse_details.rs               | 90 ++++++++++++++++++++++++++++++-------
 4 files changed, 91 insertions(+), 20 deletions(-)
```

`season_name` 的季名規則（lead 決定 152、REQ-UX-013）：

1. 季有名稱：顯示季的名稱。
2. 只有 1 季，季沒有名稱：顯示片名。
3. 2 季以上，某季沒有名稱：那一季顯示「第 N 季」。

## 檢查程序

1. 合併前確認 PR head 是 `a936d914`，最新 review 的 head 也是它。分支的基底是新歷史。`git merge-tree` 對 main 沒有衝突。
2. pm 在 `f9a483a8` 列入目標任務後才合併。沒有用 `--force`。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 487`。
5. 確認 platform-merge 的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同，再複製執行檔。
6. 用 `tools/regress.sh` 比較本次的執行檔與 #478 的結果。
7. 準備假資料：複製 `tests/fixtures/browse`，用 `jq` 改副本的 `titles-ux-details.json`。原檔沒有改。
   - 89204（只有 1 季）：季名改成空字串。
   - 89203（2 季）：第 2 季的季名改成空字串。
8. 用合併前的執行檔（`304e34b6`）與合併後的執行檔各跑 1 次。指令是主 tree 的 `tools/headless.sh` 加 `browse --fake <副本>`，用暫時的 HOME 與 XDG 目錄。視窗高 1080。
   - 89204：搜尋片名，開啟詳細頁，截圖。
   - 89203：搜尋片名，開啟詳細頁，點季選單按鈕，截圖。

## 結果

第 8 步，「集數」那一行右邊的季名：

| 假資料 | 合併前 | 合併後 |
|---|---|---|
| 89204，1 季，季名空白 | `第 1 季` | `詳細頁測試影集 只有 1 季`（片名） |
| 89203，2 季，第 1 季有名稱、第 2 季空白，季選單 | `第 1 季`、`第 2 季` | `第 1 季`、`第 2 季`（相同） |

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 規則 2：1 季沒有名稱顯示片名 | 第 8 步 | 合併後顯示片名，不顯示「第 1 季」 |
| 規則 1、3：2 季以上 | 第 8 步 | 有名稱的季顯示名稱，空白的季顯示「第 2 季」 |
| build、test、clippy | `tools/issue.py merge 487`（platform-merge） | 都通過。合計 passed 1120＋30＝1150，failed 0（前次 1148，新增 2 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-487.log` |
| regress | 第 6 步 | `summary pass=16 diff=0`，`lowload=1` |
| PR 的 Actions | `gh pr checks 487` | `linux` pass（3m27s），`windows` pass（1m48s） |
| 合併與 push | 同 build | `MERGED PR #487` 為 `2ce2f4de`，已 push main。作者都是 `wusung`。issue #485 已關閉 |

## 其他

- 假資料的季名原本都有值。只有改過的副本才會走到規則 2、3。
- Netflix 的實際季名由 qa 用租約確認。
- PR 說明的 `progress_bar_left_button_only` 失敗在 debug 版才會發生，由 DEF-TEST-PROGRESSBAR（PR #489）修正。本次合併用 release 版測試，這個測試通過。
- 合併時 `lowload=1`（`load_max` 17.88）。
- worktree `UX-DETAIL-WEBTEXT-NF-design-236` 已刪除，分支保留。
