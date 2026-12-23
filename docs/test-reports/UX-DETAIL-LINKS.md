# 測試報告：UX-DETAIL-LINKS

- **Issue／PR：** issue #528，PR #538（head `be5f0442`）
- **Review：** 第 5 輪 PASS（head `be5f0442`）
- **合併 commit：** `df4bcee1`（`tools/issue.py merge 538`）
- **版號線：** v0.18.0（pm 在 `abd09ddd` 列入目標任務）。只合併到 main，不 pick 到 `release/v0.17.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

30 個檔案，2760 行新增，44 行刪除。程式碼與假資料如下，另有 `docs/design/UX-DETAIL-LINKS.md`、6 張設計圖與 `docs/usage.md` 1 行：

```
 src/bin/omniplay/commands/browse.rs        |  30 +
 src/browse.rs                              | 258 +++++++-
 src/browse_details.rs                      | 377 ++++++++++-
 src/browse_links.rs                        | 708 +++++++++++++++++++++
 src/browse_nav.rs                          |   8 +-
 src/catalog.rs                             | 488 +++++++++++++-
 src/catalog_pinot.rs                       | 113 ++++
 src/disney_catalog.rs                      |   2 +-
 src/lib.rs                                 |   1 +
 src/netdelay.rs                            |  13 +
 src/service.rs                             |  22 +
 src/theme.rs                               |  12 +
 tests/fixtures/browse/                     | 10 個假資料檔
```

- Netflix 詳細頁的人名、類型、節目性質改成連結。點人名開人物頁，點類型或節目性質開類型頁。`Esc` 回到原本的詳細頁。
- Disney+ 的名稱照舊是文字。

## 檢查程序

1. 合併前確認 PR head 是 `be5f0442`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.18.0 目標任務中（`abd09ddd`）。沒有用 `--force`。
3. 確認 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 538`。
5. 在合併 log 找 `browse_links` 的測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-HOME-REFRESH 的 regress。
7. 用 `browse --fake` 比對前一版（`ca73e98f`）與新版。搜尋「連結測試電影」，開啟詳細頁。點右欄第 1 位演員，再按 `Esc`。點右欄第 1 個類型，再按 `Esc`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 538`（platform-merge） | 都通過。合計 passed 1199＋31＝1230，failed 0（前次 1213，多 17 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-538.log` |
| `browse_links` 的測試 | 第 5 步 | 9 個都是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：詳細頁 | 第 7 步 | 新版的 layout 行有 `links_right=`：3 位演員（7001～7003）與 3 個類型（8001～8003）。前一版沒有 |
| 假資料：人名連結 | 第 7 步 | 前一版點了沒有反應。新版 `detail link kind=person id=7001`、`page=person open items=8`，人物頁有人名標題與 8 張卡片。`Esc` 後 `page=details resume id=90101` |
| 假資料：類型連結 | 第 7 步 | 前一版點了沒有反應。新版 `detail link kind=genre id=8001`、`page=genre open rows=3`。`Esc` 後回到詳細頁 |
| PR 的 Actions | `gh pr checks 538` | `linux` pass（8m46s），`windows` pass（3m55s） |
| 合併與 push | 同 build | `MERGED PR #538` 為 `df4bcee1`，已 push main。作者都是 `wusung`。issue #528 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 37.45）。build、test、clippy 仍然通過。
- `genreIds`、`GetBrowsePage` 的變數、`categoryId` 的位置、人物頁的 id 是推測，設計文件標 [不確定]。Netflix 的實際回應由 qa 實測（驗收 (9)）。
- 已刪除 worktree `../wt/UX-DETAIL-LINKS-design-250/`，分支保留。
