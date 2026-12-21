# UX-DETAIL-COLLECTION：詳細頁的選集區塊、演員的「更多」與「關於」區塊

需求：REQ-UX-080（「更多」與「關於《片名》」）、REQ-UX-081（「《系列名》選集」）、REQ-UX-070（載入畫面）。issue #419（第 1 段）、#422（第 2 段）。

來源：

- 使用者的電影詳細頁截圖（`wt/lead-build/USER-DETAIL-MOVIE.md`、`detail-movie-1219.png`）：右欄是 `演員：甲, 乙, 丙, 更多`。選集的標題左邊有 1 個圖示。
- 網頁版紀錄：`docs/qa/NF-OBS-1219.md` 第 40 項（選集）、第 41 項（更多）。請求的先後：`docs/qa/NF-OBS-DM138.md` 第 3 項。
- lead 決定 139：本任務分 2 段。第 1 段是畫面與假資料。第 2 段是 Netflix 的選集資料（`DetailModal` 的 `titleGroupMemberships[]` 與 `PreviewModalVideoTitleGroup`）。

本任務不做：

- 鍵盤移到選集的卡片。和「類似影片」相同，只有滑鼠點選（UX-DETAIL-SIMILAR 第 5 節）。
- 「關於」區塊中演員以外的項目（REQ-UX-080 [待觀察]）。
- 加入清單的「+」（UX-MYLIST-NF）。

數值都在 `src/theme.rs`：卡片沿用 `theme::similar`，本任務新增 `theme::collection` 與 `theme::about`（REQ-STY-001）。單位是邏輯像素。

## 1. 區塊順序

詳細頁由上往下（REQ-UX-081）：

1. 背景圖區、資訊區（左欄與右欄）。
2. 集清單（影集）。電影沒有。
3. 「預告及更多資訊」（有預告時）。
4. 「《系列名》選集」（只有電影，有資料時）。
5. 「類似影片」（有資料時）。
6. 「關於《片名》」（有演員時）。最後 1 個區塊。

- 沒有資料的區塊不畫，不留空位，下一個區塊往上移。
- 每個區塊回傳自己的高，加進 `PageFit::tail`（UX-DETAIL-EPROWS 4.3）。所有區塊在同一個捲動範圍。

## 2. 右欄的「更多」（REQ-UX-080）

```
演員：甲, 乙, 丙, 更多          ← 15px。標籤灰 160，名字白，「更多」白色斜體
類型：…
電影性質：…
```

| 項目 | 值 |
|---|---|
| 列出的演員 | 前 3 位（`CAST_SHOWN`），照資料的順序 |
| 「更多」 | 演員多於 3 位才有。接在第 3 位後面，中間是「, 」。3 位以下沒有 |
| 字 | 15px（`FONT_RIGHT`），白，斜體 |
| 滑鼠停在「更多」上 | 加底線（粗 1，白），游標變手形 |
| 鍵盤焦點 | 「更多」外面 1 圈白框（粗 2，`ACCENT`），離字 3（`MORE_RING_PAD`），圓角 2 |
| 換行 | 右欄每項最多 2 行（不變）。「更多」可以換到第 2 行，和網頁版相同 |

### 2.1 點「更多」

| 動作 | 結果 |
|---|---|
| 點「更多」 | 同一頁平滑捲動到「關於」區塊。焦點移到「更多」 |
| 焦點在「更多」按 `Enter` | 和點選相同 |

- 不開新頁，不展開右欄，不送請求。
- 捲動的目標：「關於」區塊的頂端停在可見範圍的頂端。捲動的單位是 1 列（136），所以頂端停在可見範圍頂端以下 0～135 的位置。
- 目標最多到最後 1 格（頁面底）。不在頁面底加空白。「關於」是最後 1 個區塊，所以捲到頁面底時，區塊整個在可見範圍內。例如 1280×720 時，區塊頂端停在 y 624（可見範圍 92～720）。
- REQ-UX-080 (2)「頂端在可見範圍的上方」照 lead 在 issue #419 的解讀：捲到區塊頂端在可見範圍頂端，夾限在頁面底。網頁版相同（NF-OBS-1219 第 41 項：區塊頂端從 y 3399 捲到 707，沒有到視窗頂端）。
- 動畫和鍵盤捲動相同：0.2 秒（`theme::scroll::STEP`）。
- log：`details more id=<id> top=<列>`。不印片名。

### 2.2 `Tab` 的順序

播放 → 我的清單（服務有時）→ 更多（有時）→ 預告項目（有時）→ 播放。

- `Tab` 移到「更多」時，頁面捲到「更多」看得到（UX-DETAIL-EPROWS 4.4 的規則）。log：`details focus=more`。
- 焦點在「更多」時，`←` `→` 不動。`↑` `↓` 照舊移動集的焦點。

## 3. 「《系列名》選集」區塊（REQ-UX-081）

