# UX-NOTIFY：頂端列的通知鈴

需求：REQ-UX-061（`docs/requirements/ux-flow.md`）。issue #555。資料來源：lead 決定 176 第 2 點，觀察紀錄 `docs/qa/NF-OBS-BATCH1.md` 第 67 項。

只有 Netflix 有通知鈴。頁面資料沒有 `notifications` 時，頂端列沒有鈴。

## 1. 資料

- 來源：GET `/browse` 的頁面。`reactContext.models.graphql.data` 的 `ROOT_QUERY` 有鍵以 `notifications(` 開頭（參數不寫死）。omniplay 本來就讀這份頁面（`catalog_pinot::from_graphql`），所以不另送請求，也不另外 GET 頁面。
- 解析：`catalog_pinot::notifications`。`NotificationsConnection` 的 `edges[].node` 是 Apollo 的 `{"__ref": …}`，用 `deref` 取 `Notification`。

| 欄位 | 讀自 | 沒有時 |
|---|---|---|
| `id` | `Notification.id` | 這則不列出 |
| `is_read` | `isRead` | false |
| `header`、`body` | `text.header`、`text.body`，照原樣 | 空字串 |
| `image` | `image.url` | 沒有圖 |
| `title_id` | `trackingInfo.titleId`（數字或數字字串，0 與 null 視為沒有） | 點選不動作 |

- 沒有 `notifications`：`None`，不是錯誤。有 `notifications` 但沒有 edge：空清單（有鈴，清單寫「沒有通知」，沒有點）。
- 資料放在 `PinotPage.notifications`，隨首頁存進 `PinotHome`。`Source::notifications()` 預設 `None`，只讀記憶體，不送請求。`Catalog`、`Delayed`、`Injected`、`AuthExpired`、`NetflixLogin` 都轉傳。
- 時機：每次首頁回應（`Job::Home`、`Job::Relogin`、`Job::PageUpdate`）之後讀一次（`App::sync_notify`），和 `sync_events` 同處。換設定檔後的首頁會再讀。
- 假資料：`tests/fixtures/browse/notifications.json`（3 則未讀，2 則有 `titleId`，1 則沒有）。其他檔用環境變數 `NFVIEW_FAKE_NOTIFICATIONS=<檔名>`（只收檔名，不收路徑）：`notifications-9.json`（9 則）、`notifications-read.json`（都已讀）。檔名不存在：沒有通知，沒有鈴。產生器：`tests/fixtures/browse/gen-ux-notify.py`。

## 2. 鈴（`Nav::Notify`）

- 在頂端列的右組，搜尋的左邊。位置由 `draw_bar` 的右組決定，寬度 `BELL_W` 44（和頂端列項目同高，正方形）。視窗窄時不進「瀏覽」選單（`Nav::fixed`）。
- 圖示：用繪圖指令畫的鈴（半圓頂加外擴的底，頂端與底部各 1 個小圓）。不用服務的圖示。縮放 1.3 倍，約 21×27 點。
- 顏色只用中性色（REQ-STY-001）：平常 `BAR_TEXT`，滑鼠停上去或清單開啟時 `BAR_TEXT_SELECTED`。清單開啟時底色 `BAR_BG_SELECTED`，滑鼠停上去時 `BAR_BG_HOVER`。
- 點：有 1 則 `isRead` 是 false 時，鈴的右上角畫 1 個白色實心圓，半徑 `4.5×1.3`，外圈黑色 1.5 點細線。不顯示數字。全部已讀或空清單：沒有點。
- 鍵盤焦點：`Focus::Nav(Nav::Notify)`，白色焦點框（`focus_ring`，REQ-STY-010）。左右方向鍵和其他項目相同。
- 點選或在焦點上按 `Enter`：開啟清單，並讓清單保持開啟（第 3 節）。

## 3. 清單

位置與尺寸：

| 項目 | 值 |
|---|---|
| 右緣 | 和鈴的右緣對齊，視窗太窄時左緣不小於 8 |
| 上緣 | 鈴的下緣加 6 |
| 寬 | 400（視窗寬減 16 小於 400 時用較小者） |
| 單則高 | 88 |
| 最高 | 6 則（528）。視窗放不下時，下緣離視窗底 16，最少 1 則高 |
| 底色 | `MENU_BG`，圓角 8，疊在頁面上方的獨立圖層 |
| 空清單 | 高 64，置中寫「沒有通知」 |

每則的內容（內距 12）：

