# 測試報告：DEF-TEST-PROGRESSBAR

- **Issue／PR：** issue #488，PR #489（head `5ee49198`）
- **Review：** PASS（head `5ee49198`）
- **合併 commit：** `05545e63`（`tools/issue.py merge 489`）
- **版號線：** v0.11.0（pm 在 `b057de5e` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 src/player_bar.rs | 4 +++-
 1 file changed, 3 insertions(+), 1 deletion(-)
```

只改測試 `progress_bar_left_button_only` 用的 `bar_gesture`：保留 `run_ui` 的輸出，每一幀呼叫 `textures_delta.clear()`。原本丟掉非空的 `TexturesDelta`，epaint 的 `debug_assert!` 在 debug 版 panic。產品程式沒有改。

## 檢查程序

1. 合併前確認 PR head 是 `5ee49198`，最新 review 的 head 也是它。分支的基底是新歷史。`git merge-tree` 對 main 沒有衝突。
2. pm 在 `b057de5e` 列入目標任務後才合併。沒有用 `--force`。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 489`。這一步用 release 版測試。
5. 確認 platform-merge 的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
6. 在 platform-merge 用 debug 版執行 `cargo test --locked --lib progress_bar_left_button_only`。原本的失敗只在 debug 版發生。

只改測試，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| debug 版的測試 | 第 6 步 | `test player_bar::tests::progress_bar_left_button_only ... ok`，`1 passed; 0 failed` |
| release 版的測試 | 第 4 步 | `progress_bar_left_button_only ... ok` |
| build、test、clippy | `tools/issue.py merge 489`（platform-merge） | 都通過。合計 passed 1120＋30＝1150，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-489.log` |
| PR 的 Actions | `gh pr checks 489` | `linux` pass（3m42s），`windows` pass（2m3s） |
| 合併與 push | 同 build | `MERGED PR #489` 為 `05545e63`，已 push main。作者都是 `wusung`。issue #488 已關閉 |

## 其他

- 修正前在 debug 版失敗的證據見 PR #489 的說明。platform 沒有重跑修正前的程式。
- 合併時 `lowload=1`（`load_max` 19.42）。第 6 步 `lowload=0`（`load_max` 32.57），測試仍然通過。
- worktree `DEF-TEST-PROGRESSBAR-swe-237` 已刪除，分支保留。
