# R-UXNAV 研究：頂端列的頁面、卡片圖、通知、看過的預告

- issue：#246。需求：`docs/requirements/ux-flow.md` REQ-UX-060～064。範圍：lead 決定 94 第 3 點、決定 96（`handoff/KICKOFF-lead.md`）。使用者需求：`handoff/USER-UX-WEB.md`。
- 前一份研究：`docs/ux-flow/research.md`（R-UXDATA）。本文件沿用它的用詞與做法。
- 本研究沒有對 Netflix 或 Disney+ 送請求，沒有播放，沒有開瀏覽器，沒有讀 `~/.config/omniplay/`。
- 本研究沒有讀網頁用戶端的 JS。取得這些 JS 要對服務的主機送請求，不符合 issue 的限制。所以「網頁程式碼的位置」只能引用 qa 觀察紀錄。

## 來源與用詞

| 代號 | 意思 |
|---|---|
| obs | qa 觀察紀錄 `docs/qa/R-UXDATA-obs.md`。行號是這個檔的行號 |
| 程式碼 | 本分支的 omniplay 程式碼，基底 0b54cc7。行號是這個 commit 的行號 |
| 附加元件 | 開源專案 https://github.com/CastagnaIT/plugin.video.netflix ，commit 7accc24（2025-08-24）。路徑省略 `resources/lib/` |
| SG | Kodi 附加元件 `slyguy.disney.plus` 0.20.34，和 `docs/disney/research.md` 0.1 節同一個 zip 檔。路徑省略 `slyguy.disney.plus/resources/lib/` |
| Falcor 請求 | omniplay 送到 memberapi `pathEvaluator` 的請求（`src/catalog.rs:796-830`） |
| GraphQL 請求 | POST `/graphql`，用 persisted query 的 id 與版本（`src/catalog_gql.rs:99-115`） |
| pinot | 網頁用戶端首頁的 GraphQL 資料格式。型別名稱以 `Pinot` 開頭（obs 第 89-96 行） |
| O-n | 第 7 節觀察清單的項目 |
| 角標 | 服務加在內容圖片上的服務標誌，例如服務自製內容左上角的標誌 |
| 片名圖 | 片子自己的片名字樣圖，背景透明 |

## 總表

| # | 項目 | 結論 | 開頁時新增的請求 |
|---|---|---|---|
| 1 | 5 個頁面 | 有條件可行（各頁不同，見下一張表） | 每頁 1 個，捲動時每批 1 個 |
| 2 | 16:9 卡片圖與片名圖 | 有條件可行 | 0 個（加在同一個請求） |
| 3 | 通知 | 有條件可行 | 0 或 1 個 **[不確定]** |
| 4 | 看過的預告 | 有條件可行 **[不確定]** | 0 個（推定和我的頁面同一個請求） |
| 5 | Disney+ | 節目、電影有條件可行。我的頁面只有清單部分。其他只有 Netflix | 每頁 2 個 |

第 1 項各頁的結論：

| 頁面 | Netflix | Disney+ | 條件 |
|---|---|---|---|
| 節目 | 有條件可行 | 有條件可行 | Netflix：O-1、O-6 找到網頁用戶端的請求。Disney+：和首頁同一組端點（研究 T1） |
| 電影 | 有條件可行 | 有條件可行 | 同上（O-2） |
| 最新熱門 | 有條件可行 | 只有 Netflix | O-3 |
| 我的頁面 | 有條件可行 | 有條件可行（只有清單） | O-4。清單排可以先用首頁的 `queue` 排 |
| 按照語言瀏覽 | 有條件可行 **[不確定]** | 只有 Netflix | O-5。沒有任何現有來源 |

- Netflix 的條件只看做法 A（第 0 節）與 O-n。如果 O-n 找不到網頁用戶端的請求，這一頁判定不可行，頂端列不顯示這一項（REQ-UX-060）。
- 各頁的操作推定和首頁相同，都標 **[待觀察]**，交 UX-OBS-1（第 7 節 O-11）。

## 0. 共通：網頁用戶端怎麼取得頁面

### 網頁用戶端的首頁

- 首頁的前 8 個區塊在 `GET /browse` 的 HTML 裡，是內嵌的 GraphQL 快取。根欄位是 `pinotBrowsePage(...)`（obs 第 88-89 行）。
- 其他排由 POST `/graphql` `FetchMoreSections` 載入。變數有 `pageId`、`sectionsAfterCursor`、`sectionCount`、`pageSize`、`carouselPageSize` 與許多 `imageParamsFor*`（obs 第 92-93 行）。
- 每排是 `PinotCarouselSection`，排名稱是 `displayString`（obs 第 91 行）。
- obs 沒有記錄 `FetchMoreSections` 的 persisted query id 與版本，也沒有記錄 `pageId` 的值。

### omniplay 的首頁

