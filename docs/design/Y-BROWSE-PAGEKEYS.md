# Y-BROWSE-PAGEKEYS：選片畫面的 Page Up、Page Down、Home、End

需求：REQ-PLAY-079（`docs/requirements/player.md`）。issue #893。
捲動的曲線與常數的正本是 `DEF-WHEEL-SLOW.md`。本檔不另訂數值。

## 1. 範圍

| 頁 | 捲動的區 | log 的種類名稱 |
|---|---|---|
| Netflix 與 Disney+ 的首頁、頂端列的頁面、類型頁 | 整頁 | `page` |
| YouTube 的首頁、訂閱頁、播放清單頁、搜尋結果 | 卡片區 | `page` |
| YouTube 的觀看頁 | 左邊（說明、章節、留言）或右邊（推薦清單） | `watch`、`related` |

詳細頁、人物頁、Netflix 與 Disney+ 的搜尋頁不在範圍內。這 4 個按鍵在這些頁沒有新的動作。

## 2. 按鍵

| 按鍵 | 捲動的目標 | 焦點 |
|---|---|---|
| `Page Down` | 往下 1 個可視高度，最多到底端 | 新的可視範圍內、同一欄的卡片 |
| `Page Up` | 往上 1 個可視高度，最多到頂端 | 同上 |
| `Home` | 0 | 第 1 列、同一欄 |
| `End` | 底端 | 已經載入的最後 1 列、同一欄 |

- 可視高度是捲動區的高度，不含頂端列、標題列與主題列。
- 只接受單獨的按鍵。和 `Ctrl`、`Shift`、`Alt` 一起按時沒有動作。
- 到兩端時再按，位置不變。

### 有列間對齊的頁面

現在只有 YouTube 首頁（REQ-YT-182，`Y-HOME-STYLE.md` 第 4 節）。其他頁照上面的表。

| 按鍵 | 捲動的目標 |
|---|---|
| `Page Down` | 不超過 1 個可視高度的最遠列間位置。底端在 1 個可視高度以內時是底端 |
| `Page Up` | 不超過 1 個可視高度的最遠列間位置，最多到頂端 |

- 例：可視高度 640，列高 190。從 0 按 `Page Down` 到 570。從 570 按 `Page Up` 到 0。
- 1 次按鍵只有 1 次動畫，位置只往 1 個方向變化。停下後不再對齊。
- 可視高度小於 1 列時，移到下 1 個或上 1 個列間位置。
- 其他輸入在途中停下動畫時，照 `Y-HOME-STYLE.md` 第 4 節對齊。

### 焦點

- `Page Up`、`Page Down` 選「完整在畫面內」的列。有 2 列以上時，選離原本的畫面高度最近的 1 列。
- 沒有完整在畫面內的列時（視窗很矮），選部分在畫面內的列。
- 「同一欄」是畫面上的欄。排已經橫向捲動時，不為了焦點再移動排，所以不多送請求（REQ-BRW-013）。
- 那一列比較短時，焦點在最後 1 張卡片。
- 焦點在頂端列、主打區、YouTube 的左側清單或主題列時，按鍵把焦點移到卡片。Netflix 與 Disney+ 的頁面在頂端時，`Page Up` 不移動這個焦點。

### 觀看頁的區

- 畫面有焦點框時，捲動焦點所在的區。
- 沒有焦點框時，捲動游標所在的區。游標不在任何區上時，捲動焦點所在的區。
- 左邊的焦點是播放器、「更多」、章節或「留言」列。`End` 到留言的底端，焦點在「留言」列。

## 3. 捲動

- 動畫是 `ScrollAnim::page_to`。它用滾輪的曲線（`wheel_to`）：加速度上限 `WHEEL_ACC`，速度上限 `WHEEL_VMAX`。
- 不用方向鍵的 `scroll_to`。它的時間固定 200 ms，1 個可視高度需要的加速度超過 20000 px/s²。
- 動畫的時間依距離改變。1 個可視高度（640）約 0.4 秒。
- 連續按時，目標累加，動畫不停下。往回按時，目標往回算 1 個可視高度。
- 按其他按鍵或按下滑鼠時，動畫停在目前的位置，和滾輪相同。

## 4. 載入下一頁

- 判斷下一頁的規則不變（REQ-YT-062、DEF-YT-HOME-MORE、`grid_check`）。這些按鍵只改變位置。
- YouTube 的 `End` 停在已載入的最後 1 列，不停在骨架列。
- 下一頁到達時，位置與焦點不變。再按 `End` 到新的最後 1 列。
- 有列間對齊的頁面也相同：`End` 或 `Page Down` 停在當時的底端，下一頁到達後不對齊到列間。之後按 `Page Up`、`Page Down` 時，目標回到列間位置。

## 5. 輸入框

- YouTube 的搜尋框使用中時，視窗不取走這 4 個按鍵。`Home`、`End` 移動游標，`Page Up`、`Page Down` 沒有動作。
- Netflix 與 Disney+ 的搜尋頁相同。

## 6. 程式

- `src/browse_pagekeys.rs`：按鍵表 `PageKey::KEYS`、選焦點的規則 `PageKey::focus`、首頁的 `Model::page_key`。
- `src/browse_scroll.rs`：只加 `page_from`、`page_to`。參數與曲線沒有改。
- `src/browse_youtube.rs`、`src/browse_youtube_watch.rs`：按鍵先記下，畫這個畫格時才捲動，因為這時才知道內容的高度。

## 7. log

- `[ui] scroll` 照 REQ-UX-068，要設 `NFVIEW_UI_LAYOUT=1`。
- Netflix 與 Disney+ 的頁面另印 `page key=<PageUp、PageDown、Home 或 End> scroll=<目標>` 與 `focus row=<排> col=<位置>`。
