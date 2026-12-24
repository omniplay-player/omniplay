# UX-NAV-DSN-GRID：Disney+ 的「電影」「影集」格狀頁

需求：REQ-UX-090（`docs/requirements/ux-flow.md`）。issue #561。

來源：

- 網頁版紀錄：`docs/qa/NF-OBS-BATCH2.md` 第 70 項（請求、分頁來源、卡片欄位）。
- lead 決定 179（`handoff/KICKOFF-lead.md`）：2 種請求用 `explore/v1.21`，其他 Disney+ 請求維持 v1.10。

本任務不做：

- Netflix 的節目、電影頁（UX-NAV-GENRE）。
- Disney+ 的「我的清單」頁與首頁。
- 用鍵盤切換分頁。分頁只能用滑鼠點。**[後續]**
- 把分頁名稱、片名寫進 log。

數值都在 `src/theme.rs` 的 `theme::grid`。單位是邏輯像素。

## 1. 做法

選「改 `browse.rs` 的呼叫點，加一個新檔 `src/browse_grid.rs`」。理由：

- 格狀頁的卡片是首頁的卡片。停留展開、點選與 `Enter` 開詳細頁、右鍵選單、方向鍵、滾輪、`Esc` 回來的位置，全部沿用，不另寫一份。
- 做法：把目前分頁的卡片依每行欄數切成「行」，每行是 `HomeState::rows` 的 1 個列（`context` 是 `grid`，沒有標題）。畫面照列畫。
- 頁面是頂端列的分頁（`browse_nav`）。詳細頁在它上面，`Esc` 回來時分頁、卡片、捲動位置都還在。
- 新檔放：分頁的狀態（`Grid`）、請求的收發、分頁列的繪製。`browse.rs` 只改：版面行（`Line::Tabs`）、列高、標題與空頁文字的畫法、呼叫 `grid_check`。
- 請求與解析在 `src/disney_grid.rs`。`Source` 加 `grid`、`grid_set` 2 個方法，預設不支援，包裝型 Source 都轉傳。

## 2. 版面

```
頂端列
電影                                                   ← 頁面名稱 28 pt（visuals.title）
[精選推薦] [熱門電影] [即將推出] …                      ← 分頁列，36 高
┌卡片┐┌卡片┐┌卡片┐┌卡片┐┌卡片┐                          ← 第 1 行
└────┘└────┘└────┘└────┘└────┘
┌卡片┐…                                                 ← 第 2 行
（往下捲）
```

| 項目 | 值 |
|---|---|
| 頁面名稱 | `data.page.visuals.title`，28 pt（`theme::person::FONT_HEAD`），白字，靠左。沒有值時用頂端列的名稱（「電影」「影集」）。沒有服務名稱，沒有設定檔切換與移除服務 |
| 分頁列 | 名稱下面 1 行，高 56（`TABS_H`），分頁高 36（`TAB_H`），分頁之間 8（`TAB_GAP`） |
| 分頁 | 圓角膠囊，和頂端列項目同形（`RADIUS_BAR_ITEM`）。文字 16 pt（`FONT_TAB`），左右各 18（`TAB_PAD_X`）。寬度依文字 |
| 分頁的狀態 | 選取中：選取色底（`BAR_BG_SELECTED`）、白字、1 px 白框。其他：灰字（`BAR_TEXT`）。滑鼠停留或正在載入：淺底（`BAR_BG_HOVER`） |
| 卡片 | 和首頁相同：16:9，尺寸由 `home::card_size(視窗寬)`，圓角、焦點框、進度條、右鍵選單、停留展開（REQ-UX-004）都和首頁相同 |
| 卡片的圖 | `visuals.artwork.standard.tile` 的 1.78（沒有時用 `thumbnail`），和首頁卡片同一種（`disney_catalog::title_ref`）。**[不確定]** set 回應的 `artwork` 有沒有這個鍵，qa 實測時核對 |
| 每行卡片數 | `vis_cols`：視窗放得下的完整卡片數（和首頁相同）。第 1 行最右邊不露出下一張。視窗寬度改變時重新分行，焦點留在同一張卡片 |
| 行高 | 卡片高 + 16（`theme::grid::ROW_GAP`）。首頁的列有標題和 32 的間距，格狀頁不要 |
| 左右邊界 | 和首頁相同（`band.left`） |

## 3. 分頁列

- 分頁照回應的順序與數量（網頁版電影 17 個，影集 11 個）。
- 開頁時選第 1 個分頁，並且立刻載入它。
- 所有分頁放得下時，沒有捲動按鈕。
- 放不下時：分頁列左右各出現 1 個捲動按鈕（寬 32，`ARROW_W`，白色三角形，字型沒有箭頭字元所以用畫的）。分頁在 2 個按鈕之間。
  - 點按鈕：分頁列移動 240（`ARROW_STEP`）。到端點時按鈕變灰，不能點。
  - 滑鼠停在分頁列上，橫向滾輪（或 Shift + 滾輪）移動分頁列。
  - 切換分頁後，分頁列自動移到看得到這個分頁。
  - 每個分頁都點得到：沒完全看到的分頁，露出的部分可以點。
- 點分頁：
  - 已經載入過：馬上切換，不送請求。
  - 沒載入過：送 1 個 `set` 請求。回應來之前，畫面留在原本的分頁，要開的分頁用淺底標示。回應來了才切換。
  - 請求失敗：畫面留在原本的分頁，log 印 1 行錯誤。再點同一個分頁會重送。