- omniplay 用 Falcor `loco` 取得首頁，1 個請求（`src/catalog.rs:454-500`）。
- obs 的請求清單沒有 Falcor `loco`。網頁用戶端只有播放時送 Falcor（obs 第 109-115 行）。
- 所以新頁面用做法 A。附加元件的 Falcor 路徑只當參考資料。

### 做法 A：照網頁用戶端用 pinot

- 每頁用網頁用戶端開這一頁時送的 GraphQL 請求。換頁與捲動用 `FetchMoreSections`，`pageId` 換成這一頁的值。
- 優點：符合「只用網頁用戶端本身送的請求」。
- 缺點：要新寫 pinot 的解析器。persisted query 的 id 是網頁 UI 的常數，改版時會失效（`src/catalog_gql.rs:13-18`）。
- 條件：O-1 到 O-6 記下 operation 名稱、id、版本、變數名稱與 `pageId` 的格式。

### 參考資料：附加元件的 Falcor 路徑（不建議）

- 附加元件用 Falcor 取得類型頁與「最新熱門」（第 1.1、1.3 節）。回應的格式和首頁的 `loco` 相同（附加元件 `services/nfsession/directorybuilder/dir_path_requests.py:67`、`:85` 都回傳 `LoCo` 類別）。
- obs 沒有看到網頁用戶端送這些路徑。所以這些路徑不符合界線（lead 決定 94 第 3 點、決定 74），不建議。
- 本文件的 Falcor 參考路徑都屬於這一類：`genres/<id>/rw`、`genres/<id>/subgenres`、`lolomoByCategory`、`mylist`、`storyArt`、`artWorkByType LOGO_BRANDED_HORIZONTAL`。它們只說明服務有這些資料，不當作實作的來源。

### 建議

1. 先做 O-1 到 O-6。
2. 用做法 A。
3. 如果 O-n 找不到網頁用戶端的請求，這一項判定不可行，畫面不顯示（REQ-UX-060）。

### 和 `Source` 的關係

- `Source` 只有 `home`，沒有其他頁面（`src/service.rs:193-212`）。
- 要加 1 個方法，例如 `page(kind, rows, per_row) -> Res<Home>`。`kind` 是 5 頁之一。預設實作回傳 `Unsupported`。畫面收到 `Unsupported` 時不顯示這一項（REQ-UX-060）。
- `row_op` 收到 `StaleRow` 時重抓首頁再比對（`src/catalog.rs:546-559`）。新頁面的排要重抓所屬的頁面，不是首頁。所以 `Row` 要記下所屬的頁面。
- 首頁快取 10 分鐘（`src/catalog.rs:26`）。新頁面可以用相同的時間，各頁分開快取。

## 1. 頁面

### 1.1 節目、1.2 電影

**結論：** 有條件可行。條件是 O-1、O-2、O-6 找到網頁用戶端的請求。找不到時不可行。

| 資料 | 做法 A | 參考資料（不建議，第 0 節） | 來源 |
|---|---|---|---|
| 網頁的網址 | `/browse/genre/<類型 id>` **[不確定]** | — | O-1 |
| 類型 id | 節目 83，電影 34399 | 同左 | 附加元件 `globals.py:147-163` |
| 頁面的排 | **[不確定]** 開頁的 GraphQL operation | Falcor `["genres",<id>,"rw",{"from":0,"to":48},"componentSummary"]` | 附加元件 `services/nfsession/directorybuilder/dir_path_requests.py:70-84` |
| 排內的片 | `entities.edges[].node` | `["genres",<id>,"rw",<排>,<片>,"reference",<欄位>]` | obs 第 94 行，附加元件同上 |
| 子類型選單 | **[不確定]** | `["genres",<id>,"subgenres",{"from":0,"to":30},["id","name"]]` | 附加元件 `dir_path_requests.py:81-82`、`:266-271` |
| 頁面名稱 | **[不確定]** | `["genres",<id>,"name"]` | 附加元件 `dir_path_requests.py:73` |

- 開頁的請求數：推定是 1 個 GraphQL 請求，捲動時每批再加 1 個 `FetchMoreSections`。**[不確定]**（O-1、O-6）。
- 排的 `context`：附加元件把類型頁的排稱為 `genre`（附加元件 `globals.py:148`、`services/nfsession/directorybuilder/dir_builder_items.py:203-205`）。這是 Falcor 的值，只當參考。pinot 的排用 `sectionTreatment` 與 `loggingData` 區分（obs 第 91 行）。**[不確定]** 實際的值（O-1）。
- `Source` 重用：不能直接重用 `fetch_home`，因為它解析 Falcor。要新寫 pinot 解析器。`row_op` 要改成重抓所屬的頁面（第 0 節）。
- 子類型選單（網頁版頁首的類型下拉選單）不在 REQ-UX-060。建議另開需求，不放在 UX-NAV。

操作（決定 96）：

