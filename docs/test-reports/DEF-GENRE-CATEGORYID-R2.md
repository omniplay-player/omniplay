# 測試報告：DEF-GENRE-CATEGORYID（第 2 次修正）

- **Issue／PR：** issue #546，PR #558（分支 `DEF-GENRE-CATEGORYID-R2`，head `45f1daee`）
- **Review：** PASS（head `45f1daee`）
- **合併 commit：** `afc843d0`（`tools/issue.py merge 558`）
- **版號線：** v0.18.0 的修正。合併到 main 後 pick 到 `release/v0.18.0`（`b5411412`），出 v0.18.0-rc.3
- **日期：** 2026-12-24
- **rc：** v0.18.0-rc.3（`b5411412`），release 分支的 build 與 test 通過（passed 1201＋31，failed 0）

## 改動檔案（合併 commit 相對 main）

```
 src/catalog.rs                |  5 +++-
 src/catalog_pinot.rs          | 66 +++++++++++++++++++++++++++++++++++++++++--
 src/netflix_page_options.json |  1 +
 3 files changed, 69 insertions(+), 3 deletions(-)
```

- 類型頁的 `GetBrowsePage` 補 `options`（全文取自 `docs/qa/NF-OBS-GENREID.md`）。v0.18.0-rc.2 的實測回 `BAD_REQUEST`。
- GraphQL 錯誤時多 1 行 log：`[catalog] pinot error detail: type=... ext=... msg=<前 120 字元>`。

## 檢查程序

1. 合併前確認 PR head 是 `45f1daee`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 目標任務行有 DEF-GENRE-CATEGORYID，`tools/issue.py merge` 依分支名稱字首放行。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 558`。
5. 在合併 log 找本任務的 3 個測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 TD-VTT-TSMAP-LOG 的 regress。
7. 用 `tools/release.py pick 0.18.0 afc843d0` 揀到 `release/v0.18.0`，再執行 `tools/release.py rc 0.18.0`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 558`（platform-merge） | 都通過。lib passed 1231，bin passed 30，failed 0（lib 前次 1229，多 2 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-558.log` |
| 本任務的測試 | 第 5 步 | `browse_page_body_keys_and_options`、`errors_detail_line`、`genre_page_errors` 都是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| pick | 第 7 步 | `picked afc843d0 -> b5411412`。改動和 main 的合併 commit 相同（3 個檔案，69 行新增，3 行刪除） |
| PR 的 Actions | `gh pr checks 558` | `linux` pass（7m56s），`windows` pass（5m51s） |
| 合併與 push | 同 build | `MERGED PR #558` 為 `afc843d0`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 36.00）。build、test、clippy 仍然通過。
- 假資料不經 `catalog.rs`，沒有執行 `browse --fake` 比對。Netflix 的類型頁由 qa 用 v0.18.0-rc.3 實測。
- 已刪除 worktree `../wt/DEF-GENRE-CATEGORYID-R2-swe-260/`，分支保留。
