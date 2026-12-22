# 測試報告：DEF-COLLECTION-IMG

- **Issue／PR：** issue #452，PR #454（head `d517b99d`）
- **Review：** PASS（PR #454 的 review，head `d517b99d`）
- **合併 commit：** `3f55b919`（`tools/issue.py merge 454`）
- **版號線：** v0.9.0（0.8.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 Cargo.lock    |  11 ++++++
 Cargo.toml    |   2 +-
 src/poster.rs | 117 +++++++++++++++++++++++++++++++++++++++++++++++++++-------
```

- 縮圖解碼加上 WebP。`image` 的 features 加 `webp`。
- `Cargo.lock` 只多 1 個套件：`image-webp` 0.2.5。它的相依套件 `byteorder-lite` 0.1.0 與 `quick-error` 2.0.1 原本就在 `Cargo.lock` 中。
- 磁碟快取的副檔名多了 `webp`。同一個 key 只留 1 個檔案。
- 不是圖片的回應仍然失敗，訊息改成 `response is not a JPEG, PNG or WebP`。
- 選集的查詢沒有改（決定 74）。

## 檢查程序

1. 合併前確認 PR head 是 `d517b99d`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.8.0 已切線（`release/v0.8.0` @ `9c0ecc6a`），本任務是 0.9.0。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 454`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋「選集測試電影」（89801），開詳細頁，用滾輪往下捲到選集，第 14 秒截圖。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-CLOSE-SCROLL 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| (a) `sniff` 認得 WebP | 單元測試 `poster::tests::sniff_formats` | ok |
| (b) WebP 解碼與尺寸 | 單元測試 `poster::tests::webp_decodes` | ok |
| (c) 磁碟快取的 WebP，3 種副檔名互相取代 | 單元測試 `poster::tests::webp_replaces_other_formats_on_disk` | ok |
| (d) 不是圖片的回應失敗 | 單元測試 `non_image_response_fails`、`non_image_is_not_stored` | ok |
| `Cargo.lock` 只多 `image-webp` | `git diff` 合併 commit | 只多 `image-webp` 0.2.5 |
| JPEG 與 PNG 不變 | `poster::tests` 的 17 個測試，第 7 步 | 都 ok。第 7 步的截圖：7 張選集卡片的圖片都顯示 |
| build、test、clippy | `tools/issue.py merge 454`（platform-merge） | 都通過。合計 passed 1095＋29＝1124，failed 0（前次 1120）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-454.log` |
| PR 的 Actions | `gh pr checks 454` | `linux` pass（6m1s），`windows` pass（8m6s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 7.49，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #454` 為 `3f55b919`，已 push main。作者都是 `wusung`。issue #452 已關閉 |
| 執行檔大小 | `stat` | 前次 32008920 bytes，改後 32500824 bytes |

## 其他

- 假資料的圖片都是 PNG，所以第 7 步只確認 PNG 照常顯示。WebP 的圖片由 qa 用 Netflix 租約確認：83162991 的選集 7 張圖片都要顯示。
- worktree `DEF-COLLECTION-IMG-swe-230` 已刪除，分支保留。
