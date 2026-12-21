# UX-TRAILER-LIST：「預告及更多資訊」區塊列出多個預告

需求：REQ-UX-072（「預告及更多資訊」區塊）。issue #423。lead 決定 119、125 第 2 點、138、141。

來源：

- 網頁版的觀察：`docs/qa/NF-OBS-TRAILER.md` 第 20、22、23、24 項與補做的第 23 項。
- 第 1 版（UX-TRAILER-BTN，#388）：區塊只有 1 個項目（`promoVideo`）。本任務把區塊改成清單。
- 資料：`promoVideo` 加 `DetailModal` 回應的 `unifiedEntities[0].supplementalVideosList`（決定 141）。node 只有 `videoId`，標題、圖片、長度用 `DetailModalTrailers` 取（決定 141 補充，`docs/qa/NF-OBS-TL141.md`）。見第 6 節。

本任務不做：

- 第 2 頁以後的預告。`pageInfo.hasNextPage` 是 true 時只列第 1 頁，不送請求（決定 141 第 1 點）。
- Disney+ 的預告區塊（決定 125 第 3 點）。
- 預告的播放路徑與 manifest。照 UX-TRAILER-BTN 與 DEF-TRAILER-NOID，不改。

數值都在 `src/theme.rs` 的 `theme::detail`（`TRAILER_*`）。單位是邏輯像素。

## 1. 版面

區塊寬度 `W` 是面板的內容寬（面板寬減左右各 32）。面板最寬 1000 時，`W` 是 936。網頁版的區塊寬是 769（視窗 1280 寬時，第 23 項）。

```
── 12 ──（區塊上方的間距 TRAILER_GAP）
預告及更多資訊（24px，白）                         ← 標題列高 35
── 12 ──
┌ 縮圖 242×137 ─┐ 20 ┌ 縮圖 ────────┐ 20 ┌ 縮圖 ────────┐
│      ▶   [2 分鐘]│    │      ▶       │    │      ▶       │
└──────────────┘    └──────────────┘    └──────────────┘
── 6 ──
標題（16px，白，1 行）   標題               標題            ← 高 22
── 16 ──
┌ 縮圖 ────────┐
│      ▶       │                          （第 2 列，靠左）
└──────────────┘
標題
```

### 1.1 格子

| 項目 | 值 |
|---|---|
| 欄數 | `W` 放得下的欄數，最多 3（`TRAILER_COLS`）。`W` 936 時是 3 欄。4 個項目排成 3、1，最後 1 列靠左 |
| 項目寬 | 242（`TRAILER_W`），不隨 `W` 縮放 |
| 欄間距 | 20（`TRAILER_COL_GAP`）。3 欄的寬是 3 × 242 + 2 × 20 = 766，接近網頁版的 769 |
| 列間距 | 16（`TRAILER_ROW_GAP`）。**[待觀察]** 網頁版項目的外框是 242×175（補做的第 23 項），列間距沒有紀錄 |
| 順序 | 照資料的順序，由左到右，再由上到下 |
| 項目數 | 第 1 頁的全部。不設上限。項目多時整頁捲動（UX-DETAIL-EPROWS 的整頁捲動） |

### 1.2 項目的內容（由上往下）

| 元件 | 位置與尺寸 | 樣式 |
|---|---|---|
| 縮圖 | 242×137（`TRAILER_W`、`TRAILER_H`，第 23 項） | 有圖片時蓋滿（16:9 的裁切和詳細頁的大圖相同）。沒有圖片時填灰（`STILL_BG`）。中間畫白色的播放三角形（和第 1 版相同） |
| 長度 | 縮圖右上角，離上與右各 6 | 和「類似影片」卡片右上角的文字相同（13px，白，黑底框透明度 170/255，圓角 3）。寫法照 REQ-UX-078（`length_text`，例如「2 分鐘」），不到 1 分鐘寫「1 分鐘」。沒有資料時不畫。**[待觀察]** 網頁版有沒有顯示長度、顯示在哪裡沒有紀錄。暫定放在右上角，和「類似影片」一致 |
| 標題 | 縮圖下方 6（`TRAILER_TITLE_GAP`），高 22（`TRAILER_TITLE_H`） | 16px（`FONT_TRAILER_TITLE`，第 23 項），白，1 行，太長截斷。沒有資料時寫「預告片」（和第 1 版相同） |

### 1.3 區塊的高

`列數` = 項目數 ÷ 欄數，無條件進位。

區塊的高是 `12 + 35 + 12 + rows × (137 + 6 + 22) + (rows − 1) × 16`，`rows` 是列數。

1 列時是 224（`TRAILER_SECTION_H`），和第 1 版相同。

### 1.4 位置

和第 1 版相同：電影在資訊區下面，影集在集數清單下面。下面依序是「選集」、「類似影片」、「關於」。

## 2. 只有 1 個項目或沒有項目

- 1 個項目：位置、尺寸、焦點框都和第 1 版相同。`[ui] layout trailer` 的輸出和 main 相同（第 5 節）。資料沒有標題、長度、圖片時，畫面也和第 1 版相同。
- 沒有項目：沒有區塊，不留空位（REQ-UX-072）。

## 3. 互動

### 3.1 滑鼠

| 操作 | 結果 |
|---|---|
| 停在項目上 | 游標變成手形。項目的樣式不變（補做的第 23 項：`transform`、透明度、底色、外框都不變）。**[待觀察]** 網頁版停留時多出 1 個看得到的子元素，是哪個元素沒有紀錄。暫定不加 |
| 點項目 | 播這個項目的預告。焦點移到這個項目 |

### 3.2 鍵盤

