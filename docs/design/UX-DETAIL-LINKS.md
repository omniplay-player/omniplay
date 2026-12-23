# UX-DETAIL-LINKS：詳細頁的人名、類型與節目性質連結

需求：REQ-UX-087（連結）、REQ-UX-080（「關於《片名》」區塊的項目）、REQ-UX-060 (1)（類型頁的請求）、REQ-UX-004、REQ-BRW-020（卡片操作）、REQ-UX-065（手形游標）、REQ-UX-009（不播預告）。issue #528。

來源：

- 網頁版紀錄：`docs/qa/NF-OBS-LINKS.md` L 節（連結、請求、返回）與 N 節（節目、電影頁的請求）。
- lead 決定 163 第 2 點與補充（`handoff/KICKOFF-lead.md`）：資料來自 `DetailModal`；類型頁的 `categoryId` 先送 `GetGenreUnifiedEntityId` 取得，依 `genreId` 快取，不自己組字串。

本任務不做：

- Disney+ 的連結。名稱照現狀顯示成文字（決定 163 第 5 點）。`Source::person`、`Source::genre` 預設回「不支援」。
- 頂端列的「節目」「電影」（UX-NAV-GENRE）。類型頁寫成可以用 `categoryId` 開的獨立頁面，之後共用。
- 人物頁的預告自動播放（REQ-UX-009）。
- 類型頁的主打區（REQ-UX-087 (2) **[待觀察]**）。
- 人物頁的滑鼠停留展開卡片。人物頁的卡片和搜尋結果的卡片相同：點選或 `Enter` 開詳細頁，不展開。類型頁是首頁的畫面，卡片操作和首頁相同。

數值都在 `src/theme.rs` 的 `theme::about`（關於區塊的行距）與 `theme::person`（人物頁）。單位是邏輯像素。

## 1. 連結的樣式

| 項目 | 值 |
|---|---|
| 範圍 | 右欄的演員（前 3 位）、類型、節目性質（電影是電影性質）。「關於」區塊的導演、編劇、演員、類型、節目性質 |
| 文字 | 和現在相同：標籤灰 160，名稱白，名稱之間「, 」。連結不改顏色，不加底線 |
| 滑鼠停在名稱上 | 名稱底下畫 1 px 白線（和「更多」相同）。游標是手形（egui 的點擊測試，`App::cursor`） |
| 鍵盤焦點 | 名稱外面 1 圈白框（粗 2），離字 3（`FOCUS_GAP`），圓角 2（`MORE_RING_RADIUS`），和「更多」相同 |
| 換行 | 右欄每項最多 2 行（不變）。名稱換行時，每一行各有 1 個點擊範圍，焦點框用整個名稱的外框 |
| 沒有編號的名稱 | 只是文字，不是連結（Disney+，或 `DetailModal` 缺 `personId`、`genreId`、`id`） |
| 被行數上限切掉的名稱 | 看不到，也不能點，不在 `Tab` 的順序中停留（`link_rects` 是 `(0, 0)`） |

連結的順序（`page_links`，鍵盤焦點與 `link_rects` 的索引）：右欄的演員（前 3 位）、類型、節目性質；然後「關於」區塊的導演、編劇、演員（全部）、類型、節目性質。

### 1.1 節目性質的顯示條件

`moodTags[]` 有 9 個，網頁版右欄只顯示 1 個（NF-OBS-LINKS L1）。條件 **[不確定]**。現在的做法不變（DEF-DETAIL-RIGHTCOL-NF）：只列 `isDisplayable` 是 true 的項目，順序照回應。「關於」區塊列同一份。`[catalog] detailmodal right` 的 `moods=` 與 `displayable=` 兩個數字，讓 qa 對照網頁版。

## 2. 「關於《片名》」區塊（REQ-UX-080）

由上到下：標題，然後下面的行。沒有名稱的行不畫。

| 行 | 標籤 | 內容 |
|---|---|---|
| 1 | 導演 | 只有電影 |
| 2 | 編劇 | 只有電影 |
| 3 | 演員 | 全部演員（和現在相同） |
| 4 | 類型 | 全部 |
| 5 | 節目性質（影集）、電影性質（電影） | 同右欄的清單 |

- 行距 10（`theme::about::LINE_GAP`）。字、標籤色與換行和原本的「演員：」行相同（15px，標籤灰 160）。
- 有任何 1 行就畫這個區塊；1 行都沒有時整個區塊不畫（和原本沒有演員時相同）。
- layout 行：`about=<矩形>:cast=<人數>`（不變）、`about_lines=<標籤>:<名稱數>,...`、`links_about=...`。

## 3. 人物頁（REQ-UX-087 (1)）

