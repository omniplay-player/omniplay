# UX-NAV-LANG：頂端列的「按照語言瀏覽」頁（Netflix）

需求：REQ-UX-060 (3) 與驗收 (5)、(6)、(7)（`docs/requirements/ux-flow.md`）。issue #574。

來源：

- 網頁版紀錄：`docs/qa/NF-OBS-BATCH1.md` 第 72 項（2 個選單、請求）、`docs/qa/NF-OBS-BATCH3.md` 第 76 項（選項在 `falcorCache`）。
- lead 決定 176 第 3 點、決定 180 第 2 點（`handoff/KICKOFF-lead.md`）：GET `/browse/original-audio`，從頁面內嵌的 `falcorCache` 讀選項與第 1 份清單，不解析 HTML 連結。
- 共用的頁面元件：`docs/design/UX-NAV-GENRE.md`、`docs/design/UX-NAV-NEW.md`（`browse_feed.rs`，`Source::feed`、`Job::PageMore`）。

本任務不做：

- 排序選單（網頁版沒有）。
- 選單的鍵盤開啟。選單開啟後，`↑` `↓` `Enter` `Esc` 可用；開啟只能用滑鼠點（和「類型」選單相同）。**[後續]**
- Disney+ 沒有這一頁（`Source::pages` 不列）。

數值在 `src/theme.rs` 的 `theme::lang_grid` 與 `theme::genre_menu`。單位是邏輯像素。

## 1. 頁面

頂端列的「按照語言瀏覽」是 `NavPage::Languages` 的分頁，行為和其他頂端列頁面相同（`browse_nav.rs`）：第一次點選才送請求，再點是原來的畫面；`Esc` 留在這一頁。

```
頂端列
按照語言瀏覽  [ 原音 ▾ ] [ 所有語言 ▾ ]            ← 標題 28 pt 白字；2 個按鈕在標題右邊
                                                    （標題與卡片之間留一段空白，見第 4 節）
卡片 卡片 卡片 卡片 卡片                            ← 格狀清單，沒有排標題
卡片 卡片 卡片 卡片 卡片
…（往下捲，載入更多）
```

| 項目 | 值 |
|---|---|
| 標題 | 「按照語言瀏覽」（`NavPage::label`），28 pt，白字，靠左。沒有服務名稱，沒有設定檔切換與移除服務 |
| 主打區 | 沒有 |
| 排序選單 | 沒有 |
| 載入中、失敗 | 和其他頂端列頁面相同：載入中標題是服務名稱與服務列，載入成功後換成上表的標題 |
| 沒有選項 | 頁面沒有 `subgenres` 時，沒有按鈕；格狀清單照常。第 2 個選單沒有項目時，沒有第 2 個按鈕 |
| 沒有片子 | 清單是空的：顯示「沒有內容」（和其他頂端列頁面相同） |

## 2. 2 個按鈕

| 項目 | 第 1 個（種類） | 第 2 個（語言） |
|---|---|---|
| 位置 | 標題文字右邊 24（`genre_menu::BTN_GAP`），和標題垂直置中 | 第 1 個右邊 12（`lang_grid::BTN_SPACE`） |
| 大小 | 104 x 32（`BTN_W`、`BTN_H`） | 168 x 32（`lang_grid::LANGUAGE_BTN_W`、`BTN_H`） |
| 文字 | 目前的種類：原音、配音或字幕。16 pt，白字 | 目前的語言。還沒選時是「所有語言」。16 pt，白字，超過按鈕寬時在箭頭前切掉 |
| 其他 | 圓角、外框、向下的小三角形和「類型」按鈕相同；滑鼠停留背景變亮，**不開啟選單**；點選開啟，選單已開啟時點選關閉；選單開啟時背景是選取色 | 同左 |

開頁時種類是「原音」，語言是「所有語言」（網頁版開頁時沒有選語言）。

## 3. 2 個選單

形狀、尺寸、停留與點選的行為和「類型」選單相同（`UX-NAV-GENRE.md` 第 3 節）：項目 200 x 36，每欄 12 項，多的往右排下一欄，位置在按鈕下方 6，畫在卡片上方。

| 項目 | 值 |
|---|---|
| 種類選單 | 3 項：原音、配音、字幕。文字是通用的中文，不是回應的文字。目前的種類有選取色 |
| 語言選單 | 項目文字是目前種類的 `subgenres[n].name`（每種類各 51 項，沒有值的項目不列出）。目前的語言有選取色 |
| 打開 | **不送請求**（選項已經在頁面的 `falcorCache`） |
| 點項目、`Enter` | 選單關閉，送 1 次 Falcor 請求（第 5 節）。已選的項目：只關閉，不送請求 |
| 點選單與按鈕以外、`Esc` | 選單關閉，頁面不變 |
| 鍵盤（選單開啟時） | `↑` `↓` 移動亮框（頭尾停住），`Enter` 選亮框的項目。別的按鍵先關閉選單，再照原本的功能 |
| 停留在卡片上 | 選單開啟時，卡片不展開 |
| 換種類 | 語言回到「所有語言」，語言選單換成這個種類的選項 |
| 回應來之前 | 卡片和按鈕文字保持原樣，回應成功才一起換掉 |

