# 測試報告：UX-NAV-GENRE（修正，R2）

- **Issue／PR：** issue #545，PR #566（分支 `UX-NAV-GENRE-R2`，head `706f1285`）
- **Review：** PASS（head `706f1285`）
- **合併 commit：** `44c2da22`（`tools/issue.py merge 566`）
- **版號線：** v0.19.0 的修正。合併到 main 後 pick 到 `release/v0.19.0`（`dd6c462a`），之後出 v0.19.0-rc.2
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-NAV-GENRE.md | 8 ++++----
 src/catalog.rs              | 4 ++--
 src/catalog_pinot.rs        | 8 ++++----
 3 files changed, 10 insertions(+), 10 deletions(-)
```

- `GetGenreSubgenres` 的 `variables` 改成和網頁版相同（`options.categoryFilter`）。

## 檢查程序

1. 合併前確認 PR head 是 `706f1285`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 目標任務行有 UX-NAV-GENRE，`tools/issue.py merge` 依分支名稱字首放行。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 566`。
5. 在合併 log 找本任務的測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-NAV-DSN-GRID 的 regress。
7. v0.19.0-rc.1 出版後，用 `tools/release.py pick 0.19.0 44c2da22` 揀到 `release/v0.19.0`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 566`（platform-merge） | 都通過。lib passed 1276，bin passed 30，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-566.log` |
| 本任務的測試 | 第 5 步 | `subgenres_body_and_parse`、`browse_page_body_keys_and_options` 都是 `ok`。`genre_page_*` 的 3 個測試也是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| pick | 第 7 步 | `picked 44c2da22 -> dd6c462a`。release 分支的 build 與 test 在出 rc.2 時執行 |
| PR 的 Actions | `gh pr checks 566` | `linux` pass（8m1s），`windows` pass（5m53s） |
| 合併與 push | 同 build | `MERGED PR #566` 為 `44c2da22`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 36.76）。build、test、clippy 仍然通過。
- 假資料不經 `catalog_pinot.rs` 的請求本文，沒有執行 `browse --fake` 比對。Netflix 的子類型由 qa 用 rc.2 實測。
- 已刪除 worktree `../wt/UX-NAV-GENRE-R2-swe-264/`，分支保留。