```
── 32 ──（GAP_TOP）
[圖示] 10 <標題>（22px，白）                         ← 標題列高 32。例如「《系列名》選集」
── 12 ──
┌ 卡片 ┐ 16 ┌ 卡片 ┐ 16 ┌ 卡片 ┐
└──────┘    └──────┘    └──────┘
── 16 ──
┌ 卡片 ┐ 16 ┌ 卡片 ┐ 16 ┌ 卡片 ┐
└──────┘    └──────┘    └──────┘
── 16 ──
┌ 卡片 ┐
└──────┘
```

- 格子、卡片的內容、卡片的高、區塊的高：和「類似影片」相同（UX-DETAIL-SIMILAR 第 1、2 節，`browse_similar::section_height`）。同 1 個畫卡片的程式（`browse_similar::draw_section`）。7 張卡片排成 3、3、1。
- 卡片右上角：影集寫季數或集數文字（例如「共 26 集」），電影寫長度（例如「1 小時 27 分鐘」，REQ-UX-078）。
- 標題：照資料的字串顯示，不另加「《》」或「選集」。Netflix 的資料已經是「《<系列名>》選集」的格式（`titleGroupMemberships[].title`，NF-OBS-TG139 第 1 項）。太長時截斷在區塊寬內。

### 3.1 標題的圖示

中性的「疊起來的卡片」圖示，不用服務的圖示（REQ-UX-050）。

| 項目 | 值 |
|---|---|
| 大小 | 寬 24、高 20（`ICON_W`、`ICON_H`），和標題垂直置中 |
| 形狀 | 前面 1 個外框矩形（寬 20、高 14，左下角對齊圖示的左下角），後面 1 個外框矩形往右上錯開 4 |
| 線 | 粗 1.5，白，圓角 2 |
| 和標題的間距 | 10（`ICON_GAP`） |

### 3.2 範圍與狀態

| 狀態 | 畫面 |
|---|---|
| 電影，有系列，卡片 n ≥ 1 | 標題與 n 張卡片，照資料的順序與數目 |
| 電影，沒有系列或 0 張 | 不畫，不留空位，沒有空的標題 |
| 影集（即使資料有系列） | 不畫 |
| 第 2 段：`PreviewModalVideoTitleGroup` 失敗 | 不畫。詳細頁的其他部分照常。log 1 行 `error page=details collection (<錯誤>)`，不印片名 |
| Disney+ | 不畫（沒有選集資料） |

### 3.3 點卡片

| 動作 | 結果 |
|---|---|
| 滑鼠停在卡片上 | 卡片底色變灰 64，游標變手形 |
| 點卡片的任何位置（圖片、資訊列、簡介） | 直接播放那 1 部，不開詳細頁。馬上顯示載入畫面（REQ-UX-070）。資訊區 [待觀察]，觀察前和點圖片相同 |
| 播放結束、取消或開始失敗 | 回到原本的電影詳細頁，捲動位置與焦點和點之前相同 |
| 讀取那 1 部的資料失敗 | 開那 1 部的詳細頁顯示錯誤（和主打區的「播放」相同，決定 133）。`Esc` 回到原本的電影詳細頁 |

- 做法：原本的詳細頁放進 `details_prev`。「類似影片」開新詳細頁時也這樣做。
- 用直接播放的路徑讀那 1 部片（`load_details` 的 `direct`，DEF-PLAY-OPENS-DETAIL）。資料到了就播放。影集照 REQ-UX-011 選集。
- log：`page=details collection play index=<i> id=<id>`，接著 `play direct load id=<id> kind=<show|movie>`、`play request id=<id> … direct=true`。回來時：`page=details back from play id=<id>`、`page=details resume id=<電影的 id>`。

## 4. 「關於《片名》」區塊（REQ-UX-080）

```
── 32 ──（GAP_TOP）
關於《片名》（24px，白）                             ← 標題列高 35
── 12 ──
演員：甲, 乙, 丙, 丁, 戊, 己, 庚, 辛, 壬, 癸, …      ← 15px，標籤灰 160，名字白。換行，不限行數
```

| 項目 | 值 |
|---|---|
| 上方間距 | 32（`GAP_TOP`） |
| 標題 | 「關於《<片名>》」，24px，白，行高 35（`HEADING_H`）。片名太長時截斷 |
| 標題和內容的間距 | 12（`HEADING_GAP`） |
| 內容 | 「演員：」加全部演員，照資料的順序，用「, 」連接。15px（`FONT_LINE`）。寬是區塊寬，自動換行，不限行數 |
| 區塊的高 | 32 + 35 + 12 + 內容的高 |
| 沒有演員 | 不畫，不留空位 |

- 演員以外的項目（導演、類型、分級等）[待觀察]，觀察前不放。
- 資料用詳細頁已有的演員清單（`DetailsExtra::cast`），不另送請求。

## 5. 頁面的幾何（`PageFit`）

`PageFit` 加 2 個欄位，從內容頂算：

| 欄位 | 意思 |
|---|---|
| `more` | 「更多」的上緣與下緣。沒有「更多」時是空的 |
| `about` | 「關於」區塊的頂端（區塊上方的間距 32 之後，標題列的頂）。沒有區塊時是空的 |

