# Y-WATCH-WEB-LAYOUT 實測（#980，PR #990）

- 版本：main 9350bf2a（release build，由 git archive 建置）。
- 日期：2026-12-26。
- 方法：
  - `tools/headless.sh` 開 `omniplay browse`，未登入。視窗是預設的 1280×720。
  - 用暫時的 HOME，並設 `XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
  - 用片名的關鍵字搜尋，開 TvNYRR_Q-ow 的觀看頁。回應是服務的真實回應。
  - 用 `NFVIEW_UI_SCRIPT` 按下方向鍵 30 次，再按 Enter、左右方向鍵。
  - 判斷依據是 log（`NFVIEW_UI_LAYOUT=1`）。真實的影片畫面不截圖。
- 結論：左右 2 欄、說明框收合、章節數、留言載入，從 log 確認了。展開說明框、章節卡片的樣子、留言排序，這次沒有確認，原因見最後 1 節。

## 確認的項目

| 項目 | log | 結果 |
|---|---|---|
| 左右 2 欄 | `pad=48 left=772 right=380` | 左欄寬 772，右欄寬 380，左右內距 48 |
| 推薦清單 | `watch reply ... related=20` | 右欄有 20 部推薦 |
| 說明框 | `desc_rows=42 shown=3` | 說明共 42 行，收合時顯示 3 行 |
| 章節 | `watch reply chapters=7`，版面 `chapters=7` | 7 個章節，只有 1 組 |
| 留言 | `comments=idle` → `loading` → `ready listed=2` | 開頁時不送留言的請求。捲到 43 以後才送第 1 頁（`comments request first=true`），回 2 則（`n=2 next=false`） |

- 留言數 2 則，和網頁版的觀察（`docs/qa/Y-WATCH-WEB-OBS.md`）相同。
- 往下捲動時，`scroll` 從 0 增加到 710，版面的欄寬不變。

## 沒有確認的項目

- 說明框展開（「更多」）：按 Enter 後 `shown` 仍是 3。焦點可能不在「更多」上。
- 章節卡片的樣子（縮圖、時間、目前章節的底色）：只在展開的說明框裡，所以這次看不到。
- 留言排序：按右方向鍵後，焦點移到右欄的推薦，按 Enter 開了另一部影片（hA2-0_DzYPk）。排序項目沒有選到。
- 置頂標示、作者標籤、時間戳連結：log 沒有這些項目。

## 原因與需要的東西

- log 沒有焦點在哪個項目，也沒有「更多」與排序項目的位置。所以腳本不能確定按鍵會選到哪個項目，也不能用點選代替。
- 真實回應的畫面不截圖，所以只能看 log。
- 要確認上面的項目，需要下列其中 1 項：
  1. 觀看頁的版面 log 加上焦點的項目名稱，以及「更多」、排序項目、章節卡片的位置。
  2. 由 lead 決定，可不可以截 headless 視窗的圖，只用來判斷版面，不進 repo。
