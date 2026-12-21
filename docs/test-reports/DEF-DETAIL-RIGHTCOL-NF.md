# 測試報告：DEF-DETAIL-RIGHTCOL-NF

- **Issue／PR：** issue #429，PR #431（head `6fb8e2f4`）
- **Review：** PASS（PR #431 的 review，head `6fb8e2f4`）
- **合併 commit：** `56cf1e81`（`tools/issue.py merge 431`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 src/browse_details.rs | 98 ++++++++++++++++++++++++++++++++++++++++-----------
 src/browse_home.rs    | 14 ++++++--
 src/catalog.rs        | 74 +++++++++++++++++++++++++++++++++++---
```

- `DetailModal` 的回應多讀 3 個清單：演員、類型、節目性質（`moodTags` 中 `isDisplayable` 是 true 的項目）。
- 右欄、「更多」、「關於」先用詳細頁的值（假資料）。值是空的時候，改用頁面保留的 `DetailModal` 結果（Netflix）。
- 播完回詳細頁時，右欄沿用保留的結果，不重送 `DetailModal`。
- 分鐘數改成捨去（`秒 / 60`）。首頁卡片與詳細頁共用。

## 檢查程序

1. 合併前確認 PR head 是 `6fb8e2f4`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 是空的。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 431`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新、舊 2 個執行檔執行 `browse --fake tests/fixtures/browse`，比較 layout 行與截圖。
   - 舊執行檔：前次合併（UX-DETAIL-WEBTEXT，`d0a4052e`）。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁。
   - r1：89202（電影，有進度），第 11 秒截圖。
   - r2：89205（影集，目前這一集），第 11 秒截圖。
   - r3：89202，第 10 秒截圖。第 11 秒按 `Enter` 播放，第 17 秒按 `Esc`。第 23 秒截圖，滾輪往下 10 格，第 26 秒截圖。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-WEBTEXT 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步：

| 測試 | layout 行 | 截圖 |
|---|---|---|
| r1（89202） | 相同。`progress=0.333:30 分鐘/90 分鐘`，`right=演員,類型,電影性質` | 逐位元相同 |
| r2（89205） | 最後的行相同。`progress=0.111:5 分鐘/45 分鐘`，`right=演員,類型,節目性質`。舊執行檔多 1 行集資料載入前的 layout 行 | 逐位元相同 |
| r3（89202，播放後回來） | 相同 | 3 張都逐位元相同 |

- r3 的 log：`play request id=89202`，`Esc` 後 `back from play id=89202`。
- r3 的 `[fake] detailmodal` 在新、舊執行檔都只有 1 次。播完回來沒有重送。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1、2. `DetailModal` 的右欄資料與 log | `tools/issue.py merge 431`（platform-merge） | `catalog::tests::detail_modal_right_column`、`detail_modal_request` 都 ok |
| 3. 右欄、更多、關於，播放後不重送 | 同上 | `browse_details::tests::right_lines_from_detail_modal` ok |
| 4. 假資料的右欄不變 | 同上，第 7 步 | `info_and_right_lines`、`cast_three_and_more` ok。layout 行與截圖和前次相同 |
| 5. 分鐘數捨去 | 同上 | `browse_home::tests::minutes_text_rounds_down` ok。假資料的進度剛好是整分鐘或捨去與四捨五入相同，畫面不變 |
| 6. build、test、clippy | 同上 | 都通過。lib passed 1014，failed 0，ignored 4，其他 24 passed，合計 1038（前次 1035）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-431.log` |
| 6. PR 的 Actions | `gh pr checks 431` | `linux` pass（3m36s），`windows` pass（2m11s） |
| 6. regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 50.97，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 7. Netflix 實測 | 交 qa | 見「其他」 |
| 合併與 push | 同條件 6 | `MERGED PR #431` 為 `56cf1e81`，已 push main。`lowload` 的 `load_max` 是 36.67。issue #429 已關閉 |
| 執行檔大小 | `stat` | 前次 31830240 bytes，改後 31836944 bytes |

## 其他

- 條件 7 由 qa 用 Netflix 租約實測。對照使用者回報的影集「我獨自升級」：
  - 右欄有演員前 3 位與「更多」、類型、節目性質。
  - log 有 `[catalog] detailmodal right cast=<n> genres=<n> moods=<n> displayable=<n>`。
  - 進度的總長和網頁版相同（例如「8 分鐘/23 分鐘」）。
  - 播完回詳細頁，右欄仍有資料，沒有再送 `DetailModal`。
- worktree `DEF-DETAIL-RIGHTCOL-NF-swe-218` 已刪除，分支保留。swe 的 scratchpad 沒有 build 產物。