| 按鍵 | 結果 |
|---|---|
| `Tab` | 播放 → 我的清單 → 更多 → 第 1 個項目 → 第 2 個項目 → … → 最後 1 個項目 → 播放。頁面沒有的部分跳過 |
| `←` `→`（焦點在項目上） | 移到前 1 個、後 1 個項目。到頭、到尾時不動。不換季 |
| `Enter`（焦點在項目上） | 和點這個項目相同 |

- 焦點框：和第 1 版相同（項目外 4，2 px，`ACCENT`，圓角 `RADIUS_BUTTON_FOCUS`）。
- 焦點移到看不到的項目時，頁面捲到看得到這個項目（`details_reveal`）。

### 3.3 目前播放的項目與播完

- 按下的項目是「目前的項目」（`DetailsState::trailer_at`）。
- 播放畫面照第 1 版（一般的播放畫面，沒有下一集、選集清單、跳過按鈕）。
- 播完、按返回或 `Esc`：回到同一個詳細頁，焦點在剛才播的項目（第 24 項）。區塊沒有其他標記（網頁版沒有「播過」的標記紀錄）。
- 清單在 `DetailsState`，不在詳細頁的資料。播放後重讀詳細頁時，清單與目前的項目不變，不重送 `DetailModal`。

## 4. 資料模型

- `catalog::Trailer`：`id`（正整數字串）、`title`、`runtime_s`、`image`。後 3 個可以沒有。
- `catalog::DetailModal::supplemental_ids`：`supplementalVideosList` 的 node 的 `videoId`，照順序。去掉和 `promoVideo.id` 相同的與重複的。
- `catalog::DetailModal::trailers`：`promoVideo` 的項目（只有 id），後面接 `DetailModalTrailers` 的 `videos`（第 6 節）。沒有送這個請求或請求失敗時是空的。
- `DetailsState::trailers`：收到 `DetailModal` 時設定一次。來源依序：
  1. `DetailModal::trailers` 有項目時用它。
  2. 否則用 `promoVideo.id` 的 1 個項目（只有 id，和第 1 版相同）。
  3. 都沒有：空的，沒有區塊。
- `DetailsState::trailer_at`：目前的項目。開詳細頁時是 0。
- log 不印預告 id 與標題。

## 5. log

沿用第 1 版的 log，格式不變：

- `[ui] detail trailer=<yes|no>`。
- `[ui] trailer start`。
- `[ui] trailer end reason=<eof|back|quit|error>`。
- `[ui] layout trailer id=<片子 id> section=<yes|no> item=<x,y,w,h> focus=<trailer|other>`（`NFVIEW_UI_LAYOUT=1`）。`item` 是目前的項目。

新增：

- 項目有 2 個以上時，`[ui] layout trailer` 行尾加 ` items=<數目> at=<目前的項目，從 0 起算>`。1 個項目時不加，所以輸出和 main 相同。
- 按下項目時，model 的 log `play request trailer title=<片子 id>` 行尾加 ` index=<從 0 起算>`。
- 假目錄開預告時，stderr 印 1 行 `[fake] trailer id=<預告 id> content=<clear|encrypted>`。這是假資料的 id，實際服務不印。

## 6. Netflix 的資料（決定 141 補充，`docs/qa/NF-OBS-TL141.md`）

1. 收到 `DetailModal` 後，讀 `supplementalVideosList.edges[].node.videoId`，得到 `supplemental_ids`。只讀第 1 頁，`hasNextPage` 是 true 時也不取下一頁。
2. `supplemental_ids` 不是空的時候，在同 1 個背景工作中送 1 次 `DetailModalTrailers`（`videoIds` 是這些 id，JSON 數字）。空的時候不送（例如電影 83162991）。
3. 回應的 `data.videos[]`：標題 `title`，圖片 `boxartMerchStill`（`url`、`width`、`height`），長度 `displayRuntimeSec`。`isPlayable` 是 false 的項目不列。
4. 清單：第 1 個是 `promoVideo`（只有 id，顯示「預告片」與灰色縮圖），後面接 `videos`。
5. `DetailModalTrailers` 失敗：只列 `promoVideo`。log 印 1 行，不印片名。
6. `opaqueImageFormat` 送 `"JPG"`，網頁版是 `"WEBP"`。理由：海報解碼只有 JPEG、PNG（決定 140 補充）。

診斷（只印鍵名與數目）：

- 每次收到 `DetailModal`：`[catalog] trailers n=<node 數> keys=<node 的鍵名，排序> next=<yes|no>`。
- 收到 `DetailModalTrailers`：`[catalog] trailers videos n=<videos 數> playable=<列出的數目> keys=<第 1 個 video 的鍵名，排序>`。
- 失敗：`[catalog] trailers failed (<錯誤>): the promoVideo item only`。

## 7. 假資料

`tests/fixtures/browse/titles-ux-trailer.json`：

| id | 片子 | 預告 |
|---|---|---|
| 89401 | 電影 | 1 個，不加密（`trailer` 欄位，第 1 版） |
| 89403 | 電影 | 沒有預告 |
| 89405 | 1 季 2 集的影集 | 4 個（`trailers` 欄位）。第 1 個只有 id（同 `promoVideo`）。第 2 個有加密，其他不加密。第 2～4 個有標題與長度。第 2、3 個有圖片 |

`trailers` 欄位：`[{"id": <預告 id>, "content": "clear" 或 "encrypted", "title": <標題>, "runtime_s": <秒>, "image": <圖檔>}]`。`title`、`runtime_s`、`image` 可以省略。假目錄回 1 個 `DetailModal`，`trailers` 照這個欄位。
