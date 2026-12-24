# 測試報告：UX-MOCKUP-MERGED

- **Issue／PR：** issue #608，PR #609（分支 `UX-MOCKUP-MERGED`，head `24e6f86c`）
- **Review：** PASS（head `24e6f86c`）
- **合併 commit：** `7f41ebe5`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-MOCKUP-MERGED.html | 270 ++++++++++++++++++++++++++++++++++++++
 docs/design/UX-MOCKUP-MERGED.md   |  54 ++++++++
 2 files changed, 324 insertions(+)
```

- 整合介面的示意稿與說明（第 3 版，含模式切換與 triage 結果的標示）。只有文件，不改程式。

## 檢查程序

決定 186（`docs/process/autoflow.md` 第 4.2 節）：只改 `docs/` 的 PR 不跑 `cargo build`、`cargo test`、`tools/regress.sh`。

1. 確認 PR head 是 `24e6f86c`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認改動只在 `docs/`。目標任務行有 UX-MOCKUP-MERGED。
3. 確認 PR 的 Actions 都通過。
4. 在主 tree 合併（`Merge branch 'UX-MOCKUP-MERGED'`），檢查作者與本機路徑後 push。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 609` | `linux` pass（9m21s），`windows` pass（5m35s） |
| Python 測試 | 第 4 步之前 | 沒有改 Python，不必跑 |
| 合併與 push | 第 4 步 | `7f41ebe5`，已 push main。作者都是 `wusung`。GitHub 的 PR 狀態是 MERGED，issue #608 已關閉 |

## 其他

- 示意稿由 lead 用 `mockup-confirm open` 開給使用者確認。
- 已刪除 worktree `../wt/UX-MOCKUP-MERGED-design-282/`，分支保留。
