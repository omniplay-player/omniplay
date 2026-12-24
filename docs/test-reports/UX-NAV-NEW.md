# 測試報告：UX-NAV-NEW

- **Issue／PR：** issue #562，PR #563（分支 `UX-NAV-NEW`，head `06986520`）
- **Review：** PASS（head `06986520`，只審合併 main 的部分）
- **合併 commit：** `efd37421`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-NAV-NEW.md           |  85 +++++++++++++
 docs/design/UX-NAV-NEW/*.png（2 張） | Bin
 src/bin/omniplay/commands/browse.rs |   4 +-
 src/browse.rs                       |  47 +++++++-
 src/browse_feed.rs                  |  77 +++++++++++-
 src/browse_nav.rs                   |   3 +-
 src/catalog.rs                      | 141 +++++++++++++++++++---
 src/lib.rs                          |   1 +
 src/netflix_latest.rs               | 230 ++++++++++++++++++++++++++++++++++++
 tests/fixtures/browse/gen-ux-new.py |  39 ++++++
 tests/fixtures/browse/latest.json   | 146 +++++++++++++++++++++++
 12 files changed, 750 insertions(+), 23 deletions(-)
```

- Netflix「最新熱門」頁（REQ-UX-060 (2)，決定 176）。

## 檢查程序

1. 確認 PR head 是 `06986520`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 UX-NAV-NEW。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 563`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DEF-DSN-IDENTITY-REFRESH 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 563` | `linux` pass（8m11s），`windows` pass（5m46s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1316，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-563.log` |
| 合併與 push | 第 3 步 | `efd37421`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=15 diff=1`。`play.dropped_pct` 0.56（基準 0.00，規則不超過基準加 0.5，且小於 1） |

## 其他

- 合併時 `lowload=0`（`load_max` 131.12）。build、test、clippy 仍然通過。
- regress 時 `load_max` 99.24，`lowload=0`。唯一的差異是掉格率，仍小於 1%，這個 PR 沒有改播放程式。判定是負載造成。
- 合併後 #554、#605 在 `src/browse.rs` 的 `FakeSource` 初始值和 main 衝突（決定 187 的起因）。
- 實際頁面由 qa 實測。已刪除 worktree `../wt/UX-NAV-NEW-design-263/`，分支保留。