- 滑鼠：推定和首頁相同。點卡片、排的箭頭、停留展開卡片（REQ-UX-003、004）。**[待觀察]**
- 鍵盤：推定和首頁相同。方向鍵移動焦點，`Enter` 開啟，`Esc` 關閉詳細頁（REQ-UX-002、010）。**[待觀察]** `Esc` 在這一頁是否回到首頁。
- 捲動：排內用箭頭或水平捲動，頁面用滾輪往下捲。往下捲時載入更多排（obs 第 92 行是首頁的例子）。**[待觀察]**
- 選單：頁首有類型下拉選單。**[待觀察]** 開啟方式、選項數、選後換整頁或只換排。
- 以上交 UX-OBS-1（O-11）。

### 1.3 最新熱門

**結論：** 有條件可行。條件是 O-3 找到網頁用戶端的請求。找不到時不可行。

| 資料 | 做法 A | 參考資料（不建議，第 0 節） | 來源 |
|---|---|---|---|
| 網頁的網址 | `/latest` **[不確定]** | — | O-3 |
| 頁面的排 | **[不確定]** | Falcor `["lolomoByCategory","comingSoon",{"from":0,"to":10},"componentSummary"]` | 附加元件 `globals.py:80-81`、`services/nfsession/directorybuilder/dir_path_requests.py:307-322` |
| 排內的片 | 同第 1.1 節 | `["lolomoByCategory","comingSoon",<排>,<片>,"reference",<欄位>]` | 同上 |

- 開頁的請求數：推定是 1 個，捲動時每批 1 個。**[不確定]**（O-3）。
- 排的 `context`：附加元件只確認 Falcor 的 `mostWatched`（排行排，附加元件 `dir_builder_items.py:390`），只當參考。附加元件每次重抓這一排，不用快取。omniplay 也建議排行排不快取，或用較短的時間。**[不確定]** pinot 的排怎麼區分（O-3）。
- 網頁版這一頁有「即將上線」的片。這些片還不能播放，詳細頁的播放鍵要停用。**[不確定]** 判斷用的欄位（O-3）。
- `Source` 重用：同第 1.1 節。

操作（決定 96）：

- 滑鼠、鍵盤、排內捲動：推定和第 1.1 節相同。**[待觀察]**
- 頁面捲動：**[待觀察]** 往下捲時是否載入更多排。
- 選單：**[待觀察]** 頁首有沒有分頁或篩選。「即將上線」的片可能有「提醒我」按鈕，它會改帳號資料，lead 決定前不做。
- 以上交 UX-OBS-1（O-11）。

### 1.4 我的頁面

**結論：** 有條件可行。我的清單排可以先做。看過的預告排見第 4 節。

| 資料 | 請求 | 欄位 | 來源 |
|---|---|---|---|
| 頁面本身 | **[不確定]** | **[不確定]** | O-4 |
| 我的清單排 | Falcor 首頁 `loco` | `context` 是 `queue` 的排 | `docs/ux-flow/research.md` 第 5 節，`src/catalog.rs:454-500` |
| 我的清單（全部，參考資料，不建議） | Falcor `["mylist","az",<範圍>,...]` | 片的欄位 | 附加元件 `globals.py:70-76`、`dir_path_requests.py:161-190`。網頁用戶端沒有送過（第 0 節） |
| 看過的預告排 | **[不確定]** | **[不確定]** | 第 4 節，O-4 |

- 附加元件沒有「我的頁面」。這一頁可能是網頁版較新的頁面。**[不確定]** 網址與請求（O-4）。
- 開頁的請求數：清單排用首頁的 `queue` 排時，0 個（omniplay 現有的首頁請求）。其他排推定是 1 個 GraphQL 請求。**[不確定]**（O-4）。
- 排的 `context`：清單排是 `queue`（現有首頁）。看過的預告排見第 4 節。其他排 **[不確定]**（O-4）。
- `Source` 重用：清單排直接用 `home` 的結果。其他排要等 O-4。
- 網頁版的頁面可能有「通知」與「按讚的片」等區塊。REQ-UX-060 只要求多排的頁面。其他區塊等 O-4 的結果再由 sa 決定。

操作（決定 96）：

- 滑鼠、鍵盤、排內捲動：推定和第 1.1 節相同。**[待觀察]**
- 頁面捲動：**[待觀察]** 區塊數少時是否不能捲動。
- 選單：**[待觀察]** 頁面有沒有子分頁，例如清單、通知、按讚的片。
- 看過的預告排：點卡片開詳細頁，不播預告（REQ-UX-009）。**[待觀察]** 滑鼠停留時網頁版是否展開卡片並播預告。omniplay 只展開，不播。
- 以上交 UX-OBS-1（O-11）。

### 1.5 按照語言瀏覽

**結論：** 有條件可行 **[不確定]**。程式碼、obs、附加元件都沒有這一頁的來源。

