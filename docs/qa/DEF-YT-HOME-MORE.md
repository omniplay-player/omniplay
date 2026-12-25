# DEF-YT-HOME-MORE 驗收（issue #888，PR #894）

- **執行檔：** main `f10a126b` 的 release build。這個版本含 #894 的合併 `bca8d98e`。
- **日期：** 2026-12-26
- **判定：** PASS。

## 方式

1. 用真的 YouTube 登入資料（log 是 `youtube mode=login`），在主 tree 的 `tools/headless.sh` 執行 `browse`。
2. 切到 YouTube，按 `↓` 1 次離開上方的列，按 `→` 進入格子。
3. 首頁：每秒按 1 次 `↓`，按 60 s。
4. 搜尋：按 `/`，輸入 `cooking`，按 `Enter`。每 0.4 s 按 1 次 `↓`，按約 90 s。
5. 依 `youtube reply page=… more=true cards=… next=…` 與 layout 行判斷。

在格子上捲動時，續載由畫面位置觸發。如果焦點留在上方的列，`↓` 不會捲動，也不會續載。第 1、2 次試跑就是這樣，所以腳本改成先按 `↓`、`→`。

## 驗收 6：首頁續載 6 次以上，每次都有卡片

| 次 | browse 時間 | `cards` | `next` |
|---|---|---|---|
| 第 1 頁 | 3.804 s | 19 | true |
| 續載 1 | 4.085 s | 17 | true |
| 續載 2 | 15.331 s | 19 | true |
| 續載 3 | 18.253 s | 21 | true |
| 續載 4 | 23.183 s | 16 | true |
| 續載 5 | 26.193 s | 19 | true |
| 續載 6 | 30.230 s | 23 | true |
| 續載 7 | 34.366 s | 22 | true |
| 續載 8 | 39.197 s | 24 | true |
| 續載 9 | 43.255 s | 23 | true |
| 續載 10 | 48.257 s | 22 | true |
| 續載 11 | 52.587 s | 22 | true |
| 續載 12 | 57.245 s | 21 | true |
| 續載 13 | 61.324 s | 17 | false |

- 結果：PASS。共續載 13 次，每次都有 16～24 張卡。
- 第 13 次續載的 `next=false`。最後的 layout 行是 `items=285 … end=1`，格子下方顯示「沒有更多影片」。
- 捲動中的 layout 行，`items` 一直增加（36、76、92、111、156…285）。
- 每次續載中，layout 行有 `skeleton_row=1`（13 次，載入中的格子）。回覆以後，`items` 增加，`skeleton_row` 消失。沒有留下空白。
- 沒有 `stop=`，也沒有 `more=true failed`。
- 結構 log：`next_from=grid` 16 次、`next_from=none` 1 次。續載的回應是 `actions=[appendContinuationItemsAction]`。

## 驗收 7：搜尋續載 3 次以上，每次都有結果

| 次 | browse 時間 | `cards` | `next` |
|---|---|---|---|
| 第 1 頁 | 10.557 s | 20 | true |
| 續載 1 | 23.996 s | 20 | true |
| 續載 2 | 31.819 s | 20 | true |
| 續載 3 | 39.829 s | 17 | true |
| 續載 4 | 46.779 s | 4 | true |
| 續載 5 | 48.397 s | 0 | true |
| 續載 6 | 49.046 s | 1 | true |
| 續載 7 | 49.459 s | 0 | true |
| 續載 8 | 50.246 s | 0 | true |
| 續載 9 | 50.722 s | 0 | false `stop=empty-pages` |

- 結果：PASS。續載 1～4 都有結果（20、20、17、4 筆）。
- 之後伺服器回 0 張或 1 張卡。連續 3 頁 0 張卡（續載 7～9）以後，停止條件生效：`stop=empty-pages`。
- 最後的 layout 行是 `items=82 … end=1`，顯示「沒有更多影片」。
- 前 1 次試跑每秒按 1 次 `↓`，到結束前只續載了 2 次（20、20 筆），是腳本的按鍵太慢。所以改成每 0.4 s 按 1 次。

## 記錄範圍

log 在寫檔前就過濾。報告只記欄位名稱、數量、時間與搜尋詞，不記 cookie、token 與網址參數。沒有截圖。