- 圖：96×54（16:9），圓角 4，靠左、垂直置中。圖還沒載入時畫灰色底（`IMG_EMPTY`）。沒有圖的通知：文字靠左。圖用圖片快取下載，和卡片圖同一套（`Art::texture`）。
- 文字：`header` 14 點白色，`body` 13 點灰色（179）。各最多 2 行，超過用「…」。照原樣顯示，不改寫。
- 未讀：右側垂直置中 1 個白色實心圓，半徑 4。已讀：沒有。
- 分隔線：每則之間 1 點（灰 50），最後 1 則下面沒有。
- 滑鼠停在某則上，或鍵盤焦點在某則：底色 `ROW_HOVER`（灰 48）。鍵盤焦點另加白色焦點框，往內縮 2。

捲動：

- 項目超過可見高度時，用垂直捲動區。滑鼠滾輪在清單上只捲清單，不捲頁面。
- 鍵盤移動焦點時，清單捲到看得見焦點那則（`scroll_to_rect`）。
- 每次重新開啟，捲動位置回到最上面。

開啟與關閉：

| 動作 | 結果 |
|---|---|
| 滑鼠停在鈴上 150 ms | 開啟。清單「不保持」 |
| 點鈴（清單沒有保持） | 開啟並保持。從滑鼠開啟的清單，點鈴也變成保持 |
| 焦點在鈴按 `Enter` | 開啟並保持，沒有焦點的那則（`sel` 為空） |
| 滑鼠離開鈴、清單、兩者之間的空隙，300 ms | 關閉（只限不保持的清單） |
| 保持的清單：再點鈴、`Esc`、點清單外面 | 關閉 |
| 其他鍵（`/`、`P` 等） | 先關閉清單，再做那個鍵的事 |
| 頁面資料沒有通知（換設定檔後） | 關閉，鈴消失 |

清單開啟時，首頁的卡片不會因滑鼠停留而展開（`hover_ok`）。

## 4. 鍵盤（清單保持開啟時）

| 按鍵 | 動作 |
|---|---|
| `↓` | 第 1 次移到第 1 則，之後下一則。最後 1 則不動 |
| `↑` | 上一則。第 1 則不動。沒有焦點時不動 |
| `←` `→` | 不動作（網頁版的方向鍵不進清單，REQ-UX-051） |
| `Enter` | 開啟焦點那則。沒有焦點的那則時不動作 |
| `Esc` | 關閉清單，焦點回到鈴 |

## 5. 點選一則

- `titleId` 有值：關閉清單，開啟這部片的詳細頁（`open_details`，只知道 id，種類先當電影，詳細頁讀回後修正）。詳細頁自己送它的請求。
- `titleId` 沒有值：不動作。清單保持開啟，畫面不變，不送請求。
- 開啟清單、點選通知，都不送「已讀」請求。網頁版也沒有送。通知的已讀狀態只在頁面再讀一次時改變。

## 6. log

只印數量，不印文字、片名與 id。

```
notify count=3 unread=3
notify open via=<hover|click|enter> count=3
notify focus index=<n>
notify click index=<n> via=<click|enter> open=<details|none>
notify close via=<esc|click|enter|leave|outside|key|pick|none|no-bell>
notify none
[ui] layout notify bell=<x,y,w,h> dot=<true|false> count=<n>
[ui] layout notify panel=<x,y,w,h> rows=<n>
```

`nav=notify via=<click|enter>` 是頂端列的既有格式。

## 7. 測試

- 單元測試：`catalog_pinot::tests`（參照解析、`isRead`、`titleId` 有值與沒有值、沒有 `notifications`、空 edge）、`browse_notify::tests`（點、開關、滑鼠等待、鍵盤、點選、不送請求、log 沒有文字、版面）、`browse::tests::fake_notifications_load`。
- 畫面（`docs/design/UX-NOTIFY/`，假資料，已裁切到右上角）：`bell-dot.png`（3 則未讀）、`list-hover.png`（滑鼠開啟）、`list-keyboard.png`（鍵盤焦點）、`list-9-last.png`（9 則，捲到最後 1 則）、`bell-no-dot.png`（都已讀）、`no-bell.png`（沒有通知資料）、`click-no-title.png`（點沒有 `titleId` 的那則，清單不變）。
- 指令：`NFVIEW_UI_LAYOUT=1 tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`。用暫時的 HOME 與 `XDG_*`。第一個畫面是設定檔選單，先按 `Enter`。腳本例：`1:key=enter;3:tap=1032,40;4:shot=<檔>.png`（鈴在 `1010,18,44,44`）。

## 8. 不在本任務

- 「已讀」請求。網頁版沒有送，這裡也不送。
- 其他服務的通知。
- 通知的 `landingPage`、`textTarget`、`targetUrl`（沒有 `titleId` 時不動作）。