- 網頁版這一頁有 3 個選擇：原音、配音或字幕，語言，排序。**[不確定]** 每個選擇改變時送哪個請求（O-5）。
- 頁面的內容是 1 個大格狀清單，不是多排。REQ-UX-060 寫「頁面由服務的資料組成多排」。如果 O-5 確認是格狀清單，sa 要改這條 REQ。
- 開頁的請求數：**[不確定]**。推定是開頁 1 個，每次改選擇 1 個。
- 排的 `context`：如果 O-5 確認是 1 個格狀清單，不適用。如果是多排，**[不確定]**（O-5）。
- `Source` 重用：不能直接重用。要新增「語言清單」與「依語言取片」2 個功能。
- 建議最後做。如果 O-5 找不到網頁用戶端的請求，判定不可行，這一項不顯示（REQ-UX-060）。

操作（決定 96）：

- 選單：3 個下拉選單（原音、配音或字幕，語言，排序）。**[待觀察]** 開啟與關閉方式、鍵盤能不能操作、選後是否馬上更新。
- 滑鼠：點卡片開詳細頁。**[待觀察]** 停留時是否展開卡片。
- 鍵盤：**[待觀察]** 格狀清單內方向鍵的移動方式（上下左右），`Esc` 的行為。
- 捲動：**[待觀察]** 頁面往下捲時是否載入更多片。
- 以上交 UX-OBS-1（O-11）。

## 2. 圖片

**結論：** 有條件可行。欄位都在現有的請求裡可以加上，不加請求。角標與圖上的片名字樣要等 O-7、O-8、O-9。

### 2.1 Netflix 的 Falcor 圖片欄位

| 欄位 | 尺寸參數 | 比例 | 用途 | omniplay 現況 | 來源 |
|---|---|---|---|---|---|
| `boxarts` | `_665x375`、`_1280x720`、`_1920x1080` | 16:9 | 片的代表圖 | 卡片用 `_665x375`，詳細頁用 `_1920x1080` | `src/catalog.rs:34-35`、`:602`、`:1064`，附加元件 `utils/api_paths.py:24-27`、`:39` |
| `boxarts` | `_342x684` | 直向 1:2 | 海報 | 沒有用 | 附加元件 `utils/api_paths.py:24`、`:39` |
| `interestingMoment` | `_665x375`、`_1920x1080` | 16:9 | 劇照 | 集清單用 `_665x375` | `src/catalog.rs:652`、`:671`，附加元件 `utils/api_paths.py:40` |
| `storyArt`（參考資料，不建議） | `_665x375` | 16:9 | 背景圖 | 沒有用 | 附加元件 `utils/api_paths.py:42`。網頁用戶端沒有送過 |
| `artWorkByType` `LOGO_BRANDED_HORIZONTAL`（參考資料，不建議） | `_550x124`，`png` | 約 4.4:1 | 片名圖 | 沒有用 | 附加元件 `utils/api_paths.py:41`。網頁用戶端沒有送過 |

- 路徑的格式：`[<片>,<欄位>,<尺寸>,<格式>]`，例如 `["videos",<id>,"boxarts","_665x375","jpg"]`（`src/catalog.rs:905-916`）。
- 附加元件的註解寫：`LOGO_BRANDED_HORIZONTAL` 和舊的 `bb2OGLogo` 是同一張圖，`storyArt` 和舊的 `BGImages` 是同一張圖（附加元件 `utils/api_paths.py:41-47`）。
- 尺寸參數只有上表的值確認過。其他尺寸 **[不確定]**。
- `storyArt` 與 `LOGO_BRANDED_HORIZONTAL` 不符合界線（lead 決定 94 第 3 點、決定 74），不建議。上表只當參考資料。
- 現有的 `boxarts`、`interestingMoment` 是 omniplay 現有請求的路徑。卡片可以照舊用。
- 請求數：0 個。

### 2.2 Netflix 的 GraphQL 圖片參數

- 網頁用戶端在變數裡指定圖片，變數名稱是 `imageParamsFor<種類>`。`FetchMoreSections` 有許多這種變數，例如 `imageParamsForRankedBoxart`（obs 第 93 行）。
- 每個變數的格式：`artworkType`、`dimension.width`、`dimension.height`、`features`（`src/catalog_gql.rs:57-64`）。
- `features` 有 `fallbackStrategy`（例如 `STILL`）與 `topContentTypeBadge`。搜尋的一般片用 `BOXSHOT` 300×420，`topContentTypeBadge` 是 `false`。遊戲用 `true`（`src/catalog_gql.rs:104-106`）。
- 片的圖片在回應的 `contextualArtwork`（obs 第 95 行）。主打區另有 `contextualArtwork` 與 `promoVideo`（obs 第 90 行）。
- **[不確定]** 首頁卡片用的 `artworkType`、尺寸與 `features`（O-7）。
- **[不確定]** `topContentTypeBadge` 是不是服務自製內容的角標。名稱只說「內容種類的角標」。如果它控制角標，送 `false` 就是沒有角標的版本（O-7）。
- 片名圖：**[不確定]** pinot 的 `artworkType` 名稱（O-7）。

