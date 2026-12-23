# UX-NAV-GENRE：頂端列的「節目」「電影」頁（Netflix）

需求：REQ-UX-060 (1) 與驗收 (1)、(3)、(6)、(8)（`docs/requirements/ux-flow.md`）。issue #545。

來源：

- 網頁版紀錄：`docs/qa/NF-OBS-LINKS.md` N 節（請求、排數）。
- lead 決定 163 第 4 點（`handoff/KICKOFF-lead.md`）：節目是類型 83，請求和 UX-DETAIL-LINKS 的類型頁共用。
- 共用的類型頁：`docs/design/UX-DETAIL-LINKS.md` 第 4 節（`GetGenreUnifiedEntityId` → `GetBrowsePage` → `FetchMoreSections`）。

本任務不做：

- 「最新熱門」「按照語言瀏覽」（資料來源未定）。
- Disney+ 的節目、電影頁（UX-NAV-DSN-GRID）。Disney+ 的頁面照現狀。
- 「類型」選單的鍵盤開啟。選單開啟後，`↑` `↓` `Enter` `Esc` 可用；開啟只能用滑鼠點。**[後續]**

數值都在 `src/theme.rs` 的 `theme::genre_menu`。單位是邏輯像素。

## 1. 頁面

頂端列的「節目」「電影」是 `NavPage::Shows`、`NavPage::Movies` 的分頁，行為和其他頂端列頁面相同（`browse_nav.rs`）：第一次點選才送請求，再點是原來的畫面；`Esc` 留在這一頁。

Netflix 的這 2 頁是類型頁：

```
頂端列
┌ 主打區（Billboard）──────────────────────────────┐   ← 回應的第 1 個主打區
└─────────────────────────────────────────────────┘
節目  [ 類型 ▾ ]                                      ← 標題 28 pt 白字；按鈕在標題右邊
排 1：卡片 16:9 …
排 2 …
排 3 …
（往下捲）排 4 … 排 49
```

| 項目 | 值 |
|---|---|
| 標題 | 「節目」或「電影」（`NavPage::label`），28 pt（`theme::person::FONT_HEAD`），白字，靠左（和類型頁的標題同字級）。沒有服務名稱，沒有設定檔切換與移除服務（首頁的服務列） |
| 主打區 | `GetBrowsePage` 回應的第 1 個 `PinotSingleItemSection`，版面、按鈕、鍵盤和首頁的主打區相同（REQ-UX-001）。片名、簡介、背景圖在 Falcor `videos` 請求中和排內的片子一起取，不另送請求（`genre_rows` 的 `billboard`） |
| 排 | 照回應的順序與數目，卡片和操作和首頁相同（REQ-UX-004、REQ-BRW-020、REQ-BRW-011）。每排只列回應給的片子，不向右載入更多 |
| 載入更多 | 見第 4 節 |
| 沒有 `genres` | 沒有「類型」按鈕。頁面其他部分照常 |
| 載入中、失敗 | 載入中和失敗時，標題仍是服務名稱與服務列，和其他頂端列頁面相同；載入成功後換成上表的標題 |

UX-DETAIL-LINKS 的類型頁（從詳細頁的連結開啟）**不變**：沒有主打區、沒有「類型」按鈕。主打區與「類型」選單只有頂端列的這 2 頁有（`Catalog::feed`）。

## 2. 「類型」按鈕

| 項目 | 值 |
|---|---|
| 位置 | 標題文字右邊 24（`BTN_GAP`），和標題文字垂直置中 |
| 大小 | 104 x 32（`BTN_W`、`BTN_H`），圓角和頂端列項目相同（24） |
| 文字 | 「類型」，16 pt，白字（`FONT`），右邊有向下的小三角形（10 x 7，白色，用畫的，字型沒有箭頭字元） |
| 外框 | 1 px 白線 |
| 滑鼠停在按鈕上 | 背景變亮（和頂端列項目的停留相同）。**不開啟選單** |
| 點選 | 開啟選單。選單已開啟時，點選關閉 |
| 選單開啟時 | 按鈕的背景是選取色 |

## 3. 「類型」選單

| 項目 | 值 |
|---|---|
| 位置 | 按鈕下方 6（`MENU_GAP`），左緣和按鈕對齊，畫在所有排上方（Foreground） |
| 項目 | 200 x 36（`ITEM_W`、`ITEM_H`），文字白字，靠左 |
| 欄 | 每欄 12 個（`COL_ITEMS`），多的往右排下一欄。每欄由上到下 |
| 背景 | 深灰（`MENU_BG`）圓角 4，項目外 4（`PAD`） |
| 滑鼠停在項目上 | 背景變亮 |
| 點項目 | 選單關閉，開那個類型的頁面（第 5 節） |
| 點選單與按鈕以外 | 選單關閉 |
| 鍵盤（選單開啟時） | `↑` `↓` 移動亮框（頭尾停住），`Enter` 開亮框的類型，`Esc` 關閉（頁面留在原處）。別的按鍵先關閉選單，再照原本的功能 |
| 滑鼠停在排的卡片上 | 選單開啟時，卡片不展開 |
| 項目名稱 | 取自 `GetGenreSubgenres`，不寫進 log |

## 4. 請求與資料

Netflix 的這 2 頁只送網頁版的 4 種 GraphQL 請求（決定 74）：

