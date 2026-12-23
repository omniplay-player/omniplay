# 測試報告：DEF-HOVERCARD-META

- **Issue／PR：** issue #496，PR #497（head `21527db5`）
- **Review：** PASS（head `21527db5`）
- **合併 commit：** `6d38489d`（`tools/issue.py merge 497`）
- **版號線：** v0.12.0（pm 在 `3042b5bd` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 docs/design/DEF-HOVERCARD-META.md         | 105 +++++++++++++++
 docs/usage.md                             |   5 +-
 src/browse.rs                             | 212 +++++++++++++++++++++++++++++-
 src/browse_home.rs                        | 179 +++++++++++++++++++++++--
 tests/fixtures/browse/gen-ux-card.py      |  32 +++--
 tests/fixtures/browse/titles-ux-card.json |  16 ++-
 6 files changed, 517 insertions(+), 32 deletions(-)
```

- 卡片開始展開時，讀 1 次這部片的 `details`，依服務與 id 快取。滑鼠只是經過時不讀。
- 按鈕下面第 1 行改成：分級（有框）、影集的「N 季」或電影的片長、類型（最多 3 個）。沒有資料的項目不畫。
- 讀到前與失敗時，照原本的文字顯示。

## 檢查程序

1. 合併前確認 PR head 是 `21527db5`，最新 review 的 head 也是它。分支的基底是新歷史。`git merge-tree` 對 main 沒有衝突。
2. pm 在 `3042b5bd` 列入目標任務後才合併。沒有用 `--force`。
3. 等 PR 的 Actions（`linux`、`windows`）都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 497`。這是第 1 次由新的 `issue.py` 先檢查 `linux` check 的合併（TD-MERGE-DEBUG-TEST）。
5. 確認 platform-merge 的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同，再複製執行檔。
6. 用 `tools/regress.sh` 比較本次的執行檔與 UX-DETAIL-WEBTEXT-NF 的結果。
7. 假資料實測：合併前與合併後的執行檔各跑 1 次。
   - 合併前的執行檔是 `2ce2f4de`。之後到本次合併前，`src` 只改了測試。
   - 指令：主 tree 的 `tools/headless.sh` 加 `browse --fake tests/fixtures/browse`，用暫時的 HOME 與 XDG 目錄，`NFVIEW_UI_LAYOUT=1`。
   - 腳本：按 Enter，按 Down 9 次到「卡片測試」排（#9）。
   - 依序把滑鼠移到第 1 到第 5 張卡片，每張停 3 秒後截圖，再把滑鼠移到上方。
   - 最後再移到第 1 張卡片 1 次。

## 結果

第 7 步，按鈕下面第 1 行（合併後的值取自 log 的 `[ui] card facts`，也和截圖一致）：

| 卡片 | 合併前 | 合併後 |
|---|---|---|
| 89301 電影 | `電影　1 小時 30 分鐘` | `[普遍級]　1 小時 30 分鐘` |
| 89303 影集，4 個類型 | `影集` | `[普遍級]　1 季　測試動作・測試懸疑・測試科幻` |
| 89304 電影，1 個類型 | `電影　1 小時 40 分鐘` | `[普遍級]　1 小時 40 分鐘　測試喜劇` |
| 89305 影集，沒有分級 | `影集` | `1 季` |
| 89302 影集，2 季 | `影集` | `[普遍級]　2 季　測試冒險・測試劇情` |

| 驗收條件 | 結果 |
|---|---|
| 1. 分級、季數或片長、類型最多 3 個 | 89303 有 4 個類型，只畫 3 個。89304 畫片長 |
| 2. 開始展開才讀，依 id 快取 | 5 張卡片各有 1 行 `card details request`。第 2 次展開 89301 時沒有 `card details request` |
| 3. 讀到前照原本的文字，卡片大小與按鈕位置不變 | log 先印 `text=影集`，回來後才換。截圖中，合併前後的卡片外框、按鈕、集名、進度條位置相同 |
| 5. 空的欄位不畫、不留空白 | 89305 只畫「1 季」，前面沒有空白 |
| 請求數 | 合併前後 `card open start` 都是 6 次，`card current request` 都是 3 次。合併後多 5 次 `card details request`，合併前 0 次 |
| build、test、clippy | `tools/issue.py merge 497`（platform-merge）都通過。合計 passed 1125＋30＝1155，failed 0（前次 1150，新增 5 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-497.log` |
| regress | 第 6 步：`summary pass=16 diff=0`，`lowload=1` |
| PR 的 Actions | `linux` pass（6m23s），`windows` pass（2m13s） |
| 合併與 push | `MERGED PR #497` 為 `6d38489d`，已 push main。作者都是 `wusung`。issue #496 已關閉 |

## 其他

- 假資料沒有讀取失敗的情況。失敗路徑（驗收條件 4）由單元測試 `card_details_failure_and_stale` 涵蓋，platform 沒有用 `--fake-fail` 實測。
- Netflix 與 Disney+ 的實際資料由 qa 用租約確認（驗收條件 6）。
- worktree `DEF-HOVERCARD-META-design-239` 已刪除，分支保留。
- 合併時 `lowload=1`（`load_max` 4.10）。
