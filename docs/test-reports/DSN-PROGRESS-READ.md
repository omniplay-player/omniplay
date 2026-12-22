# 測試報告：DSN-PROGRESS-READ

- **Issue／PR：** issue #440，PR #441（head `8a7b0332`）
- **Review：** PASS（PR #441 的 review，head `8a7b0332`）
- **合併 commit：** `3adf6623`（`tools/issue.py merge 441`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 src/disney_catalog.rs                 | 423 ++++++++++++++++++++++++++++++++++++++++----
 tests/fixtures/disney/README.md       |   1 +
 tests/fixtures/disney/user_state.json |  23 +++
```

- Disney+ 讀回觀看進度（REQ-DSN-041）：
  - 電影的書籤與影集的目前這一集，從 `getPage` 讀。
  - 各集的書籤：每個 `getSeason` 頁送 1 次 `POST userState`。
  - 「繼續觀看」的卡片：從 `getSet` 項目讀，不多送請求。
- `userState` 失敗時集清單照常，沒有書籤。
- log `[disney] userState status=<碼> pids=<個數> states=<個數>`，不印 pid、id、本文、token。

## 檢查程序

1. 合併前確認 PR head 是 `8a7b0332`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。pm 的切線交接單列了合併順序。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 441`。沒有用 `--force`。 #437 合併失敗後，先合併沒有相依的本 PR。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 這個任務只改 Disney+ 的資料讀取。`browse --fake` 沒有 Disney+ 的進度資料，所以只靠單元測試與 regress。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-KEYNAV 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

- 新單元測試 6 個都 ok：`bookmark_rules`、`continue_watching_bookmarks`、`details_movie_bookmark`、`details_show_current_episode`、`episodes_user_state`、`episodes_user_state_fails`。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| (1)～(5) 書籤、目前這一集、userState、失敗處理、繼續觀看 | 上面 6 個單元測試 | ok |
| 請求只多 1 次 userState，log 不含敏感值 | `episodes_user_state`、`episodes_user_state_fails` | ok |
| build、test、clippy | `tools/issue.py merge 441`（platform-merge） | 都通過。合計 passed 1043＋24＝1067（前次 1061），failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-441.log` |
| PR 的 Actions | `gh pr checks 441` | `linux` pass（3m51s），`windows` pass（2m8s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 4.02，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #441` 為 `3adf6623`，已 push main。作者都是 `wusung`。issue #440 已關閉 |
| 執行檔大小 | `stat` | 31920264 bytes → 31971376 bytes |

## 其他

- REQ-DSN-041 驗收 (6)（Disney+ 帳號實測）交 qa。
- UX-TRAILER-DSN（PR #442）在本 PR 合併後和 main 有衝突（`src/disney_catalog.rs`），已退回 swe。
- worktree 已刪除，分支保留。scratchpad 的 build 產物已刪除。
