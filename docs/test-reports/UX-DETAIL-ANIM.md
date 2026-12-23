# 測試報告：UX-DETAIL-ANIM

- **Issue／PR：** issue #537，PR #542（head `cef16d56`）
- **Review：** 第 3 輪 PASS（head `cef16d56`，合併 main 解衝突）
- **合併 commit：** `50537a3d`（`tools/issue.py merge 542`）
- **版號線：** v0.19.0（pm 列入目標任務）。只合併到 main，不 pick 到 `release/v0.18.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

14 個檔案，704 行新增，17 行刪除。另有 `docs/design/UX-DETAIL-ANIM/` 的 7 張圖：

```
 docs/design/UX-DETAIL-ANIM.md              | 102 ++++++
 src/browse.rs                              |  44 ++-
 src/browse_anim.rs                         | 492 +++++++++++++++++++++++++++++
 src/browse_details.rs                      |  76 ++++-
 src/browse_home.rs                         |   4 +-
 src/browse_nav.rs                          |   2 +-
 src/lib.rs                                 |   1 +
```

- 詳細頁開啟時從卡片放大到面板（300 ms），關閉時縮回並淡出（510 ms）。
- 動畫中只收 `Esc` 與 `Q`，不收點選。播放畫面沒有改。

## 檢查程序

1. 第 2 輪（head `589b29e7`）和 main 在 `src/browse.rs` 有 2 處衝突，不是機械式衝突。platform 在 issue 退回，swe 合併 main 後重新 review。
2. 合併前確認 PR head 是 `cef16d56`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
3. 本任務在 0.19.0 目標任務中。沒有用 `--force`。
4. 確認 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 542`。
6. 在合併 log 找 `browse_anim` 的測試。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DEF-HOME-UPDATEPAGE 的 regress。
8. 用 `browse --fake` 比對前一版（`5ffbeac2`）與新版。搜尋「連結測試電影」，開啟詳細頁，2 秒後按 `Esc`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 542`（platform-merge） | 都通過。合計 passed 1212＋31＝1243，failed 0（前次 1231，多 12 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-542.log` |
| `browse_anim` 的測試 | 第 6 步 | 11 個都是 `ok`，含 `open_progress_follows_the_curve` |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| 假資料：開啟 | 第 8 步 | 前一版沒有 `detail anim` 行。新版 `dir=open` 從 `ms=0`（`w=431.0`）到 `ms=300`（`182.0,112.0,917.0,608.0`，等於面板） |
| 假資料：關閉 | 第 8 步 | 新版 `dir=close` 從 `ms=0`（面板）到 `ms=510`（`w=284.3`，`alpha=0.00`）。2 版都回到搜尋頁（`page=search back`） |
| PR 的 Actions | `gh pr checks 542` | `linux` pass（7m33s），`windows` pass（4m6s） |
| 合併與 push | 同 build | `MERGED PR #542` 為 `50537a3d`，已 push main。作者都是 `wusung`。issue #537 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 19.68）。
- 搜尋結果沒有卡片矩形，動畫以面板中央縮放（PR 驗收 (7)）。
- 網頁版的分層動畫沒做，整頁一起縮放（設計文件第 2 節）。
- 已刪除 worktree `../wt/UX-DETAIL-ANIM-design-252/`，分支保留。