```
── 16 ──（HEAD_TOP）
人名（28px，白）                               ← 標題列高 44（HEAD_H），左邊 32
── 8 ──（HEAD_GAP）
┌ 卡片 ┐ 12 ┌ 卡片 ┐ 12 ┌ 卡片 ┐ …            ← 和搜尋結果相同的卡片，240x135，行高 159
└──────┘    └──────┘    └──────┘
```

| 項目 | 值 |
|---|---|
| 版面 | 頂端列下面。標題是人名；卡片排成格狀，欄數 `(寬 - 64 + 12) / 252`，至少 1 |
| 卡片 | 照回應的順序與數目，沒有重複的片子。點選或 `Enter` 開那部片的詳細頁，蓋在這一頁上 |
| 鍵盤 | `←` `→` 前後 1 張。`↑` `↓` 上下 1 列（同欄，不足時停在原地）。焦點的那一列整列在畫面內。滾輪 1 格移 1 列 |
| 沒有片子 | 標題下面寫「沒有內容」 |
| 載入更多 | 沒有。捲到底卡片數不變（NF-OBS-LINKS L2） |
| 預告 | 不播（REQ-UX-009） |
| 返回 | `Esc` 或返回鍵：回到點連結的那個詳細頁 |

資料：Netflix 是 Falcor `POST /nq/website/memberapi/release/pathEvaluator`，`path` 有 2 個，和網頁版相同：
`["person",<id>,["id","listId","name","requestId","trackIds"]]` 與 `["person",<id>,{"from":0,"to":48},["availability","episodeCount","inRemindMeList","itemSummary","queue","summary"]]`。回應 `jsonGraph.person.<id>` 的 `name` 是標題；`0` 到 `48` 是指向 `videos` 的參照，取參照的片子 id。片名與海報從同一份回應取（決定 74：只用網頁版的請求）：`jsonGraph.videos.<id>.itemSummary` 的 `title`、`type`、`boxArt.url` **[不確定]**（kodi 參考實作的欄位，網頁版回應沒有逐欄觀察）。回應缺其中任何一個欄位的片子，才用既有的 Falcor `videos` 請求補（只送缺的 id，1 次）。log：`person itemSummary titles=<n> missing=<n>`。

## 4. 類型頁（REQ-UX-087 (2)）

類型頁是首頁的畫面：多排、同樣的排、卡片、停留展開、焦點與整頁捲動（REQ-UX-004、REQ-BRW-020、REQ-BRW-011）。它是頁面堆疊中的 1 個 `Home` 項目，用自己的畫面狀態（`NavPage::Genre`），開它之前的畫面（首頁或頂端列的頁面）收在 `NavState`。沒有主打區。

- 版面：只有頂端列，沒有首頁的服務列（服務名稱、設定檔切換、移除服務）。頂端列下方第 1 行是頁面標題：類型或節目性質的名稱，28 pt，白字，靠左（和人物頁的標題同字級）。名稱取自詳細頁已讀的 `genreTags`／`moodTags`，點連結時記下，開頁後只用在標題，不寫進 log。人物頁也沒有服務列，標題是人名。
- 排：照回應的順序與數目。每排只列回應給的片子（`length` 是片子數，不向右載入更多）。
- 往下捲到最後 1 排進入畫面時，送 1 次 `FetchMoreSections`，新的排接在下面。一次只有 1 個請求。回應的 `hasNextPage` 是 false 後不再送（節目性質頁內容少，沒有第 2 個請求，和網頁版相同）。載入失敗：保留現有的排，不再送，log 1 行。
- 節目性質（`moodTags`）的連結和類型相同：都是 `/browse/genre/<id>`。log 的 `kind` 分 `genre` 與 `mood`，其他相同。
- 頂端列沒有項目被選取。點頂端列的項目，先關掉這一頁（及其下的詳細頁）再開那一頁。

請求（網頁版的 3 種，NF-OBS-LINKS L2、N 節；決定 163 補充）：

1. `GetGenreUnifiedEntityId`（`9a0eeda9-0276-4bf5-8325-104e2294fa33`），變數 `genreIds`。從回應取 `categoryId`；依 `genreId` 快取到換設定檔。
2. `GetBrowsePage`（`45fea3f2-7662-4ecc-ad63-df2167acba79`），變數 `categoryId`（字串）、`pageSize` 40、`sectionCount` 8、`sectionsAfterCursor` null。
3. `FetchMoreSections`（`23353d4c-804d-4494-8461-d534c2761004`），變數 `pageId`、`sectionsAfterCursor`、`sectionCount`、`pageSize`、`carouselPageSize`（首頁已有的請求）。

