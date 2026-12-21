# UX-DETAIL-FOCUS：詳細頁的鍵盤焦點框

需求：REQ-STY-010 (3)、REQ-STY-001（`docs/requirements/ux-style.md`）。issue #433。lead 決定 145 與補充（issue #433 留言，採 A）。

來源：

- qa `docs/qa/UX-STYLE-HOME.md` 第 1 點：詳細頁的焦點框是 `#e1e1e1`（`detail::ACCENT`），不是白色。
- 網頁版的焦點外框：白色 rgb(255, 255, 255) 實線，粗 2（`docs/qa/UX-OBS-3.md` 第 8 項，REQ-STY-010）。
- 首頁的焦點框：`docs/design/UX-STYLE-HOME.md` 第 3 節。

本任務只改焦點框的樣式。下列項目不變：

- 焦點的移動規則：`Tab` 的順序、`←` `→`、`↑` `↓`、`Enter`、捲動（UX-DETAIL-FILL 第 4 節、UX-DETAIL-EPROWS 4.4、UX-DETAIL-COLLECTION 2.2）。
- 焦點在播放鍵時，集的列也畫焦點框（UX-DETAIL-EPROWS 第 2 節）。2 個框同時出現，和現在相同。
- 首頁的畫面。

數值都在 `src/theme.rs`（REQ-STY-001）。單位是邏輯像素。

## 1. 共用的值

| 值 | 常數 | 數值 | 說明 |
|---|---|---|---|
| 顏色 | `detail::FOCUS` | rgb(255, 255, 255) | 等於 `home::FOCUS`。REQ-STY-010 是 2 頁共用的規則 |
| 粗細 | `detail::FOCUS_W` | 2 | 等於 `home::FOCUS_W` |
| 和元素的間距 | `detail::FOCUS_GAP` | 3 | 等於 `home::CARD_FOCUS_GAP`（展開卡片的按鈕） |

- 3 個常數引用 `theme::home` 的常數，不另寫數值。首頁的常數不改，首頁的畫面不變。
- 間距 3 的理由：播放鍵是白底。框貼著白底時看不出框（和展開卡片的按鈕相同）。
- `detail::ACCENT`（rgb(225, 225, 225)）只剩進度條已看的部分使用。
- `detail::EP_FOCUS_RING` 與 `about::MORE_RING_PAD` 刪除，改用上面的常數。

## 2. 現在可以取得焦點的元素

| 元素 | 框的形狀 | 位置 | 圓角 | 和元素的間距 |
|---|---|---|---|---|
| 播放鍵 | 圓角方框 | 外側 | 7（按鈕的 4 + 間距 3） | 3 |
| 我的清單等圓形鍵 | 圓 | 外側，同心 | 圓形。框的外緣直徑 48（按鈕 38 + 2 × 5） | 3 |
| 集的列 | 圓角方框 | 內側 | 4（列的圓角 `RADIUS_EP`） | 0 |
| 「更多」 | 圓角方框 | 外側 | 2（連結，REQ-STY-010） | 3 |
| 預告項目 | 圓角方框 | 外側，框住縮圖與標題 | 7（縮圖的 4 + 間距 3） | 3 |

- 外側的框：圓角 = 元素的圓角 + 間距。框和元素的邊平行，看起來同形狀。
- 集的列畫在內側：列和列之間沒有間距，外側的框會蓋到上下的列。和 UX-DETAIL-EPROWS 第 2 節相同，只改顏色常數。
- 圓形鍵的圓：半徑 = 19 + 3 + 1（線的中心）。框的內緣距按鈕 3。舊值是半徑 22（內緣距按鈕 2），改成和首頁展開卡片的按鈕相同的算法。

## 3. 現在不能取得鍵盤焦點的元素

下列元素現在沒有鍵盤焦點（lead 決定：本任務不改焦點移動）。下表是它們取得焦點時要用的框。常數到時候才加進 `theme.rs`，本任務不加（沒有使用處的常數不加）。

| 元素 | 框的形狀 | 位置 | 圓角 | 和元素的間距 |
|---|---|---|---|---|
| 類似影片的卡片 | 圓角方框 | 外側 | 4（卡片的 `similar::RADIUS_CARD`） | 0 |
| 選集的卡片 | 同類似影片的卡片 | 外側 | 4 | 0 |
| 圓形關閉鍵 | 圓 | 外側，同心 | 圓形。框的外緣直徑 46（按鈕 36 + 2 × 5） | 3 |
| 季選單 | 圓角方框 | 外側 | 2（egui 按鈕的圓角，同首頁主打區的按鈕） | 0 |

- 卡片照 REQ-STY-010 的暫定做法：白框，圓角和卡片相同，貼著卡片（同首頁的排的卡片）。卡片之間的間距是 16，框不會碰到旁邊的卡片。
- 關閉鍵的底色是深灰，但它疊在圖片上。框留 3 的間距，和圓形鍵相同。
- 顏色與粗細都用第 1 節的常數。

## 4. 驗收用的 log

`NFVIEW_UI_LAYOUT=1` 時，`[ui] layout details` 行加 2 個欄位（和其他欄位在同 1 行）：

```
ring_at=<元素>:<x,y,寬,高>:<圓角|round>[;<元素>:…] ring=<粗>:<rrggbbaa>
```

- `<元素>`：`play`、`mylist`、`episode`、`more`、`trailer`。
- `<x,y,寬,高>`：框的外緣。集的列是列的範圍（框在內側）。
- `<圓角>`：畫框時用的圓角。圓形是 `round`。
- 同時有 2 個框時（播放鍵與集的列），用 `;` 分開。
- `ring=` 的格式和首頁相同，例如 `ring=2:ffffffff`。
- 沒有框時是 `ring_at=- ring=-`。

## 5. 決定 145 第 2 點：圓形關閉鍵和卡片文字

（截圖結果見第 5 節，PR 內文另附說明。）

## 6. 改動的檔案

| 檔案 | 改動 |
|---|---|
| `src/theme.rs` | `theme::detail` 加 `FOCUS`、`FOCUS_W`、`FOCUS_GAP`（引用 `theme::home`）。刪 `EP_FOCUS_RING`、`about::MORE_RING_PAD`。更新 `ACCENT`、`RADIUS_BUTTON_FOCUS` 的註解 |
| `src/browse_details.rs` | 5 種焦點框改用第 1 節的常數與第 2 節的形狀。`[ui] layout details` 加 `ring_at=`、`ring=`。單元測試 `focus_rings_white_in_shape` |
| `docs/usage.md` | `[ui] layout details` 的說明加 `ring_at=`、`ring=` |
