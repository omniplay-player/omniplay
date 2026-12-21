# 測試報告：UX-DETAIL-FILL-NF

- **Issue／PR：** issue #411，PR #412（head `d36f9d9b`）
- **Review：** PASS（PR #412 的 review，head `d36f9d9b`）
- **合併 commit：** `a0eef046`（`tools/issue.py merge 412`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md  |  10 ++-
 src/catalog.rs | 205 +++++++++++++++++++++++++++++++++++++++++++++++++++++----
```

- Netflix 詳細頁的種類文字、畫質標記與分級原因，從現有的 Falcor 詳細頁請求讀取。請求的欄位清單加 `numSeasonsLabel` 與 `delivery`，請求的次數與種類不變。
- 欄位名稱還沒有用真實帳號確認。每次送詳細頁請求，log 印 1 行 `[catalog] details extra keys maturity=<鍵> delivery=<鍵> label=<yes|no>`，只有鍵名，沒有值。

## 檢查程序

1. 合併前確認 PR head 是 `d36f9d9b`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。UX-CONTEXT-MENU-PLAYER 合併後，再用 `git merge-tree` 確認對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 412`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 2 次，開 89202 與 89205 的詳細頁。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 比較 `[ui] layout details` 行和 UX-DETAIL-FILL 合併時的結果。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-CONTEXT-MENU-PLAYER 合併後）。

只用假資料與單元測試。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. Falcor 節點的值 | 單元測試 `details_extra_netflix` | ok。另驗證欄位清單有 `numSeasonsLabel` 與 `delivery` |
| 1. 缺欄位時是 None，不 panic | 單元測試 `details_extra_fallback_and_missing` | ok。包含只有 `specificRatingReason` 與型別不對的值 |
| 1. GraphQL entity | 單元測試 `title_facts_graphql_entity` | ok |
| 2. 診斷 log 只有鍵名 | 單元測試 `details_extra_netflix`、`details_extra_fallback_and_missing` | ok。缺欄位時是 `maturity=- delivery=- label=no` |
| 3. 假資料的詳細頁照舊 | 第 7 步 | 89202、89205 的 `[ui] layout details` 行和 UX-DETAIL-FILL 合併時完全相同。假資料不印 `details extra keys` 行 |
| 4. build、test、clippy | `tools/issue.py merge 412`（platform-merge） | 都通過。passed 984，failed 0，ignored 4（前次 981）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-412.log` |
| 4. PR 的 Actions | `gh pr checks 412` | `linux` pass（3m19s），`windows` pass（1m25s） |
| 4. regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 4.05，`lowload=1` |
| 合併與 push | 同條件 4 | `MERGED PR #412 (UX-DETAIL-FILL-NF) as a0eef046; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31579368 bytes，改後 31622720 bytes |

## 其他

- qa 用租約開 Netflix 詳細頁時，用 `[catalog] details extra keys` 行確認 Falcor 的鍵名（lead 決定 136）。
- 合併後已通知 lead：UX-DETAIL-SIMILAR 可以開始。
- swe-209 的 worktree 已刪除（分支保留）。
