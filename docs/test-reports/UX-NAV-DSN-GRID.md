# 測試報告：UX-NAV-DSN-GRID

- **Issue／PR：** issue #561，PR #564（分支 `UX-NAV-DSN-GRID`，head `1135fe88`）
- **Review：** PASS（head `1135fe88`）
- **合併 commit：** `01a51cff`（`tools/issue.py merge 564`）
- **版號線：** 0.20.0 目標任務。0.19.0 切線後合併，不 pick 到 `release/v0.19.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-NAV-DSN-GRID.md                   | 124 +++++
 docs/design/UX-NAV-DSN-GRID/*.png（7 張）        | Bin
 src/bin/omniplay/commands/browse.rs              |  22 +
 src/browse.rs                                    | 267 ++++++++--
 src/browse_grid.rs                               | 649 +++++++++++++++++++++++
 src/browse_home.rs                               |   3 +
 src/browse_nav.rs                                |  18 +-
 src/disney_catalog.rs                            | 129 ++++-
 src/disney_grid.rs                               | 247 +++++++++
 src/lib.rs                                       |   2 +
 src/netdelay.rs                                  |  14 +
 src/service.rs                                   |  12 +
 src/theme.rs                                     |  18 +
 tests/fixtures/browse/disney-grid-movies.json    |  43 ++
 tests/fixtures/browse/disney-grid-shows.json     |  65 +++
 21 files changed, 1555 insertions(+), 58 deletions(-)
```

- Disney+ 的「電影」「影集」頁改成格狀頁，上方有分頁列。
- 格狀頁的請求用 `explore/v1.21`（決定 179）。

## 檢查程序

1. 合併前確認 PR head 是 `1135fe88`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 0.19.0 已切線（main `11e2cae1`），再合併。0.20.0 的目標任務行有 UX-NAV-DSN-GRID。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 564`。
5. 在合併 log 找本任務的測試。
6. 用暫時 HOME 執行 `browse --fake`。選設定檔後點頂端列的「電影」，再往下捲。比較合併前（DSN-AUDIO-PREF，`2ba5b655`）與合併後的執行檔。視窗用主 tree 的 `tools/headless.sh`。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DSN-AUDIO-PREF 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 564`（platform-merge） | 都通過。lib passed 1276，bin passed 30，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-564.log` |
| 本任務的測試 | 第 5 步 | `browse_grid` 與 `disney_grid` 的 19 個測試都是 `ok` |
| 假資料比對 | 第 6 步 | 舊版的 Disney+ 區段是 1 列（`service=disney rows=1`）。新版印 `layout grid tabs=3`、`grid set tab=0 items=31 more=0`。截圖的 Disney+ 區段有「電影」標題與 3 個分頁 |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| PR 的 Actions | `gh pr checks 564` | `linux` pass（8m46s），`windows` pass（4m8s） |
| 合併與 push | 同 build | `MERGED PR #564` 為 `01a51cff`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 37.51）。build、test、clippy 仍然通過。
- 本任務合併後，PR #563（UX-NAV-NEW）在 `src/browse.rs` 有衝突，已退回 lead。
- Disney+ 的格狀頁由 qa 實測。
- 已刪除 worktree `../wt/UX-NAV-DSN-GRID-design-262/`，分支保留。