## 4. 格狀清單

格狀清單用首頁的「排」顯示（`context` 是 `browse_grid::GRID_CONTEXT`，和 Disney+ 格狀頁共用：沒有標題、行高 `grid_h`）：每排的卡片數是視窗顯示的欄數（`HomeState::vis_cols`，4、5 或 6，依視窗寬度的級距），排沒有標題。所以卡片的操作和首頁相同：滑鼠停留展開（REQ-UX-004）、點卡片或 `Enter` 開啟詳細頁（REQ-BRW-020）、直向滾輪捲動整頁（REQ-BRW-011）、方向鍵移動。

| 項目 | 值 |
|---|---|
| 欄數 | 視窗寬度的級距決定：1 級 4 欄，2 級 5 欄（1280 寬），3 級 6 欄。視窗大小改變時，排重排，有焦點的卡片仍是有焦點的卡片（`Model::lang_sync`） |
| 卡片 | 16:9，大小和首頁相同（`home::card_size`），欄距 8（`CARD_GAP`） |
| 行距 | 卡片下方 16（`theme::grid::ROW_GAP`，和 Disney+ 格狀頁相同），首頁的排是 32 加標題高度 |
| 標題下方的空白 | 標題與第 1 行卡片之間多留一段空白：第 1 行的卡片展開時（`CARD_SCALE` 1.5）往上多出卡片高度的 1/4，空白讓展開的卡片不蓋住 2 個按鈕（`netflix_lang::head_gap`）。1280 寬約 36 |
| 左右箭頭 | 沒有（格狀清單不橫向捲動） |
| 載入更多 | 見第 5 節。捲到接近最後 1 行時載入，每次 48 張以內，新的卡片接在後面，捲動位置不變 |
| 載入中 | 標題旁的按鈕照常。換選項時舊卡片留著，回應來了才換（第 3 節） |

## 5. 請求與資料

| 時機 | 請求 | 說明 |
|---|---|---|
| 開頁 | 1 次 GET `/browse/original-audio` | 解析頁面內的 `netflix.falcorCache`（`netflix_latest::falcor_cache`，和最新熱門共用）。選項在 `genres[<id>].subgenres[<n>]`；第 1 份清單在有 `su` 的那個 genre 的 `su`。開頁不另送 Falcor 請求 |
| 打開選單 | 不送 | |
| 選種類或語言 | 1 次 Falcor `POST pathEvaluator` | 4 個 `path`（見下），genre id 是選項的 `id`（種類是那個種類的 genre id） |
| 往下捲 | 1 次 Falcor `POST pathEvaluator` | 2 個 `path`，從已載入的卡片數起 |

選種類或語言的 4 個 `path`（`netflix_lang::paths(<id>, 0)`，照網頁版，`docs/qa/NF-OBS-BATCH1.md` 第 72 項）：

1. `["genres", <id>, ["id","listId","name","requestId","trackIds"]]`
2. `["genres", <id>, "su", "requestId"]`
3. `["genres", <id>, "su", {"from":0,"to":48}, "itemSummary"]`
4. `["genres", <id>, "su", {"from":0,"to":48}, "reference", ["availability","episodeCount","inRemindMeList","queue","summary"]]`

往下捲的 2 個 `path`（`paths(<id>, <已載入張數>)`）：第 3、4 個，範圍是 `{"from":<張數>,"to":<張數+47>}`。網頁版記錄的第 2 次是 `{"from":49,"to":96}`，所以每次 48 張，從已載入的張數起，不漏張。

- **載入到哪裡結束 [不確定]**：回應的張數比要求的少（第 1 次 49 張、之後 48 張），就是清單的結尾，不再送請求。網頁版沒有記錄清單的總數。頁面快取的第 1 份清單少於 49 張時也當作結尾。qa 用 Netflix 往下捲核對。
- 回應的卡片取 `itemSummary` 的 `title`、`type`、`boxArt`，沒有的片子退回 `summary`（和最新熱門、人物頁相同的讀法 **[不確定]**）。不另送 `videos` 請求。

### 3 個 genre id 對應哪個種類 [不確定]

頁面的 `genres` 有 3 個 genre 帶 `subgenres`（`docs/qa/NF-OBS-BATCH3.md`：81555714、81586477、81586478，各 51 項）。回應沒有說哪個是原音、配音或字幕。做法：3 個 id 由小到大，依序是原音、配音、字幕（`netflix_lang::parse_page`）。依據：

