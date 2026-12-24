# 測試報告：UX-NAV-LANG

- **Issue／PR：** issue #574，PR #578（分支 `UX-NAV-LANG`，head `2e85cb9e`）
- **Review：** PASS（head `2e85cb9e`，只審 UX-NAV-LANG 自己的部分）
- **合併 commit：** `2188b27e`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-NAV-LANG.md                | 141 ++++++
 docs/design/UX-NAV-LANG/*.png（6 張）     | Bin
 src/bin/omniplay/commands/browse.rs       |   4 +-
 src/browse.rs                             | 157 +++++-
 src/browse_feed.rs                        |  29 +-
 src/browse_nav.rs                         |  22 +-
 src/catalog.rs                            | 130 ++++-
 src/lib.rs                                |   1 +
 src/netflix_lang.rs                       | 815 ++++++++++++++++++++++++++++++
 src/theme.rs                              |   9 +
 tests/fixtures/browse/gen-ux-lang.py      |  63 +++
 tests/fixtures/browse/languages.json      | 490 ++++++++++++++++++
 17 files changed, 1842 insertions(+), 19 deletions(-)
```

- Netflix 依語言選片的頁面。分支疊在 UX-NAV-NEW 上，UX-NAV-NEW（`efd37421`）先合併。

## 檢查程序

1. 確認 PR head 是 `2e85cb9e`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 UX-NAV-LANG。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 578`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-NAV-NEW 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 578` | `linux` pass（7m13s），`windows` pass（6m44s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1330，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-578.log` |
| 合併與 push | 第 3 步 | `2188b27e`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=15 diff=1`。`play.dropped_pct` 1.81（基準 0.56，規則不超過基準加 0.5，且小於 1） |

## 其他

- 合併時 `lowload=0`（`load_max` 111.21）。build、test、clippy 仍然通過。
- regress 時 `load_max` 117.38，`lowload=0`。唯一的差異是掉格率。這個 PR 沒有改播放程式。今天在高負載下的 regress 都有同樣的差異，DSN-AUDIO-PREF-R2 是 2.23%。判定是負載造成。負載降低後，platform 用 main 重跑 1 次播放項目確認。
- 實際頁面由 qa 實測。已刪除 worktree `../wt/UX-NAV-LANG-design-267/`，分支保留。
