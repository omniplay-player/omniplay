# UX-DETAIL-KEYNAV：詳細頁的卡片與季選單的鍵盤操作

需求：REQ-UX-085（`docs/requirements/ux-flow.md`），REQ-UX-051 的延伸。issue #436。lead 決定 145 補充。

來源：

- 網頁版詳細頁的鍵盤操作沒有觀察紀錄（REQ-UX-085 **[待觀察]**）。本設計照 omniplay 現有的規則：`Tab` 在區塊之間移動，方向鍵在區塊內移動。
- 焦點框：`docs/design/UX-DETAIL-FOCUS.md` 第 3 節。
- 卡片的格子：`docs/design/UX-DETAIL-SIMILAR.md`（每列 3 張，間距 16）。

不在本任務：圓形關閉鍵的焦點（`Esc` 已可關閉詳細頁），`Shift`＋`Tab`（和 `Tab` 相同，和現在一樣）。

## 1. `Tab` 的順序

| 順序 | 元素 | 有這個元素的條件 | log |
|---|---|---|---|
| 1 | 播放鍵 | 一律有 | `details focus=play` |
| 2 | 我的清單 | 服務支援我的清單 | `details focus=mylist` |
| 3 | 「更多」 | 演員超過 3 位（REQ-UX-080） | `details focus=more` |
| 4 | 季選單 | 2 季以上的影集（REQ-UX-013） | `details focus=season` |
| 5 | 預告項目 | 有預告。每個項目 1 站 | 第 1 個 `details focus=trailer`，其他 `details focus=trailer index=<i>` |
| 6 | 選集的卡片 | 電影，系列有卡片（REQ-UX-081） | `details focus=collection index=0` |
| 7 | 類似影片的卡片 | 有類似影片（REQ-UX-012） | `details focus=similar index=0` |

- 最後 1 站之後回到播放鍵。
- 頁面沒有的元素跳過。
- `Tab` 進入卡片區塊時，焦點在第 1 張卡片。卡片區塊內按 `Tab`，焦點移到下一個區塊。
- 預告項目之間的移動和現在相同。
- 季選單開啟時按 `Tab`：先關閉季選單（log `details season menu close`），再移到下一站。
- 每次移動後，頁面捲到看得到這一站（第 5 節）。
- 程式：`Model::details_tab_next`（`src/browse_details.rs`）。先依上表列出頁面有的站，再找目前的站，移到下一站。

## 2. 卡片格內的方向鍵

卡片排成每列 3 張（`theme::similar::COLS`）。焦點在卡片時：

| 按鍵 | 動作 |
|---|---|
| `←` | 同一列的前 1 張。列的第 1 張不動 |
| `→` | 同一列的後 1 張。列的最後 1 張不動 |
| `↑` | 上 1 列的同一欄。第 1 列不動 |
| `↓` | 下 1 列的同一欄。那一欄沒有卡片時，移到那一列的最後 1 張。最後 1 列不動 |

- 焦點不離開這個區塊。
- 焦點在卡片時，方向鍵不改集的焦點，也不換季。
- 焦點有移動時，log 印 1 行 `details focus=<collection|similar> index=<N>`。N 從 0 開始。沒有移動時不印。
- 例子：7 張卡片（3、3、1）。從 0 按 `→` 2 次是 2，再按 `→` 仍是 2。按 `↓` 是 5，再按 `↓` 是 6。再按 `↓` 仍是 6。按 `↑` 是 3。
- 程式：`grid_step`（純函式，有單元測試）與 `Model::card_step`。

## 3. `Enter`

| 焦點 | 動作 |
|---|---|
| 類似影片的卡片 | 開啟那部片的詳細頁，和點卡片相同（`similar_open`）。log `page=details open id=<id>` |
| 選集的卡片 | 直接播放那部片，不開詳細頁，顯示載入畫面（`collection_play`）。log `[ui] loading show kind=play` |
| 季選單（沒有開啟） | 開啟季選單（第 4 節） |
| 季選單（開啟） | 換到選取的季（第 4 節） |