- 網頁版第 1 個選單的順序是原音、配音、字幕（`/browse/original-audio`、`/browse/audio`、`/browse/subtitles`）。qa 記錄的 3 個 id 由小到大（81555714 < 81586477 < 81586478），推測和選單同序。
- 快取的資料裡沒有種類的名稱：qa 只記錄了 `subgenres`，沒有記錄這 3 個 genre 的 `name`。有 `name` 時，依 `name` 判斷比依 id 的順序可靠，qa 實測時一併記錄。

這個對應沒有被資料證明。qa 用 Netflix 實測，步驟如下：

1. 開 omniplay 的「按照語言瀏覽」頁。log 的 `languages page items=<n> kinds=3 options=<n>` 確認讀到 3 個種類。
2. 在網頁版開 `/browse/original-audio`、`/browse/audio`、`/browse/subtitles`，各打開語言選單，記下前 5 項的文字與總數。
3. 在 omniplay 依序選「原音」「配音」「字幕」，打開語言選單，對照第 2 步：前 5 項的文字與總數要相同。
4. 各選 1 個語言，卡片的前 5 張片名要和網頁版同一語言的清單相同。
5. 任何一項不同：記下實際的對應（omniplay 的哪個種類是哪個 genre id，可從選語言時 Falcor 請求的 `path` 取得），lead 改 `parse_page` 的排序。
6. 順便記錄這 3 個 genre 在 `falcorCache` 裡有沒有 `name`。有的話，改依 `name` 判斷。

不符時只改 `parse_page` 的排序一處。

log 只印數量：`[catalog] languages page items=<n> kinds=<n> options=<n>`、`[catalog] languages items=<n> from=<n>`、`page=languages ready ms=<ms> service=<名稱> items=<n> kinds=<n> more=<yes|no>`、`page=languages more ready items=<n> total=<n>`、`page=languages pick ready items=<n>`、`menu=<kind|language> open items=<n>`、`menu=<kind|language> pick index=<i>`。不印片名、語言名稱、genre id。

## 6. 假資料與驗證

`tests/fixtures/browse/gen-ux-lang.py` 產生 `languages.json`：

- `current`：第 1 份清單的 genre（60 張，頁面給 49 張，往下捲再 11 張）。`kinds`：3 個種類的 genre id 與語言選項（原音 12 項、配音 6 項、字幕 7 項，每 5 項後有 1 個沒有名稱的項目，不列出）。`lists`：各 genre 的片子。原音的日語 22 張、韓語 18 張（同 `page-languages.json`）；字幕種類 130 張（49、48、33 三次）。
- `page-languages.json` 仍是頁面檔：拿掉它，頂端列不顯示這一項，log 沒有錯誤（REQ-UX-060 驗收 (7)）。拿掉 `languages.json`，這一頁是 `page-languages.json` 的排。
- 假資料的 log：開頁 `[fake] languages page get items=49`（對應 1 次 GET）；選項與往下捲 `[fake] languages falcor genre=<id> from=<n> to=<n> items=<n>`（對應 1 次 Falcor 請求）。

驗證（`NFVIEW_UI_LAYOUT=1 tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`，暫時的 HOME、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`）：

1. 用 `NFVIEW_UI_SCRIPT` 點頂端列的「按照語言瀏覽」（座標取 `[ui] layout bar` 行）。2 秒內出現 49 張卡片的格狀清單，標題旁 2 個按鈕。`[fake] languages page get` 只有 1 行。
2. 點語言按鈕（座標取 `[ui] layout lang` 行）：`open=language`，`items=` 有 12 個矩形，log 沒有 `[fake] languages falcor`。
3. 點第 2 項：2 秒內卡片換成 18 張，log 有 1 行 `[fake] languages falcor genre=<第 2 項的 id> from=0`。
4. 點種類按鈕，選「字幕」：2 秒內卡片換成 49 張。往下捲 2 次：97、130 張，之後再捲沒有新的請求。
5. 點 1 張卡片、按 `Enter`：開詳細頁。`Esc` 回到這一頁。在這一頁按 `Esc`：log `page=languages esc stay`。

單元測試：`netflix_lang.rs`（頁面的解析、`path`、結尾判斷、選單與選項、舊回應丟掉、欄數改變保留焦點）、`catalog.rs`（`languages_page_reads_the_page_then_one_falcor_request_for_each_pick`：1 次 GET、開頁 0 次 Falcor、選項的 `path`、log 沒有名稱與 id）、`browse_nav.rs`（拿掉頁面檔）。

截圖在 `docs/design/UX-NAV-LANG/`，只有假資料。
