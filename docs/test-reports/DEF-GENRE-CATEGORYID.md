# 測試報告：DEF-GENRE-CATEGORYID

- **Issue／PR：** issue #546，PR #548（head `b65b24c8`）
- **Review：** PASS（head `b65b24c8`）
- **合併 commit：** `6706b794`（`tools/issue.py merge 548`）
- **版號線：** v0.18.0 的修正。為了合併放行，列在 0.19.0 目標任務行。合併到 main 後 pick 到 `release/v0.18.0`（`b87c9daa`），出 v0.18.0-rc.2
- **日期：** 2026-12-24
- **rc：** v0.18.0-rc.2（`b87c9daa`），release 分支的 build 與 test 通過（passed 1199＋31，failed 0）

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-LINKS.md | 14 +++----
 src/catalog.rs                 | 87 +++++++++++-------------------------------
 src/catalog_pinot.rs           | 49 +++++-------------------
 3 files changed, 38 insertions(+), 112 deletions(-)
```

- 類型頁的 `categoryId` 改成 `genre-<genreId>`（決定 174）。不再送 `GetGenreUnifiedEntityId`。
- 右欄與「關於」區塊的節目性質只留 `isMood` 是 true 的項目。

## 檢查程序

1. 合併前確認 PR head 是 `b65b24c8`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.19.0 目標任務中。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 548`。
5. 在合併 log 找本任務的測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-DETAIL-ANIM 的 regress。
7. 用 `browse --fake` 比對前一版（`50537a3d`）與新版。搜尋「連結測試電影」，開啟詳細頁。點右欄第 1 位演員，再按 `Esc`。點右欄第 1 個類型，再按 `Esc`。
8. 用 `tools/release.py pick 0.18.0 6706b794` 揀到 `release/v0.18.0`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 548`（platform-merge） | 都通過。合計 passed 1212＋31＝1243，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-548.log` |
| 本任務的測試 | 第 5 步 | `genre_page_requests_and_more`、`genre_page_errors`、`detail_modal_right_column`、`detail_modal_links`、`genre_page_rows_more_and_back` 都是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：連結 | 第 7 步 | 2 版的 log 行相同：人物頁 `page=person open items=8`，類型頁 `page=genre open rows=3`，`Esc` 都回到詳細頁。假資料不經 `catalog.rs`，所以結果不變 |
| pick | 第 8 步 | `picked 6706b794 -> b87c9daa`。改動和 main 的合併 commit 相同（3 個檔案，38 行新增，112 行刪除） |
| PR 的 Actions | `gh pr checks 548` | `linux` pass（7m58s），`windows` pass（5m22s） |
| 合併與 push | 同 build | `MERGED PR #548` 為 `6706b794`，已 push main。作者都是 `wusung`。issue #546 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 24.65）。build、test、clippy 仍然通過。
- `GetBrowsePage` 的 `channelsCardV2Enabled`、`options` 沒有補（觀察只記了鍵名）。Netflix 的類型頁由 qa 用 v0.18.0-rc.2 實測。
- 已刪除 worktree `../wt/DEF-GENRE-CATEGORYID-swe-255/`，分支保留。
