# DEF-CARD-HOVER-JANK：卡片展開時下半部一起展開

需求：REQ-UX-004、REQ-STY-005。issue #381。根因見 `docs/triage/DEF-CARD-HOVER-JANK.md`。

本任務只改卡片展開中的畫法。下列規則不變：

- 展開的時機：滑鼠停 `CARD_WAIT`（400 ms）後開始，`CARD_GROW`（300 ms）後完全展開。
- 完全展開的卡片：大小、位置、按鈕、文字與進度條的位置。
- 按鈕在完全展開前不接受點選。

## 1. 展開中的內插

`t` 是展開的進度，0 是排上的海報，1 是完全展開。`t` 只依經過的時間計算（`Hover::grow`）。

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
