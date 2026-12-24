# 測試報告：UX-NAV-GENRE

- **Issue／PR：** issue #545，PR #547（head `fe49a6d7`）
- **Review：** 第 2 輪 PASS（head `fe49a6d7`，合併 main 後沿用 DEF-GENRE-CATEGORYID 的 `categoryId`）
- **合併 commit：** `8f05657d`（`tools/issue.py merge 547`）
- **版號線：** v0.19.0（pm 列入目標任務）。只合併到 main
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

20 個檔案，1528 行新增，38 行刪除。另有 `docs/design/UX-NAV-GENRE/` 的圖：

```
 docs/design/UX-NAV-GENRE.md              | 119 ++++++++
 src/bin/omniplay/commands/browse.rs      |  11 +-
 src/browse.rs                            | 144 ++++++++-
 src/browse_feed.rs                       | 498 +++++++++++++++++++++++++++++++
 src/browse_home.rs                       |   5 +
 src/browse_links.rs                      |  28 +-
 src/browse_nav.rs                        |  14 +-
 src/catalog.rs                           | 190 +++++++++++-
 src/catalog_pinot.rs                     |  62 ++++
 src/lib.rs                               |   1 +
 src/netdelay.rs                          |   5 +
 src/service.rs                           |   7 +
 src/theme.rs                             |  18 ++
 tests/fixtures/browse/                   | 3 個假資料檔
```

- Netflix 的「節目」「電影」頁改成類型頁：主打區、多排、往下捲時載入更多排，還有「類型」選單。
- `categoryId` 用 `genre_category_id`（決定 174），不送 `GetGenreUnifiedEntityId`。

## 檢查程序

1. 合併前確認 PR head 是 `fe49a6d7`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.19.0 目標任務中。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 547`。
5. 在合併 log 找 `browse_feed` 與 `feed_` 的測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DEF-GENRE-CATEGORYID 的 regress。
7. 用 `browse --fake` 比對前一版（`6706b794`）與新版。選設定檔後點頂端列的「節目」，再點「電影」。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 547`（platform-merge） | 都通過。合計 passed 1220＋31＝1251，failed 0（前次 1243，多 8 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-547.log` |
| 本任務的測試 | 第 5 步 | 9 個都是 `ok`，含 `feed_pages_requests_billboard_and_menu` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：節目頁 | 第 7 步 | 前一版 `page=shows ready ... service=netflix rows=3`。新版 `rows=3 more=yes genres=3`，有主打區、「節目」標題與「類型」按鈕 |
| 假資料：電影頁 | 第 7 步 | 前一版 `page=movies ready ... rows=3`。新版往下載入 2 次：`more ready rows=2 total=5`、`total=7` |
| PR 的 Actions | `gh pr checks 547` | `linux` pass（9m13s），`windows` pass（5m50s） |
| 合併與 push | 同 build | `MERGED PR #547` 為 `8f05657d`，已 push main。作者都是 `wusung`。issue #545 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 27.63）。build、test、clippy 仍然通過。
- 電影的類型 id 34399、`GetGenreSubgenres` 的值與回應形狀是推測，設計文件標 [不確定]。Netflix 的實際頁面由 qa 實測。
- 選單的鍵盤開啟沒有做（設計文件標 [後續]）。
- 已刪除 worktree `../wt/UX-NAV-GENRE-design-254/`，分支保留。
