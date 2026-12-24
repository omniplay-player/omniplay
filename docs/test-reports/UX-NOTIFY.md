# 測試報告：UX-NOTIFY

- **Issue／PR：** issue #555，PR #557（分支 `UX-NOTIFY`，head `8277e0d6`）
- **Review：** PASS（head `8277e0d6`）
- **合併 commit：** `0acdaed4`（`tools/issue.py merge 557`）
- **版號線：** 0.19.0 目標任務。不 pick 到 `release/v0.18.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-NOTIFY.md                      | 119 +++++
 docs/design/UX-NOTIFY/*.png（7 張）           | Bin
 src/bin/omniplay/commands/browse.rs           |  10 +
 src/browse.rs                                 | 154 ++++++-
 src/browse_home.rs                            |  51 ++-
 src/browse_notify.rs                          | 612 ++++++++++++++++++++++++++
 src/catalog.rs                                |  14 +-
 src/catalog_pinot.rs                          | 126 +++++-
 src/lib.rs                                    |   1 +
 src/netdelay.rs                               |   3 +
 src/service.rs                                |   6 +
 tests/fixtures/browse/gen-ux-notify.py        |  43 ++
 tests/fixtures/browse/notifications-9.json    |  68 +++
 tests/fixtures/browse/notifications-read.json |  27 ++
 tests/fixtures/browse/notifications.json      |  27 ++
 21 files changed, 1248 insertions(+), 13 deletions(-)
```

- 頂端列加通知鈴。通知取自頁面資料，不另送請求。
- 假資料用環境變數 `NFVIEW_FAKE_NOTIFICATIONS` 指定通知檔。

## 檢查程序

1. 合併前確認 PR head 是 `8277e0d6`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 目標任務行有 UX-NOTIFY，`tools/issue.py merge` 依分支名稱字首放行。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 557`。
5. 在合併 log 找本任務的測試。
6. 用暫時 HOME 執行 `browse --fake`，加 `NFVIEW_FAKE_NOTIFICATIONS=notifications.json`。比較合併前（`afc843d0`）與合併後的執行檔。視窗用主 tree 的 `tools/headless.sh`。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DEF-GENRE-CATEGORYID-R2 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 557`（platform-merge） | 都通過。lib passed 1247，bin passed 30，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-557.log` |
| 本任務的測試 | 第 5 步 | `browse_notify` 的 12 個測試都是 `ok`。`fake_notifications_load` 與 `catalog_pinot` 的 3 個通知測試也是 `ok` |
| 假資料比對 | 第 6 步 | 舊版沒有 `notify` 的 log。新版印 `layout notify bell=1010,18,44,44 dot=true count=3` 與 `notify count=3 unread=3`。hover 後印 `layout notify panel=654,68,400,264 rows=3`。截圖的面板有 3 列，版面正常 |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| PR 的 Actions | `gh pr checks 557` | `linux` pass（8m25s），`windows` pass（4m14s） |
| 合併與 push | 同 build | `MERGED PR #557` 為 `0acdaed4`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 23.08）。build、test、clippy 仍然通過。
- Netflix 的通知由 qa 實測。
- 已刪除 worktree `../wt/UX-NOTIFY-design-259/`，分支保留。