| 時機 | 請求 | `variables` 的鍵 |
|---|---|---|
| 開頁，1 次（依 `genreId` 快取到換設定檔） | `GetGenreUnifiedEntityId`（`9a0eeda9-0276-4bf5-8325-104e2294fa33`） | `genreIds`（`[83]` 或 `[34399]`） |
| 開頁 | `GetBrowsePage`（`45fea3f2-7662-4ecc-ad63-df2167acba79`） | `categoryId`（字串）、`pageSize` 40、`sectionCount` 8、`carouselPageSize`、`sectionsAfterCursor`（null）與圖片參數（和 `FetchMoreSections` 的常數相同） |
| 開頁 | `GetGenreSubgenres`（`563f7889-6145-41c4-a335-d3928c9edabd`） | `categoryFilter` |
| 往下捲 | `FetchMoreSections`（`23353d4c-804d-4494-8461-d534c2761004`） | `pageId`、`sectionsAfterCursor`、`sectionCount`、`pageSize`、`carouselPageSize` |

加上排內片子的 Falcor `videos` 請求（和類型頁相同，標題與海報）。

- 載入更多：每個 Netflix 區段在畫面上的排接近最後 1 排時送 1 次 `FetchMoreSections`（`feed_check`），一次 1 個請求，新的排接在下面。回應的 `hasNextPage` 是 false 之後不再送。失敗：保留現有的排，不再送，log 1 行。
- `GetGenreSubgenres` 失敗：沒有「類型」按鈕，頁面照常，log 1 行（`[catalog] genre subgenres failed`）。
- `categoryId` 的取得：v0.18.0-rc.1 的實測發現 `GetGenreUnifiedEntityId` 的回應沒有字串 `categoryId`。DEF-GENRE-CATEGORYID（issue #546）改成 `genre-<genreId>`（決定 174）。本任務和類型頁共用 `Catalog::category_id`，沒有另寫一份。#546 合併後，合併 main 沿用它的函式。在那之前，真實 Netflix 的節目、電影頁開不起來。
- 電影的類型 id 是 34399 **[不確定]**：qa 沒有記錄電影頁的網址。qa 實測時對照網址，`catalog.rs` 的 `GENRE_MOVIES` 一處可改。
- `GetGenreSubgenres` 的 `categoryFilter` 值是 `categoryId` 字串 **[不確定]**（qa 只記錄了鍵）。回應的形狀 **[不確定]**：程式取 `data` 底下每個有數字 `genreId` 與名稱（`name`、`displayName`、`title`、`displayString`）的物件，依文件順序，每個 id 一次（`parse_subgenres`）。qa 實測時對照 log 的 `genre subgenres n=<數目>`。
- log 只有數目，沒有類型名稱、id、游標：`page=shows ready ms=… rows=<n> more=<yes|no> genres=<n>`、`page=shows more`、`page=shows more ready rows=<n> total=<n>`、`menu=genre open items=<n>`、`menu=genre pick index=<i>`。

## 5. 選類型與返回

選單的項目和詳細頁的類型連結開同一種頁面（UX-DETAIL-LINKS 第 4、5 節）：

- 點項目：送 `Job::Genre`（`GetGenreUnifiedEntityId` 快取後只有 `GetBrowsePage`），**節目頁留在畫面上**。回應成功才開新頁，新頁是頁面堆疊的 1 個 `Home` 項目，標題是類型名稱。失敗：留在節目頁，log 1 行。
- 開頁前使用者離開了這一頁（點別的頂端列項目、換設定檔）：回應丟掉，log 1 行。
- 返回：類型頁按 `Esc` 或返回鍵，回到節目頁（或電影頁），排、捲動位置和已載入的排都和離開時相同，選單是關閉的。
- 頂端列沒有項目被選取（類型頁）。點頂端列項目，先關掉這一頁再開那一頁。

## 6. 假資料與驗證

`tests/fixtures/browse/gen-ux-genre.py` 產生 `genre-83.json`（節目）與 `genre-34399.json`（電影）：

- `rows`：第 1 次的 3 排（內容同 `page-shows.json`、`page-movies.json`）。`more`：2 次 `FetchMoreSections`，各 2 排，共 7 排。
- `billboard`：主打區的片子 id（節目 81004、電影 81005）。`genres`：選單的類型（動作冒險、喜劇、劇情），id 8001 到 8003，各有 `genre-<id>.json`。
- 沒有這個檔案時，Netflix 的假資料用 `page-<名稱>.json` 的排（沒有主打區、沒有「類型」按鈕）。

驗證（`tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`，`NFVIEW_UI_LAYOUT=1`，暫時的 HOME、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`）：

1. 用 `NFVIEW_UI_SCRIPT` 點頂端列的「節目」（座標取 `[ui] layout bar` 行）。2 秒內出現主打區與 3 排，標題是「節目」，沒有服務名稱。
2. 滑鼠停在「類型」上 2 秒（`hover=`）：`[ui] layout genre` 行的 `open=false`。點「類型」（`tap=`）：`open=true`，`items=` 有 3 個矩形。
3. 點第 1 個項目：2 秒內出現類型頁，`Esc` 回到節目頁。
4. 往下捲（`wheel=`）：排數由 3 增加到 5、7，之後不再增加。

單元測試：`browse_feed.rs`（頁面、載入更多、選單、選類型）、`catalog.rs`（`feed_pages_requests_billboard_and_menu`：請求種類與 `variables` 的鍵）、`catalog_pinot.rs`（`subgenres_body_and_parse`）。

截圖在 `docs/design/UX-NAV-GENRE/`，只有假資料。