### 2.3 角標與圖上的字樣

| 圖 | 有沒有角標 | 有沒有片名字樣 | 依據 |
|---|---|---|---|
| `boxarts _665x375`（現有卡片） | **[不確定]** 推定服務自製內容有 | **[不確定]** 推定有 | 沒有記錄。O-8 |
| `interestingMoment _665x375`（現有集劇照） | **[不確定]** 推定沒有 | **[不確定]** 推定沒有 | 沒有記錄。O-8 |
| `storyArt`（不建議） | **[不確定]** | **[不確定]** | 本機與 obs 都沒有取得過 |
| `LOGO_BRANDED_HORIZONTAL`（不建議） | **[不確定]** 名稱的 `BRANDED` 可能表示有服務標誌 | 是片名圖 | 本機與 obs 都沒有取得過 |
| pinot `contextualArtwork` | **[不確定]** 受 `features` 影響 | **[不確定]** | O-7 |

重要風險：

- 如果 `boxarts _665x375` 已經含片名字樣，REQ-UX-063 在上面再疊片名圖，同一個片名會出現 2 次。
- 處理方式由 sa 與 lead 在 O-8 之後決定。2 個選項：
  1. 卡片用網頁用戶端請求的、沒有字樣的 16:9 圖（pinot 的 `artworkType`，O-7），再疊片名圖。
  2. 卡片用 `boxarts`，不疊片名圖。片名圖只用在主打區。
- `storyArt` 與 `LOGO_BRANDED_HORIZONTAL` 網頁用戶端沒有送過，omniplay 也沒有送過。它們不符合界線，不建議，也不為了確認而送。

沒有角標的版本：

- Falcor：沒有任何欄位或參數標明「沒有角標」。**[不確定]** 是否存在。
- GraphQL：`features.topContentTypeBadge` 是唯一的候選（O-7）。
- 如果找不到沒有角標的版本，照決定 94 原樣顯示，不裁切，不遮蓋。

### 2.4 Disney+ 的圖片欄位

| 欄位（`visuals.artwork.standard.<名稱>`） | 比例參數 | 用途 | omniplay 現況 | 來源 |
|---|---|---|---|---|
| `tile` | `1.78`、`0.71` 等 | 卡片圖 | 卡片用 `tile` 或 `thumbnail` 的 `1.78`，寬 665 | `src/disney_catalog.rs:58`、`:848`，SG `plugin.py:656`、`:684-687` |
| `thumbnail` | `1.78` | 集劇照 | 集清單用 | `src/disney_catalog.rs:641` |
| `background`、`hero` | `1.78` | 背景圖 | 詳細頁用，寬 1920 | `src/disney_catalog.rs:615` |
| `title_treatment`、`logo` | `2.00`、`1.78`、`3.32` | 片名圖 | 沒有用 | SG `plugin.py:649`、`:679-682`、`:705-707` |
| `visuals.networkAttribution.artwork.brand.logo` | `2.00` | 品牌標誌 | 沒有用 | SG `plugin.py:437-439` |

- 網址：`<主機>/ripcut-delivery/v2/variant/disney/<imageId>/scale?width=<寬>&aspectRatio=<比例>&format=jpeg`（`src/disney_catalog.rs:56`、`:879-887`）。
- 片名圖要透明背景。SG 對片名圖不送 `format=jpeg`，註解寫可能是透明的 png（SG `plugin.py:642`）。
- `networkAttribution` 的品牌標誌是頻道或品牌的標誌，不是片名圖。卡片不可以用它（REQ-UX-064）。
- **[不確定]** `tile` 上有沒有服務角標與片名字樣。SG 另有 `watermark` 種類，用途不明（SG `plugin.py:656`、`:690-691`、`:709-710`）。
- 請求數：圖片欄位在現有的 `getPage`、`getSet` 回應裡，請求數加 0 個。

### 2.5 片名圖的取得方式

| 服務 | 欄位 | 請求數 | 條件 |
|---|---|---|---|
| Netflix 做法 A | pinot 的片名圖 `artworkType` | 0 個 | O-7 |
| Disney+ | `title_treatment` | 0 個 | 研究 T1 |

- Netflix 的 `artWorkByType LOGO_BRANDED_HORIZONTAL` 不符合界線，不建議（第 0 節）。
- 如果 O-7 找不到網頁用戶端請求的片名圖，Netflix 的片名圖判定不可行。卡片與主打區用文字片名（REQ-UX-063）。

## 3. 通知

**結論：** 有條件可行。條件是 O-6 記下欄位，加上 lead 決定「已讀」要不要送。