- 焦點留在原本的卡片上。卡片的焦點存在 `DetailsState.card_focus`，原本的詳細頁存在 `details_prev`。
- 選集的播放結束（播完、`Esc`、失敗）或類似影片的詳細頁關閉（`Esc`）後，原本的詳細頁回來。焦點在同 1 張卡片，捲動位置不變。log 在 `page=details resume id=<id>` 之後印 `details focus=<collection|similar> index=<N>`。

## 4. 季選單

原本是 egui 的 ComboBox。程式在 `raw_input_hook` 取走詳細頁的 `Tab`，egui 看不到這個鍵，季選單拿不到焦點。所以改成 omniplay 自己畫按鈕與清單，自己管理開關：

- 狀態：`DetailsState.season_focus`（焦點在季選單）與 `DetailsState.season_menu`（`Some(<選取的季>)` 表示開啟）。
- 按鈕：位置與大小不變（「集數」標題列的右邊，寬 200，高 32）。外觀用 egui 按鈕的顏色。滑鼠停留與開啟時的顏色和原本的 ComboBox 相同。左邊是目前的季名（字級 `FONT_SEASON`），右邊是向下的三角形。
- 清單：開在按鈕下方，間距 `SEASON_MENU_GAP`（4）。內距 `SEASON_LIST_PAD`（6），每 1 季高 `SEASON_ITEM_H`（32），寬和按鈕相同。選取的季用 egui 的選取底色。清單在最上層。

鍵盤：

| 狀態 | 按鍵 | 動作 | log |
|---|---|---|---|
| 焦點在季選單，沒有開啟 | `Enter` | 開啟。選取目前的季 | `details season menu open` |
| 同上 | `←` `→` | 換到上一季、下一季，和現在相同 | `season index=<N> number=<M>` |
| 同上 | `↑` `↓` | 沒有作用 | 無 |
| 開啟 | `↑` `↓` | 選取上一季、下一季。兩端不動 | 無 |
| 開啟 | `←` `→` | 沒有作用 | 無 |
| 開啟 | `Enter` | 關閉。選取的季不是目前的季時換季，2 秒內集清單更新（REQ-BRW-021）。焦點留在季選單 | `details season menu close`，換季時再印 `season index=<N> number=<M>` |
| 開啟 | `Esc` | 只關閉。不換季，詳細頁不關閉 | `details season menu close` |
| 開啟 | `Tab` | 關閉，焦點移到下一站 | `details season menu close` |

滑鼠：

- 點按鈕：開啟。開啟時再點按鈕：關閉。
- 點清單中的 1 季：關閉，換到那一季。
- 點清單外的位置：關閉清單。結果依點的位置分成 2 種：
  - 點詳細頁外的深色遮罩，或詳細頁上沒有動作的位置：只關閉清單。詳細頁不關閉，不換季。這和舊的 egui ComboBox 不同。舊的做法在同一次點選中關閉清單，也關閉詳細頁。
  - 點集、預告項目、卡片等有動作的元素：關閉清單，再執行那個元素的動作。例如點集就播放那一集，點類似影片卡片就開那部片的詳細頁。
- 程式：清單外的點選是 `Hit::SeasonMenuClose`。有動作的元素比季選單晚畫，它的 `Hit` 取代 `SeasonMenuClose`。`apply` 先關閉清單，再執行那個 `Hit`。遮罩的 `Hit::Close` 比內容早算，內容的 `SeasonMenuClose` 取代它。單元測試：`season_menu_mouse`。
- 點選不移動鍵盤焦點，頁面不捲動。

## 5. 捲動

焦點移到不在可見範圍的元素時，頁面捲到這個元素整個看得到。用現有的 `details_reveal` 與 `PageFit::line_showing`，0.2 秒的捲動動畫，log `details reveal top=<位置>`。