- 點「更多」的捲動目標 = min（`floor(about / 136)`，`max_line`）。內容的高不變。
- `Tab` 到「更多」：`line_showing(more)`。

## 6. 驗證用的 log

設 `NFVIEW_UI_LAYOUT=1` 時，`[ui] layout details` 行加下列項目（不印片名、系列名與演員名）：

```
more=<x,y,w,h>:<focus|hover|->   沒有「更多」時 more=-
collection=<n>:<欄>x<列> card=<寬>x<高> top=<y> corners=<每張：kind、len 或 ->   沒有區塊時 collection=-
similar=…（不變）
about=<x,y,w,h>:cast=<人數>      沒有區塊時 about=-
```

## 7. 資料

### 7.1 `DetailsExtra`

| 欄位 | 意思 |
|---|---|
| `cast` | 現有。全部演員，照服務的順序 |

- 第 2 段把選集從 `DetailsExtra` 移到 `DetailModal`（見 7.3）。`DetailsExtra` 沒有 `collection` 欄位。原因：播完主片回到詳細頁時，程式重讀詳細資料，`DetailsExtra` 會被換掉。選集要留著，也不重送請求（PR #421 review B1）。

### 7.2 假資料

`tests/fixtures/browse/titles-ux-collection.json`（由 `gen-ux-collection.py` 產生）。片名、系列名、演員名都是虛構的。在搜尋頁輸入 `選集測試` 可以找到。

| id | 種類 | 用途 |
|---|---|---|
| 89801 | 電影「選集測試電影」 | 13 位演員。系列「選集測試系列」7 部（89811～89817，影集與電影混合）。3 部類似影片（89812、89814、89816）。用來測 (1)、(2)、REQ-UX-081 (1)、(2)、(4) |
| 89802 | 電影「選集測試三人」 | 3 位演員，不屬於任何系列。用來測 REQ-UX-080 (3)、REQ-UX-081 (3) |
| 89803 | 影集「選集測試影集」（1 季 2 集） | 有系列資料（7 部），不顯示選集區塊。REQ-UX-081 (3) |
| 89811～89817 | 系列的作品 | 影集寫「共 26 集」「2 季」等，電影有長度。都可以播放（假目錄播公開測試內容） |

假資料的鍵：`"collection": {"name": "<系列名>", "members": [<id>, …]}`。成員的 id 必須在假目錄中，否則載入失敗。

- 第 2 段起，假目錄和 Netflix 相同：卡片由 `detail_more` 給（`DetailModal::collection`），只給電影。每次給卡片，stderr 印 1 行 `[fake] titlegroup id=<id> n=<數目>`，代替 `PreviewModalVideoTitleGroup`。
- 讓這個請求失敗：`--fake-fail titlegroup:<from_s>:<to_s>`。預告與類似影片照常。
- 假資料的 `name` 照原樣當標題，所以 89801 的標題是「選集測試系列」，沒有「《》選集」。

### 7.3 第 2 段：Netflix 的選集（issue #422，lead 決定 139）

| 欄位（`catalog::DetailModal`） | 意思 |
|---|---|
| `title_group` | `Option<TitleGroup>`：`name`（`titleGroupMemberships[0].title`）、`ids`（`siblings[].videoId`，字串，照原順序）。只有電影、第 1 個 membership 的 `kind` 是 `TITLE`、`title` 不是空的、`siblings` 不是空的時才有 |
| `collection` | `Option<Result<Collection, CatalogError>>`。None：沒有送 `PreviewModalVideoTitleGroup`。`Ok`：`name` 是 `title_group.name`，`cards` 來自回應的 `data.entities[]`。`Err`：請求失敗 |

- 送的時機：`Catalog::detail_more` 的同 1 個背景工作。順序是 `DetailModal`、`VideoDetailsModalSimilars`（有類似影片時）、`PreviewModalVideoTitleGroup`（有 `title_group` 時）。每次開詳細頁最多各 1 次。
- 請求：`Catalog::persisted` 與 `gql_headers`，和 `VideoDetailsModalSimilars` 相同。內容見 `docs/catalog/api.md` 2.13 節。
- 卡片：和「類似影片」同 1 個解析（`parse_entities`、`title_facts`）。照回應的順序與數目。`__typename` 不是 `Show` 或 `Movie`、沒有 `videoId` 的項目不列。
- 存放：`DetailModal` 放在 `DetailsState.modal`，和 `DetailsState.trailer_id` 相同，重讀詳細資料不覆寫。畫面用 `browse_details::collection(&DetailsState)` 讀。
- 沒有圖片的卡片：用首頁或搜尋結果中同一部片的圖片（`Model::collection_done`，和類似影片相同）。
- 影集、不屬於系列的電影、Disney+：`collection` 是 None，不畫區塊。
- log：
  - `[catalog] titlegroup n=<數目> keys=<entities[0] 的鍵名，排序>`：每次收到回應印 1 行。只印鍵名與數目。
  - `page=details collection ready count=<數目>`：收到卡片。
  - `error page=details collection (<錯誤>)`：請求失敗。錯誤只有請求名稱與 HTTP 狀態碼。