**[不確定]**（qa 實測時補記，程式照這些假設寫，`catalog_pinot.rs` 的段落註解有同一份）：

- `GetGenreUnifiedEntityId` 的回應：`data` 底下有字串欄位 `categoryId`（取文件順序的第 1 個）。`genreIds` 是數字的陣列。
- `GetBrowsePage` 的回應：`data.page`（或 `data.pinotBrowsePage`）有 `id` 與 `sections`，格式和 `FetchMoreSections` 的 `data.page` 相同。
- `GetBrowsePage` 的變數：`FetchMoreSections` 的常數（圖片參數等）加 `categoryId`、`sectionCount`、`carouselPageSize`、null 的 `sectionsAfterCursor`，沒有 `pageId`。

## 5. 頁面堆疊與返回（REQ-UX-087 (4)）

```
首頁 ─ 詳細頁 A ─ 人物頁（或類型頁）─ 詳細頁 B ─ …
```

- 開頁：點連結（或焦點在連結按 `Enter`）時送請求，**這時詳細頁 A 留在畫面上**。回應成功才開新頁；A 收進 `details_prev`，連同捲動位置、焦點與各區塊的狀態（`details_resume` 照舊重送還在載入的部分）。失敗：留在 A，log 1 行（`error page=person (<錯誤>)`，沒有名稱與編號）。
- 連點：新的點擊取代前一個請求，前一個的回應丟掉。回應回來時詳細頁已不是那一頁（按 `Esc`、換了頁）：丟掉，log 1 行。
- 返回：人物頁或類型頁按 `Esc` 或返回鍵，回到 A，捲動位置與鍵盤焦點和離開時相同。再按 `Esc` 回到選片畫面。
- 從人物頁或類型頁點卡片開詳細頁 B，按 `Esc` 回到這一頁（它的位置和焦點不變）。
- 設定檔切換、服務移除或加入：關掉全部連結頁（`close_links`）。
- log：`details link kind=<person|genre|mood> index=<i>`（點選時）、`page=person open items=<n>`、`page=genre open rows=<n>`、`page=genre more`、`page=genre more ready rows=<n> total=<n>`、`page=<頁> back`。沒有名稱、類型名稱與編號。
- `NFVIEW_UI_LAYOUT=1`：點連結時印 1 行 `[ui] detail link kind=<person|genre|mood> id=<數字 id>`（REQ-UX-087 驗收）。另有 `[ui] layout person ...`、詳細頁 layout 行的 `links_right=`、`links_about=`（每個連結：`<區>:<種類>:<id>@<矩形>:<焦點狀態>`）。

類型頁的卡片同理：`GetBrowsePage` 與 `FetchMoreSections` 回應的 `unifiedEntity` 有 `title` 與 `boxart.url` 時（欄位名稱 **[不確定]**，其他請求的 `Movie`／`Show` 有這 2 個鍵）直接用。缺 `title` 或 `boxart.url` 的片子，才用既有的 `videos` 請求補。log：`cards from answer, missing=<n>`。

## 6. 鍵盤（REQ-UX-087 (5)）

- `Tab` 的順序：播放、我的清單、右欄的演員連結、更多、右欄的類型與節目性質連結、季清單、預告項目、選集卡片、類似影片卡片、「關於」區塊的連結、回到播放。沒有連結的頁面和原本相同。
- 焦點在連結：`Enter` 開它的頁。`←` `→` 移到前後 1 個連結（頭尾停住）。`↑` `↓` 照舊移動集的焦點。
- 移到連結時，頁面捲到連結整個看得到（UX-DETAIL-EPROWS 4.4 的規則）。log：`details focus=link index=<i>`。

## 7. 假資料與驗證

`tests/fixtures/browse/gen-ux-links.py` 產生（說明在檔頭）：

- `titles-ux-links.json`：90101（電影，13 位演員、1 位導演、1 位編劇、3 個類型、2 個節目性質）、90102（影集）、90103（名稱沒有編號）、90111 到 90118（頁面列的片子）。名稱可以是字串（文字）或 `{"name", "id"}`（連結）。
- `person-<id>.json`：`{"name", "items": [片子 id]}`。
- `genre-<id>.json`：`{"rows": [...], "more": [{"rows": [...]}, ...]}`；`more` 的每一項是 1 次 `FetchMoreSections` 的回應。
- 注入失敗：`config.json` 的 `fail` 用 `person`、`genre` 當 `op`。

驗證（`tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`，`NFVIEW_UI_LAYOUT=1`，暫時的 HOME、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`）：搜尋「連結測試」開 90101，從 `[ui] layout details` 行的 `links_right=`、`links_about=` 取座標，用 `tap=` 點。單元測試在 `browse_links.rs` 與 `browse_details.rs`。