| 資料 | 請求 | 欄位 | 來源 |
|---|---|---|---|
| 通知清單 | `GET /browse` 的 HTML 內嵌 GraphQL 快取 | 根欄位 `notifications(...)` | obs 第 89 行 |
| 點選通知鈴 | **[不確定]** | **[不確定]** | O-6 |
| 定時更新 | **[不確定]** | **[不確定]** | O-6 |
| 標成已讀 | **[不確定]** | **[不確定]** | O-6 |

- 時機：開頁時，資料和首頁同一份 HTML。**[不確定]** 網頁用戶端有沒有定時更新，間隔多久（O-6）。
- 權限：和首頁同一份 HTML，用同一組 cookie。沒有看到另外的權限。**[不確定]** 點選時的請求是否要另外的權限（O-6）。
- 請求數：
  - omniplay 啟動時已經取得 `/browse`（`src/msl.rs:155-215`）。從同一份 HTML 讀通知，請求數加 0 個。
  - 缺點：`/browse` 只在啟動與重新讀取時取得（`src/catalog.rs:233-278`）。通知不會更新。
  - 如果 O-6 找到網頁用戶端的定時請求，用同樣的間隔，每次 1 個。
- omniplay 現在只讀 `reactContext`（`src/msl.rs:166-215`）。內嵌的 GraphQL 快取要新寫解析器。**[不確定]** 快取的格式（O-6）。
- 標成已讀會改帳號的資料。和我的清單的寫入相同，lead 決定前不送（`docs/ux-flow/research.md` 第 5 節）。
- 附加元件沒有讀通知。
- 如果 O-6 找不到網頁用戶端讀通知的方式，判定不可行，按鈕不顯示（REQ-UX-061）。

操作（決定 96）：

- 滑鼠：**[待觀察]** 點鈴開啟清單，或停留就開啟。點 1 則開詳細頁（REQ-UX-061）。
- 鍵盤：**[待觀察]** 方向鍵能不能移到鈴，`Enter` 開啟，清單內上下移動，`Esc` 關閉。
- 捲動：**[待觀察]** 清單的則數上限，超過時能不能捲動。
- 選單：清單是頂端列下方的下拉選單。**[待觀察]** 關閉方式（點外面、移開滑鼠、`Esc`）。未讀數字的顯示方式也 **[待觀察]**。
- 以上交 UX-OBS-1（O-11）。

## 4. 看過的預告

**結論：** 有條件可行 **[不確定]**。程式碼、obs、附加元件都沒有這一排的來源。

- 推定這一排是我的頁面的 1 個區塊，和其他排同一個請求，請求數加 0 個。**[不確定]**（O-4）。
- 排的 `context`：**[不確定]**。Falcor 首頁的 `context` 清單沒有類似的值（`docs/catalog/api.md` 第 212、223 行）。O-4 記下排的識別欄位。
- 只列片子，點選開啟詳細頁。不播預告（REQ-UX-009）。
- 網頁版的預告排可能在卡片上自動播放預告，並取得 license（obs 第 166 行是主打區的例子）。omniplay 不播，所以不占播放名額。
- 排的項目可能是預告本身（`supplemental`），不是正片。omniplay 有 `Kind::Supplemental`（`src/catalog.rs:50`）。點選時要開所屬正片的詳細頁。**[不確定]** 項目的型別與所屬正片的欄位（O-4）。
- 如果 O-4 找不到這一排，這一排不顯示（REQ-UX-062）。

## 5. Disney+

**結論：** 節目、電影有條件可行。我的頁面只做清單。最新熱門、按照語言瀏覽、通知、看過的預告只有 Netflix。

| 頁面 | Disney+ 的對應 | 請求 | 開頁的請求數 | 來源 |
|---|---|---|---|---|
| 節目 | 影集頁 | `getDeeplink`（`refId=series`），再 `getPage` | 2 個 | SG `plugin.py:72-74`、`:82-87` |
| 電影 | 電影頁 | `getDeeplink`（`refId=movies`），再 `getPage` | 2 個 | SG `plugin.py:67-69`、`:82-87` |
| 最新熱門 | 沒有 | — | — | 只有 Netflix。SG 的選單沒有這一頁（SG `plugin.py:30-57`） |
| 我的頁面 | 片單頁（只有清單） | `getDeeplink`（`refId=watchlist`），再 `getPage` | 2 個 | SG `plugin.py:106-110` |
| 按照語言瀏覽 | 沒有 | — | — | 只有 Netflix |
| 通知 | 沒有 | — | — | 只有 Netflix |
| 看過的預告 | 沒有 | — | — | 只有 Netflix |

- `Source` 重用：`DisneyCatalog::home` 固定送 `refId=home`（`src/disney_catalog.rs:547`）。改成參數後，節目、電影、片單都用同一段程式（`src/disney_catalog.rs:537-586`）。換頁用 `getSet`，不用改（`src/disney_catalog.rs:588-590`）。
- 條件：和首頁相同，研究 T1 確認網頁用戶端用同一組端點（`docs/disney/research.md` 6.3 節）。首頁已經用這組端點，所以風險和首頁相同。
- SG 另有「原創」（`refId=originals`）與品牌頁（固定的 set id，SG `plugin.py:77-95`、`constants.py:17`）。品牌頁的圖是品牌標誌。REQ-UX-060 沒有這 2 頁，建議不做。
- Disney+ 的片單頁 SG 用 `flatten=True`，把多排攤平成 1 個清單（SG `plugin.py:110`）。**[不確定]** 網頁版是 1 排或格狀（O-10）。

