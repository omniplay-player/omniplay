# 測試報告：UX-RELOGIN-VISIBLE

- **Issue／PR：** issue #565，PR #572（分支 `UX-RELOGIN-VISIBLE`，head `c98c3d25`）
- **Review：** 第 3 輪 PASS（head `c98c3d25`）
- **合併 commit：** `68328537`（`tools/issue.py merge 572`）
- **版號線：** 0.20.0 目標任務（pm `597d5a77`）。不 pick 到 `release/v0.19.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-RELOGIN-VISIBLE.md                 |  90 ++++++
 docs/design/UX-RELOGIN-VISIBLE/*.png（4 張）      | Bin
 src/browse.rs                                     | 336 ++++++++++++++++++++--
 src/browse_feed.rs                                |   3 +
 src/browse_grid.rs                                |  45 ++-
 src/browse_home.rs                                |  44 ++-
 src/browse_links.rs                               |  33 ++-
 src/browse_nav.rs                                 |  39 ++-
 src/browse_relogin.rs                             |  77 ++++-
 src/theme.rs                                      |  29 +-
 src/trailer.rs                                    |   3 +
 14 files changed, 660 insertions(+), 39 deletions(-)
```

- 任何請求收到 `NotLoggedIn` 時，服務的區段顯示登入失效列與重新登入按鈕（決定 181）。不自動開畫面，不送請求。
- log `login expired service=<名稱> part=<種類>`，每個服務只印 1 次。

## 檢查程序

1. 合併前確認 PR head 是 `c98c3d25`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 主 tree 的目標任務行有 UX-RELOGIN-VISIBLE（`597d5a77`）。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 572`。
5. 用暫時 HOME 執行 `browse --fake`，加 `NFVIEW_FAKE_AUTH_EXPIRED=disney`。比較合併前（TD-HOOK-GUARD-FOLLOWUP，`56b5b4cf`）與合併後的執行檔。視窗用主 tree 的 `tools/headless.sh`。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 X1-windows-ui 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 572`（platform-merge） | 都通過。lib passed 1294，bin passed 30，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-572.log` |
| 假資料比對 | 第 5 步 | 舊版沒有登入失效的 log。新版印 `login expired service=disney part=start` 與 `layout expired bars=disney@48,318,1184,44,btn=1072,324,144,32` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| PR 的 Actions | `gh pr checks 572` | `linux` pass（8m5s），`windows` pass（7m16s） |
| 合併與 push | 同 build | `MERGED PR #572` 為 `68328537`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 43.55）。build、test、clippy 仍然通過。
- 實際服務的登入失效由 qa 實測。
- 已刪除 worktree `../wt/UX-RELOGIN-VISIBLE-design-265/`，分支保留。
