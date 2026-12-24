# 測試報告：UX-REMIND-BILLBOARD

- **Issue／PR：** issue #588，PR #611（分支 `UX-REMIND-BILLBOARD`，head `013cf6f2`）
- **Review：** PASS（head `013cf6f2`）
- **合併 commit：** `6fa3392a`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-REMIND-BILLBOARD.md            | 16 ++++++++++
 src/browse.rs                                 |  2 +-
 src/browse_home.rs                            | 21 ++++++++++++-
 src/browse_remind.rs                          |  2 +-
 src/catalog.rs                                | 45 ++++++++++++++++++++++++++-
 tests/fixtures/browse/billboard-variants.json |  4 ++-
 6 files changed, 85 insertions(+), 5 deletions(-)
```

- 首頁大圖的提醒鈴。分支以 UX-REMIND 為基底，UX-REMIND（`6393f8d6`）先合併，作者再合併 main。

## 檢查程序

1. 確認 PR head 是 `013cf6f2`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 UX-REMIND-BILLBOARD。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 611`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 TD-TEST-TWTERMS-SPEED 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 611` | `linux` pass（7m50s），`windows` pass（7m17s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1352，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-611.log` |
| 合併與 push | 第 3 步 | `6fa3392a`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=15 diff=1`。`play.dropped_pct` 1.53（基準 0.00，規則不超過基準加 0.5，且小於 1） |

## 其他

- 合併時 `lowload=0`（`load_max` 104.15）。build、test、clippy 仍然通過。
- regress 時 `load_max` 100.51，`lowload=0`。唯一的差異是掉格率，這個 PR 沒有改播放程式。下一個合併（UX-SKIP-NF）的 regress 在 `load_max` 81.24 時 `pass=16 diff=0`。判定是負載造成。
- 實際畫面由 qa 實測。已刪除 worktree `../wt/UX-REMIND-BILLBOARD-design-280/`，分支保留。
