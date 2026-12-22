# 測試報告：UX-DETAIL-CLOSE-SCROLL

- **Issue／PR：** issue #451，PR #453（head `93e69303`）
- **Review：** PASS（PR #453 的 review，head `93e69303`）
- **合併 commit：** `b6f92bf1`（`tools/issue.py merge 453`）
- **版號線：** v0.9.0（0.8.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-CLOSE-SCROLL.md |  70 ++++++++++++++++++++
 src/browse_details.rs                 | 119 +++++++++++++++++++++++++++++++---
```

- 詳細頁的關閉鍵改成圖片區的一部分，跟著內容捲動（REQ-STY-011 第 (5) 項，驗收 (5b)）。
- 關閉鍵只在面板的範圍內繪製與接受點選。移出面板後不畫，也不能點。
- 捲動 0 時的位置不變：外層 36×40，距面板上邊與右邊各 16。
- 新單元測試：`close_scrolls_with_content`、`close_click_scrolled`。

## 檢查程序

1. 合併前確認 PR head 是 `93e69303`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.8.0 已切線（`release/v0.8.0` @ `9c0ecc6a`），本任務是 0.9.0。
3. 收到交接時 2 個 check 都是 pending。等 2 個 check 都通過後才合併。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 453`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋「選集測試電影」（89801，有 7 張選集卡片與 3 張類似影片卡片），開詳細頁。
   - 第 11 秒截圖。之後用滑鼠滾輪往下捲 3 格與 15 格，各截圖 1 次。
   - 第 17 秒按 `Esc`，再截圖。
   - cs1 用寬版 1280×720，cs2 用窄版 1248×720。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-LEASE-SVC-GUARD 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步（`[ui] layout details` 行）：

| 測試 | `panel=` | 捲動 0 的 `close=` | 捲到最下面的 `close=` | `close` 的 y 減 `hero` 的 y |
|---|---|---|---|---|
| cs1 1280×720 | `182,112,917,608` | `1047,128,36,40:36` | `1047,-1385,36,40:36` | 193 行都是 16 |
| cs2 1248×720 | `199,112,850,608` | `997,128,36,40:36` | `997,-1296,36,40:36` | 199 行都是 16 |

- 捲動 0 的值和 UX-DETAIL-HERO 的測試報告相同。
- 捲動中，關閉鍵的 x 不變。y 和圖片區的 y 一起減少。
- cs1 的截圖：
  - 捲動 0：圓形 X 在圖片區右上。
  - 往下捲後：看不到關閉鍵。類似影片卡片右上角的「1 小時 27 分鐘」「2 季」「共 12 集」都完整顯示。
  - 按 `Esc` 後：回到搜尋結果。log 是 `page=search back`。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| REQ-STY-011 (5) 捲動 0 的位置 | 第 7 步，單元測試 `close_scrolls_with_content` | 距面板上邊與右邊各 16，外層 36×40 |
| REQ-STY-011 (5b) 跟著內容捲動 | 同上 | `close` 的 y 和 `hero` 的 y 一起減少，相差一直是 16 |
| REQ-STY-011 (5b) 移出可見範圍 | 第 7 步截圖，單元測試 `close_scrolls_with_content` | 移出後看不到。單元測試確認圓在面板的裁切範圍外 |
| 關閉鍵不蓋住卡片的標記 | 第 7 步截圖 | 3 張類似影片卡片的標記都看得到 |
| 移出後 `Esc` 關閉 | 第 7 步，單元測試 `close_scrolls_with_content` | 關閉，回到上一頁 |
| 移出後點舊位置不關閉 | 單元測試 `close_click_scrolled` | ok |
| build、test、clippy | `tools/issue.py merge 453`（platform-merge） | 都通過。合計 passed 1091＋29＝1120，failed 0（前次 1118）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-453.log` |
| PR 的 Actions | `gh pr checks 453` | `linux` pass（3m2s），`windows` pass（1m58s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 32.24，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #453` 為 `b6f92bf1`，已 push main。作者都是 `wusung`。issue #451 已關閉 |
| 執行檔大小 | `stat` | 前次 32008856 bytes，改後 32008920 bytes |

## 其他

- 設計文件 `docs/design/UX-DETAIL-CLOSE-SCROLL.md` 取代 `docs/design/UX-DETAIL-HERO.md` 第 1.5 節與 `docs/design/UX-DETAIL-EPROWS.md` 第 4.2 節「關閉鍵固定」的規定。
- 焦點順序、手形游標、滑鼠停留的文字沒有改。這次只由現有的單元測試檢查。
- worktree `UX-DETAIL-CLOSE-SCROLL-design-229` 已刪除，分支保留。