## 6. UX-CARD 與 UX-NAV 的範圍建議

### UX-CARD

建議拆成 2 個任務：

| 任務 | 內容 | REQ | 前提 |
|---|---|---|---|
| UX-CARD | 16:9 卡片的版面、排末露出下一張、展開卡片、繼續觀看直接播放。圖用現有的 `boxarts _665x375` 與 Disney+ `tile 1.78`，都已經是 16:9。沒有圖時用海報或文字片名 | REQ-UX-004、006、063 的版面部分 | UX-DETAILS、UX-PLAYFLOW（現有的前提） |
| UX-CARD-ART | 片名圖疊在卡片上與主打區，選沒有角標的版本 | REQ-UX-063 的片名圖部分、REQ-UX-064 | O-7、O-8。sa 與 lead 決定第 2.3 節的重複片名問題 |

- UX-CARD 不加請求，不等觀察。`_665x375` 的比例是 1.773，和 16:9（1.778）差 0.3%，在 REQ-UX-063 的 2% 內。
- REQ-UX-064 的 `cargo test`（2 種版本選擇）放在 UX-CARD-ART。

### UX-NAV

建議拆成 6 個任務：

| 任務 | 內容 | REQ | 前提 |
|---|---|---|---|
| UX-NAV-BAR | 頂端列加 5 項。`Source` 加 `page` 方法，預設 `Unsupported`，畫面不顯示這一項。假資料的頁面 | REQ-UX-060 的畫面與假資料部分 | 無。可以先做 |
| UX-NAV-GENRE | 節目、電影。Netflix 與 Disney+ | REQ-UX-060 | Netflix：O-1、O-2、O-6。Disney+：可以先做 |
| UX-NAV-NEW | 最新熱門。只有 Netflix | REQ-UX-060 | O-3 |
| UX-NAV-MY | 我的頁面：清單排、看過的預告排。Disney+ 只有片單 | REQ-UX-060、062 | 清單排可以先做。看過的預告等 O-4 |
| UX-NAV-LANG | 按照語言瀏覽。只有 Netflix | REQ-UX-060 | O-5。sa 確認多排或格狀 |
| UX-NOTIFY | 通知鈴。只有 Netflix | REQ-UX-061 | O-6。lead 決定「已讀」 |

- 順序建議：UX-NAV-BAR → UX-NAV-GENRE → UX-NAV-MY → UX-NAV-NEW → UX-NOTIFY → UX-NAV-LANG。
- UX-NAV-BAR 先建好 `page` 方法與畫面。之後的任務只改各服務的實作，不改畫面，可以 2 個 swe 並行。
- 做法 A 的 pinot 解析器給 4 個任務共用。建議放在 UX-NAV-GENRE，新增 1 個檔（例如 `src/catalog_pinot.rs`）。
- 每個任務的操作等 UX-OBS-1 的 O-11 結果。O-11 完成前，操作照首頁（REQ-UX-002～004）。
- 如果某一頁的 O-n 找不到網頁用戶端的請求，這個任務取消，頂端列不顯示這一項。

## 7. 觀察清單

規則：照 R-UXDATA（`docs/ux-flow/research.md` 第 7 節）與 DSN-ACCT-1 的記錄方式。只記請求的主機、路徑、METHOD、operation 名稱、persisted query 的 id 與版本、變數名稱、回應的欄位名稱、非帳號的值。不記 cookie、token、設定檔名稱、含設定檔名稱的排名稱、原始回應。用 CDP 只讀取，不注入腳本。不送網頁用戶端不送的請求。

主打區與預告會自動播放並取得 license（obs 第 166 行）。所以每一項都先向 lead 申請 Netflix 租約，做完歸還。

