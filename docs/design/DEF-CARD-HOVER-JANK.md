# DEF-CARD-HOVER-JANK：卡片展開時下半部一起展開

需求：REQ-UX-004、REQ-STY-005。issue #381。根因見 `docs/triage/DEF-CARD-HOVER-JANK.md`。

本任務只改卡片展開中的畫法。下列規則不變：

- 展開的時機：滑鼠停 `CARD_WAIT`（400 ms）後開始，`CARD_GROW` 後完全展開。`CARD_GROW` 與曲線由 DEF-DIALOG-SPEED 改成 200 ms 先快後慢（第 4 節）。
- 完全展開的卡片：大小、位置、按鈕、文字與進度條的位置。
- 按鈕在完全展開前不接受點選。

## 1. 展開中的內插

`t` 是展開的進度，0 是排上的海報，1 是完全展開。`t` 只依經過的時間計算（`Hover::grow`）。`t` 是曲線值，算法見第 4 節。

純函式 `card_frame(tile, img, whole, t)` 回傳 `(pic, frame, alpha)`：

| 值 | t = 0 | t = 1 | 中間 |
|---|---|---|---|
| `pic`（圖片） | 海報 `tile` | 完全展開的圖片 `img` | 線性內插 |
| `frame`（卡片外框） | 海報 `tile` | 整張卡片 `whole` | 線性內插 |
| `alpha`（下半部的不透明度） | 0 | 1 | `t` |

- `frame` 的高度與 `alpha` 隨 `t` 增加，不減少。
- 下半部的高度是 `frame` 底部減 `pic` 底部，從 0 增加到 `card_info_h`。

## 2. 每格畫的東西

| 元素 | 展開中 | 完全展開 |
|---|---|---|
| 陰影 | `frame`，不透明度乘 `alpha` | `whole`，原本的不透明度 |
| 底色 `CARD_BG` | `frame`，圓角內插 | `whole` |
| 圖片 | `pic`。上方圓角從海報的圓角內插到 `RADIUS_CARD`，下方圓角內插到 0 | 上方圓角 `RADIUS_CARD`，下方 0 |
| 按鈕與文字 | 依 `frame` 與 `pic` 排版，不透明度 `alpha`，裁切在 `frame` 內。不接受點選，沒有提示文字 | 照舊，接受點選 |

卡片的 egui `Area` 關掉內建的淡入（`fade_in(false)`）。原因：淡入會讓展開中的底色半透明，看得到下方的海報。下半部的淡入只用 `alpha`。

按鈕與文字的排版和完全展開時用同一個函式（`card_button_rects`、`card_line_tops`）。`t = 1` 時位置和完全展開相同，所以完全展開的那 1 格不跳動。

## 3. 目前集讀取中保留集名的行

`CardView` 加欄位 `episode_pending`。影集的目前集是 `Cur::Pending` 時為 true。

| 目前集的狀態 | 集名的行 | 進度條的位置 |
|---|---|---|
| 讀取中（`Pending`） | 保留 1 行空白 | 第 3 行 |
| 已讀到（`Ready(Some)`），有進度 | 顯示集名 | 第 3 行 |
| 沒有目前集、讀不到或失敗 | 不顯示，收回空行（REQ-UX-004） | 第 2 行 |

純函式 `card_line_tops(pic_bottom, episode_line)` 回傳 3 行的上緣：類型與長度、集名、進度條。`episode_line` 是 `episode.is_some() || episode_pending`。

## 4. 展開與收回的時間與曲線（DEF-DIALOG-SPEED）

依據：lead 決定 131，REQ-UX-004，`docs/triage/DEF-DIALOG-SPEED.md`。issue #397。

### 4.1 數值

| 名稱 | 值 | 說明 |
|---|---|---|
| `CARD_WAIT` | 400 ms | 滑鼠停住到開始展開。不改 |
| `CARD_WAIT_FRAMES` | 50 ms | 等待的最後 50 ms 每格重畫（4.4 節） |
| `CARD_GROW` | 200 ms | 展開的時間。收回也用這個時間 |
| 曲線 | ease-out cubic | `e(x) = 1 − (1 − x)³`，`x` 是經過時間除以 `CARD_GROW`，限制在 0～1 |

- 卡片的大小與下半部的不透明度用同 1 個曲線值 `t`。`card_frame` 照舊用 `t` 線性內插，`alpha` 等於 `t`。
- 預期的值（寬 1280 的視窗，海報寬 227.4）：
  - 開始後 67 ms，寬度到海報的 1.3 倍。
  - 開始後 100 ms，`t` 是 0.875。
  - 開始後 200 ms，完全展開。滑鼠停住後約 600～616 ms。
- 網頁版的曲線與停下的時間還沒有觀察（NF-OBS-NEXT）。觀察後再調這些值，改了通知 sa。

### 4.2 展開

- `Hover::grow(now)` = `e(x)`，`x` 從 `open` 起算。
- `t` 到 0.98 後（開始後約 146 ms），卡片算展開完成（lead 決定 131 補充）：
  - `Tab` 移到按鈕。按鈕有滑鼠移上的樣子。
  - `Hover::full` 變成 true，log 印 1 行 `card open full ... t=<曲線值>`。
  - 理由：曲線最後的 54 ms，大小只再變不到 2%，畫面上已經是展開的樣子。
- 大小照舊畫到 `t` 等於 1。