| 焦點 | 要看得到的範圍 |
|---|---|
| 季選單 | 按鈕。開啟時加上清單（`season_list_h`） |
| 卡片 | 這張卡片（`browse_similar::card_rect`） |

- `PageFit` 加 3 個欄位：`season`（按鈕的上下緣）、`collection` 與 `similar`（區塊的上緣與寬度）。單位和其他欄位相同，從內容頂端算起。
- 卡片的位置由區塊的上緣與寬度算出，所以按鍵後還沒重畫時，位置也是對的。

## 6. 焦點框

照 `docs/design/UX-DETAIL-FOCUS.md` 第 3 節：

| 元素 | 框 | 常數 |
|---|---|---|
| 類似影片、選集的卡片 | 外側，貼著卡片，圓角 4 | `theme::similar::RADIUS_CARD_FOCUS`（等於 `RADIUS_CARD`） |
| 季選單 | 外側，貼著按鈕，圓角 2 | `theme::detail::RADIUS_SEASON_FOCUS` |

- 顏色與粗細：`detail::FOCUS`、`detail::FOCUS_W`（白色，粗 2）。
- 焦點在卡片或季選單時，播放鍵與集的列沒有框（`DetailsState::row_focus`）。
- `[ui] layout details` 的 `ring_at=` 加 3 種元素：`season`、`collection`、`similar`。格式和其他元素相同，例如 `ring_at=similar:213,370,277,296:4`。

## 7. 和其他焦點的關係

- 點詳細頁的其他元素（集、預告、卡片、播放鍵等）時，卡片與季選單的鍵盤焦點取消，和「更多」相同。點季選單本身不取消季選單的焦點。
- 焦點不在卡片與季選單時，所有按鍵照現在的做法（REQ-UX-079、083）。

## 8. 假資料

`tests/fixtures/browse/titles-ux-keynav.json`，由 `gen-ux-keynav.py` 產生。片名與演員名都是虛構的。在搜尋頁輸入 `鍵盤測試` 可以找到。類似影片與選集的卡片用 `titles-ux-similar.json` 與 `titles-ux-collection.json` 的片子。

| id | 片子 | 用途 |
|---|---|---|
| 89851 | 2 季的影集（各 3 集），5 位演員，2 個預告項目，7 部類似影片 | 驗收 (1)、(2)、(3) 的類似影片、(4)、(5) |
| 89852 | 1 季的影集，1 個預告項目，3 部類似影片 | 驗收 (1)：沒有季選單 |
| 89853 | 電影，1 個預告項目，系列 7 部，7 部類似影片 | 驗收 (1)：預告之後是選集。驗收 (3) 的選集 |

89801（`titles-ux-collection.json`，沒有預告）也可以測選集：`Tab` 是「更多」之後到選集。

## 9. 改動的檔案

| 檔案 | 改動 |
|---|---|
| `src/browse.rs` | `DetailsState` 加 `season_focus`、`season_menu`、`card_focus` 與 `row_focus()`。`Enter`、方向鍵、`Esc` 的分派。回到詳細頁時印卡片的焦點 |
| `src/browse_details.rs` | `Tab` 的順序、卡片格、季選單的狀態與繪製、捲動、焦點框、`ring_at=` |
| `src/browse_similar.rs` | `draw_section` 加焦點的卡片，畫框 |
| `src/theme.rs` | `similar::RADIUS_CARD_FOCUS`、`detail::RADIUS_SEASON_FOCUS`、`SEASON_MENU_GAP`、`SEASON_LIST_PAD`、`SEASON_ITEM_H` |
| `tests/fixtures/browse/` | `gen-ux-keynav.py`、`titles-ux-keynav.json` |
| `docs/usage.md` | 詳細頁的按鍵表、捲動、焦點框、測試片 |