| # | 項目 | 操作 | 要看的請求 | 要看的欄位 | 記錄什麼 |
|---|---|---|---|---|---|
| O-1 | 節目頁 | 從首頁點頂端列「節目」。再直接開這一頁的網址 | 點選後的所有 `/graphql`、`pathEvaluator` 請求。直接開時的 HTML 內嵌快取 | operation 名稱、`extensions.persistedQuery` 的 `id` 與 `version`、變數名稱、`pageId` 的值、根欄位名稱 | 網址的路徑、名稱、id、版本、請求數 |
| O-2 | 電影頁 | 同 O-1，點「電影」 | 同 O-1 | 同 O-1 | 同 O-1 |
| O-3 | 最新熱門頁 | 同 O-1，點「最新熱門」 | 同 O-1 | 同 O-1，加上排的 `__typename`、`sectionTreatment`。「即將上線」的片有哪些欄位表示還不能播放 | 同 O-1，加上判斷「即將上線」的欄位名稱 |
| O-4 | 我的頁面與看過的預告 | 同 O-1，點「我的頁面」。捲到「看過的預告」排，不點預告 | 同 O-1 | 每個區塊的 `__typename`、`sectionTreatment`、`loggingData` 的欄位名稱。預告排項目的 `__typename`，與指向正片的欄位 | 區塊的種類與順序、預告排的識別欄位、項目型別 |
| O-5 | 按照語言瀏覽 | 開這一頁。依序改 3 個選擇各 1 次 | 開頁與每次改選擇後的請求 | operation 名稱、id、版本、變數名稱。語言清單的來源欄位。回應是多排或 1 個格狀清單 | 名稱、id、版本、變數名稱、版面種類 |
| O-6 | `FetchMoreSections` 與通知 | 首頁往下捲 1 次。點通知鈴 1 次，不點通知。首頁停留 15 分鐘，不操作 | `FetchMoreSections`。HTML 內嵌的 `notifications(...)`。點鈴後的請求。停留期間的請求 | `FetchMoreSections` 的 id、版本、`pageId` 的值。`notifications` 的參數名稱與子欄位名稱。點鈴與停留期間的 operation 名稱與變數名稱 | 名稱、id、版本。定時請求的間隔（秒）。點鈴時有沒有「已讀」類的請求 |
| O-7 | GraphQL 的圖片參數 | 首頁開頁與捲動 | `FetchMoreSections` | 每個 `imageParamsFor*` 的 `artworkType`、`dimension`、`features` 的名稱與值。主打區片名圖用的變數 | 變數名稱與值（這些值不是帳號資料） |
| O-8 | 圖上的角標與字樣 | 在首頁看 1 部服務自製的片與 1 部非自製的片。再用 omniplay 看同 2 部片的卡片與集劇照 | 不看請求，看畫面 | 網頁版卡片、omniplay `boxarts _665x375`、omniplay `interestingMoment _665x375` | 每張圖：有沒有角標、有沒有片名字樣（是或否）。不截圖進 repo |
| O-9 | 網頁版卡片與 omniplay 圖是否相同 | 同 O-8 | 網頁版卡片的圖片網址 | 圖片網址的路徑部分，不含查詢字串 | 網頁版卡片的圖和 omniplay `boxarts` 是否同一張（是或否） |
| O-10 | Disney+ 頂端列 | 在 Disney+ 測試瀏覽器點「電影」「影集」「片單」 | explore 端點的請求 | 端點名稱、`refId` 的值 | 名稱與值。片單是 1 排或格狀 |
| O-11 | 各頁與通知鈴的操作（交 UX-OBS-1） | 在 5 頁與通知鈴各用滑鼠、鍵盤、滾輪操作 1 次。項目見第 1 節與第 3 節「操作」的 **[待觀察]** | 不看請求，看畫面 | 焦點位置、開啟與關閉的畫面、捲動的單位、選單的開關方式 | 每個 **[待觀察]** 項目的結果。只記操作與版面，不記帳號資料 |

- O-8 用 omniplay 看圖時，只用 omniplay 現有的請求。omniplay 不送新的圖片路徑。
- O-10 用 Disney+ 的測試瀏覽器，規則照 `handoff/CREDENTIALS.md`。Disney+ 不需要 Netflix 租約。
- O-1 到 O-6 的 id 與版本是網頁 UI 的常數，不是帳號資料。可以記錄。
- O-11 是 UX-OBS-1 的一部分，由 lead 併入 UX-OBS-1 的觀察項目。O-11 也要 Netflix 租約。

## 8. 風險

| 風險 | 結果 | 對策 |
|---|---|---|
| persisted query 失效 | 新頁面讀不到 | 畫面不顯示這一項，log 寫 GraphQL 錯誤碼（同搜尋，`src/catalog_gql.rs:13-18`） |
| 做法 A 的 operation 很多 | 每頁要維護 1 組 id 與版本 | 常數集中在 1 個檔。O-1 到 O-5 確認是否共用 `FetchMoreSections` |
| 片名重複 | 卡片上同一個片名出現 2 次 | 第 2.3 節的 2 個選項，O-8 之後決定 |
| 只有角標版 | 卡片上有服務的標誌 | 照決定 94 原樣顯示。介面元件不畫標誌 |
| 通知不更新 | omniplay 啟動後的新通知看不到 | O-6 找到定時請求時，照網頁用戶端的間隔 |
| 「即將上線」的片不能播放 | 按播放鍵出錯 | O-3 找出判斷欄位。播放鍵停用 |
| 頁面的排名稱含設定檔名稱 | 記錄或 log 洩漏設定檔名稱 | 觀察時不記。log 不印排名稱（obs 第 170 行） |
