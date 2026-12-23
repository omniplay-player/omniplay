# 測試報告：UX-KIND-LABEL-NF

- **Issue／PR：** issue #522，PR #524（head `b8b44ba3`）
- **Review：** PASS（head `b8b44ba3`）
- **合併 commit：** `12bccfcb`（`tools/issue.py merge 524`）
- **版號線：** v0.15.0（pm 在 `9c2ec8ac` 列入目標任務）。只合併到 main，不 pick 到 `release/v0.14.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-KIND-LABEL-NF.md | 22 +++++++++++++
 src/browse.rs                   | 20 ++++++------
 src/browse_home.rs              | 70 ++++++++++++++++++++++++++---------------
 3 files changed, 77 insertions(+), 35 deletions(-)
```

- Netflix 影集的卡片展開種類文字改為「節目」。Disney+ 影集仍是「影集」，電影仍是「電影」。
- `browse_home::kind_word` 依服務決定文字。`facts_text`、`card_line` 多一個 `service` 參數。

## 檢查程序

1. 合併前確認 PR head 是 `b8b44ba3`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.15.0 目標任務中（`9c2ec8ac`）。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 524`。
5. 在合併 log 找新測試 `kind_word_per_service`。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-HOVERCARD-NF 的 regress。
7. 用 `browse --fake` 比對前一版（`f015c5ab`）與新版。選設定檔後移到第 9 排「卡片測試」。依序展開 5 張卡片，再截圖。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 524`（platform-merge） | 都通過。合計 passed 1148＋31＝1179，failed 0（前次 1178，多 1 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-524.log` |
| 新測試 | 第 5 步 | `kind_word_per_service` 是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：3 張影集（89303、89305、89302） | 第 7 步 | 前一版第 1 行是「影集」「影集 1 季」「影集」。新版是「節目」「節目 1 季」「節目」。3 張截圖都不同 |
| 假資料：2 張電影（89301、89304） | 第 7 步 | 2 版文字相同（「電影 1 小時 30 分鐘」「電影 [普遍級] 1 小時 40 分鐘」）。2 張截圖逐位元相同 |
| PR 的 Actions | `gh pr checks 524` | `linux` pass（11m9s），`windows` pass（4m42s） |
| 合併與 push | 同 build | `MERGED PR #524` 為 `12bccfcb`，已 push main。作者都是 `wusung`。issue #522 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 25.79）。build、test、clippy 仍然通過。
- 假資料只有 Netflix 的卡片。Disney+ 影集的「影集」由 `kind_word_per_service` 測試涵蓋。Netflix 的實際內容由 qa 驗收。
- 已刪除 worktree `../wt/UX-KIND-LABEL-NF-design-247/`，分支保留。