- 切換分頁時，焦點到這個分頁的第 1 張卡片。頁面往下捲過分頁列時，捲回分頁列的位置。

## 4. 載入更多

- 條件有 3 個，要同時成立：
  - 目前分頁的 `pagination.hasMore` 是 true。
  - 回應有 `cursorPagination.next`。
  - 畫面上的行已經到最後 1 行（判斷和 UX-NAV-GENRE 的往下載入相同）。
- 送同一個 `set` 請求，多 1 個查詢鍵 `after`，值是上一次回應的 `cursorPagination.next`。**[不確定]** 只記了鍵名，qa 實測時核對。值不對時請求失敗，不猜其他欄位（決定 179 第 2 點）。
- 同時只有 1 個請求。`hasMore` 是 false 時不再送。
- 回應來了，卡片接在後面。畫面上的卡片位置不動。
- 失敗：已載入的卡片留著，log 印 1 行，這個分頁不再自動載入。

## 5. 空的分頁

分頁沒有卡片（假資料的第 3 個分頁）時，分頁列照常顯示。分頁列下面是一行灰字：`data.page.visuals.emptyState` 的文字（和首頁「載入中…」「沒有內容」同一種畫法）。載入中顯示「載入中…」。沒有文字時是空白。

## 6. 狀態與 log

| 狀況 | 畫面 |
|---|---|
| 頁面請求中 | 頁面名稱用頂端列的名稱，下面「載入中…」 |
| 頁面請求失敗 | 錯誤框與重試鈕（和其他頂端列頁面相同，`F5`） |
| 第 1 個分頁的第 1 批失敗 | 整頁失敗，同上。沒有東西可以顯示 |
| 沒有分頁 | 只有名稱，下面是空頁文字 |

log（`NFVIEW_UI_LAYOUT=1` 時多印版面行）：

- `[disney] grid set tab=<分頁序號> items=<這次的張數> more=<0|1>`：每次載入 1 行。只有 `NFVIEW_UI_LAYOUT=1` 時印。
- `[browse] … page=movies grid tabs=<n>`、`grid set tab=<n> items=<n> total=<n> more=<yes|no>`、`grid more tab=<n>`、`grid tab=<n> cached`、`error page=movies grid set tab=<n> (<錯誤>)`：沒有分頁名稱、沒有片名、沒有 cursor。
- `[ui] layout grid tabs=<n> sel=<i> bar=<x,y,w,h> rects=<各分頁看得到的部分>`：測試用。

假資料（`browse --fake`）的請求紀錄：`[fake] gridpage page=<名稱> tabs=<n>`、`[fake] gridset tab=<n> after=<yes|no> items=<n>`。每 1 行是真服務的 1 個請求。

## 7. 請求

| 動作 | 請求 | 查詢鍵 |
|---|---|---|
| 開頁 | `getDeeplink`（v1.10，和現有頁面相同）取 `pageId`，再 `GET /explore/v1.21/page/<pageId>` | `disableSmartFocus`、`enhancedContainersLimit`、`limit` |
| 開分頁、切換分頁 | `GET /explore/v1.21/set/<id>` | `layoutId`、`limit`、`pageId`、`pageResolutionId`、`pageStyle`、`setResolutionId`、`setStyle`、`skipEligibilityCheck` |
| 捲到底 | 同上，多 `after` | 同上 + `after` |

- `limit` 是 48。其他值來自容器的 `params`。容器沒有的鍵不送，不補值。
- 頁面的 `enhancedContainersLimit` 是 0，`limit` 是 48。**[不確定]** 網頁版的值沒有記錄，qa 核對。
- 分頁是 `data.page.containers[]` 中 `type` 是 `set` 的容器；名稱是 `visuals.name`。
- 卡片是 `data.set.items[]` 中 `type` 是 `view` 的項目。詳細頁用 `actions[]` 中 `type` 是 `browse` 的 `pageId`，和現有的 Disney+ 詳細頁相同（`disney_catalog::title_ref`）。`visuals.isUnavailable` 是 true 的片仍列出，點開後由詳細頁的現有防備處理（REQ-UX-071）。

## 8. 驗證

- 假資料：`tests/fixtures/browse/disney-grid-movies.json`、`disney-grid-shows.json`。電影頁 3 個分頁：31 張、100 張（分 3 次：48、48、4）、0 張。
- 單元測試：`browse_grid.rs`（分頁切換、不重送、`after`、`hasMore`、失敗）、`disney_grid.rs`（解析與查詢鍵）、`disney_catalog.rs`（請求的路徑與查詢鍵）。
- 截圖（`docs/design/UX-NAV-DSN-GRID/`，只用假資料，用 `NFVIEW_UI_SCRIPT` 的 `shot=` 存，色數壓到 64 色以內，每張 300 KB 以下）：
  - `movies-tab1.png`：開「電影」頁，第 1 個分頁，31 張。
  - `movies-tab2.png`：點第 2 個分頁，48 張。
  - `movies-tab2-end.png`：捲到底 2 次，100 張，停在最後 1 行。
  - `movies-empty.png`：第 3 個分頁，空頁文字。
  - `shows-narrow.png`、`shows-narrow-end.png`：視窗寬 700，11 個分頁放不下，兩端有捲動按鈕；按右邊的按鈕 3 次到底。
  - `shows-last-tab.png`：點最後 1 個分頁，12 張。