點選的判定（DEF-DIALOG-SPEED 重做，issue #397 qa FAIL）：

- 用**放開**那格的 `t` 判定。按下在哪 1 格不影響。
  - 放開時 `t` ≥ 0.98：照點到的地方處理。點按鈕做按鈕的動作，點卡片其他地方開詳細頁（`card close via=click`）。
  - 放開時 `t` < 0.98：卡片吃掉點選，log 印 `card click eaten ... grow=<t>`。點選不傳到卡片下面的海報（DEF-CARD-CLICK-THROUGH）。
- 做法：從開始展開起，卡片的框與按鈕就接收按下與放開（`Sense::click`）。id 在展開中與展開後相同。
  - 舊的做法在 `t` 到 0.98 那格才換成可以點的元件（id 不同）。按下在舊元件、放開在新元件，egui 不算點選，結果沒有反應（qa 的 12 次）。
- 展開中按鈕不顯示滑鼠移上的樣子，也不顯示「我的清單」的提示文字。
- 展開中游標在卡片上顯示手形（REQ-UX-065：會接收點選的地方）。
- 收回中的卡片（`live=false`）照舊完全不接收，不擋住下面的海報。
- 每次點選有 1 行結果：`card click eaten`、`card close via=click`，或按鈕的動作。

### 4.3 收回

滑鼠離開卡片時（`via=leave`），卡片照同樣的時間與曲線收回。

- `Hover::close(now)` 回傳 `Closing`。`from` 是離開時的 `t`。
- `Closing::grow(now)` = `from × (1 − e(x))`，`x` 從離開時起算。先快後慢，200 ms 後是 0。
- 200 ms 後（`Closing::done`），不再畫這張卡片。
- 收回中的卡片只畫，不接受點選，不擋住下面的海報。卡片的 `Area` 設 `interactable(false)`。滑鼠移到旁邊的海報時，那張照常等 400 ms 後展開。
- 收回中的卡片畫在新卡片的下面。
- `via=click`、`enter`、`page` 照舊立刻關閉，也清掉收回中的卡片。

### 4.4 收回中滑鼠回到同 1 張卡片

- 卡片從目前的大小往展開的方向走。不跳回 0，不等 400 ms。
- `Closing::reopen(now)` 回傳新的 `Hover`。`open` 往前移 `x × CARD_GROW`，`x = 1 − ∛(1 − t)`。所以 `Hover::grow(now)` 等於收回中的 `t`。
- log 印 1 行 `card open again row=<排> col=<欄> id=<id> grow=<t>`。
- 卡片已經收回完成（`Closing::done`）時，不用 `reopen`。照新卡片處理，等 400 ms 後展開。

### 4.5 開始展開的那格對齊畫面更新

原因（第 2 格晚 1 格）：

- 等待用 `request_repaint_after`。計時器到的那格不在畫面更新的週期上。
- 開始展開的那格與下 1 格在同 1 個週期內送出。之後的那格要等 1 個週期，間隔約 30 ms。

做法：

- 剩下的等待大於 50 ms 時，用 `request_repaint_after(剩下的時間 − 50 ms)`。
- 剩下 50 ms 以內時，每格重畫（`request_repaint`）。開始展開的那格在畫面更新的週期上。
- 多的重畫是每次停留約 3 格。每格的 UI CPU 時間是 0.18～0.43 ms。

### 4.6 已知的行為：收回中的卡片位置固定

- 收回中的卡片畫在滑鼠離開時的海報位置（`Closing::hover.tile`）。
- 收回的 200 ms 內排捲動（例如滾輪慣性），或視窗大小改變時，收回中的卡片不跟著移動。
- 最多 200 ms，不改程式（lead 決定 131 補充第 4 點）。網頁版的行為還沒有觀察。

### 4.7 log

設 `NFVIEW_UI_LAYOUT=1` 時，展開與收回的每 1 格印 1 行：

```
[ui] card grow t=<曲線值> w=<寬> h=<高> alpha=<不透明度> dir=<open|close> ms=<開始後的毫秒>
```

- `w`、`h` 是卡片外框的寬高。
- `ms` 從開始展開（`dir=open`）或離開（`dir=close`）起算。收回中回到卡片時，`ms` 從 4.4 節往前移的 `open` 起算。
- 不印片名。
- 展開：每格 1 行，到 `t` 等於 1 的那格為止。同樣的 `t` 不重印。
- 收回：每格 1 行，到收回完成的那格為止。

### 4.8 測試

| 測試 | 內容 |
|---|---|
| `card_grow_curve` | 200 ms、曲線的端點與 0.5、每步增加量遞減、`Hover::grow` 在 0、100、200 ms 的值 |
| `card_grow_width_and_opacity` | 100 ms 時寬度 ≥ 1.3 倍，`alpha` 等於 `t`，每 17 ms 的寬度增加量不增加 |
| `card_closes_with_the_curve` | 收回 200 ms，先快後慢，從半開的大小收回 |
| `card_reopens_from_its_size` | 收回中回到卡片，`t` 連續，200 ms 內完全展開 |
| `card_grow_log_line` | log 行的格式，沒有片名 |
| `card_takes_clicks_from_098` | `t` 0.97 時點選被吃掉，0.98 時開詳細頁。0.98 在開始後 140～150 ms 之間 |
| `card_done_is_not_reopened` | 收回完成的卡片不用 `reopen` |
