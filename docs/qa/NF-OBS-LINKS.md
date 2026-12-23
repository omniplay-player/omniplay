# qa 觀察：NF-OBS-LINKS（詳細頁的連結、動畫、頂端列、集清單）

- **日期：** 2026-12-24 01:15～01:35
- **租約：** UX-MYLIST-NF+NF-OBS-LINKS（同一次租約，先做 UX-MYLIST-NF）
- **方式：** 9336 的無頭 Chrome（`Chrome/156.0.8078.47`），CDP。開始前用 `NF_HEADLESS_TIMEOUT=7200` 重開。在設定檔選擇畫面選第 2 個設定檔（沒有 PIN 畫面）。
- 操作只有 4 種：`Page.navigate`、滑鼠移動、點文字連結與按鈕、`Esc`。沒有點海報與 collection 卡片，沒有播放。`Runtime.evaluate` 只讀 DOM。量動畫時，用 `requestAnimationFrame` 讀元素的位置與不透明度，不改頁面。
- 記錄規則：只記主機、路徑、operationName、persistedQuery id、變數的鍵名、數字的位數、欄位名稱、片子 id。沒有記人名、類型名稱、cookie、token、URL 參數值。寫檔前用 `eyJ`、`Bearer`、`@`、`http`、`NetflixId` 掃描。
- 做完沒有登出，最後頁面是 `about:blank`（決定 161）。
- 使用者的 omniplay-dev 在開始前與每段之間都沒有播放（log 最後是卡片的詳細資料）。
- 片子：
  - 影集：《在異世界獲得超強能力的我…》（81681485）、《怪醫豪斯》（70136117，8 季）、《夢響年代》（81987919，有還沒上線的集）、《德魯納酒店》（81205849，有進度）。
  - 電影：《沙丘》（81199139）。
- 做的順序：E → L → A → N。Disney+ 沒有做（見最後一節）。

## E 集清單

結論：可行。集清單用 2 個 GraphQL 請求。

### E1 請求

| operationName | persistedQuery | variables |
|---|---|---|
| `PreviewModalEpisodeSelector` | `dbc3b274-d4f9-4811-aaf1-d082d3b936f2`，version 102 | `showId`（數字，8 位），`seasonCount`（數字，等於季數，例如 8、1） |
| `PreviewModalEpisodeSelectorSeasonEpisodes` | `e2e58ffc-c4f1-47be-b7ab-2a9ae631d235`，version 102 | `seasonId`（數字，8 位），`count`（30），`enableEntityCapabilityStates`（false），`provideCanonicalEntityView`（true），`includeEntitlementLock`（true），`opaqueImageFormat`（字串 `WEBP`），`artworkContext`（`{}`） |

- 開詳細視窗時，2 個請求各送 1 次：第 1 個讀季清單，第 2 個讀目前這一季的集。
- 狀態碼都是 200。

### E2 回應

- `PreviewModalEpisodeSelector` 的季清單：
  - 路徑 `data.videos[0].seasons.edges[].node`。
  - `node` 的欄位：`videoId`（季 id）、`title`（季名）、`episodes.totalCount`（集數）、`hiddenEpisodeNumbers`、`contentAdvisory`。
  - `seasons.pageInfo`：`hasNextPage`（8 季時是 false）、`startCursor`、`endCursor`。
  - 季選單的文字是「第 N 季（M 集）」，M 和 `totalCount` 相同。選單最後 1 項是「查看所有集數」。
- `PreviewModalEpisodeSelectorSeasonEpisodes` 的集清單：
  - 路徑 `data.videos[0].episodes.edges[].node`，`__typename` 是 `Episode`。
  - `data.videos[0]` 另有 `number`（季的序號）、`title`、`hideEpisodeNumbers`、`parentShow`。`parentShow` 有 `currentEpisode.videoId`、`isAvailable`、`isPlayable`、`unplayableCauses`。
  - `episodes.pageInfo`：`hasNextPage`、`endCursor`。

| 用途 | `Episode` 的欄位 | 觀察 |
|---|---|---|
| 集數 | `number` | 1 起 |
| id | `videoId`、`unifiedEntityId` | |
| 名稱 | `title` | |
| 長度 | `displayRuntimeSec`、`runtimeSec` | 已上線時 2 個相同。還沒上線時 `displayRuntimeSec` 是 0，`runtimeSec` 有值（例如 3070） |
| 縮圖 | `artwork`（`url`、`key`、`width`、`height`） | |
| 介紹 | `contextualSynopsis`（`text`、`evidenceKey`） | |
| 進度 | `bookmark`（`position`，數字） | 沒有看過是 `null`。《德魯納酒店》16 集都有 `bookmark`，例如 `position` 2798 |
| 能不能播 | `isAvailable`、`isPlayable`、`unplayableCauses` | 已上線：true、true、`null`。還沒上線（《夢響年代》第 16～22 集）：false、false |
| 上線日 | `availabilityDateMessaging` | 已上線是 `null`。還沒上線是物件 |
| 其他 | `entitlementState`、`isInRemindMeList`、`isInPlaylist`、`isInRollingRemindersList`、`playlistActions`、`unlockButton`、`liveEvent`、`hasRecurringReleases` | |

### E3 分頁

- 切換季（從季選單選第 2 季）：只送 1 次 `PreviewModalEpisodeSelectorSeasonEpisodes`。變的只有 `seasonId`，`count` 仍是 30。回應 24 集，`hasNextPage` 是 false。
- 畫面先顯示 10 集。按集清單下方的展開鈕，顯示 22 集，沒有送請求。展開是畫面上的處理，資料已經在第 1 次的回應裡。
- 選「查看所有集數」：第 2～8 季各送 1 次 `PreviewModalEpisodeSelectorSeasonEpisodes`，共 7 次。第 1 季沒有重送，可能用已有的資料。
- 這 7 次的 `seasonId` 不同，`count` 都是 30。畫面有 178 集。
- 捲到最後 1 集：沒有再送請求。
- 1 季超過 30 集時，下一頁的請求 **[不確定]**：這次觀察的季都不超過 24 集，`hasNextPage` 都是 false。變數裡沒有 `after` 之類的鍵。

## L 演員、類型、節目性質的連結

結論：可行。演員、導演、編劇的連結開人物頁，類型與節目性質的連結開類型頁。

### L1 詳細視窗的資訊區

- 右欄有 3 區：「演員」「類型」「節目性質」（電影是「電影性質」）。演員顯示 3 個名稱，最後是「更多」。類型與節目性質顯示全部，沒有「更多」。
- 最下面的「關於《片名》」區：演員（全部）、類型、節目性質。電影另有「導演」「編劇」。
- 每個名稱是 `<a href="/browse/person/<id>">` 或 `<a href="/browse/genre/<id>">`，外層是 `span[data-uia=tag-item]`。各區的 `data-uia` 是 `previewModal--tags-person` 或 `previewModal--tags-genre`。
- 資料來源是 `DetailModal`（persistedQuery `42535bbd-83bd-4498-8534-02516dce0ca2`）的 `data.unifiedEntities[0]`：

| 區 | 欄位 | 節點的欄位 |
|---|---|---|
| 演員 | `cast.edges[].node` | `name`、`personId`（數字） |
| 導演 | `directors.edges[].node` | `name`、`personId` |
| 編劇 | `writers.edges[].node` | `name`、`personId` |
| 創作者 | `creators.edges[].node` | 這 2 部是空的 |
| 類型 | `genreTags.edges[].node` | `name`、`genreId`（數字） |
| 節目性質 | `moodTags[]` | `displayName`、`id`（數字）、`isDisplayable`、`isMood` |

- 數量：影集的 `cast` 有 17 個，「關於」區有 17 個連結。電影的 `cast` 有 13 個。各欄位都有 `pageInfo.hasNextPage`。
- 節目性質的連結也是 `/browse/genre/<id>`。`moodTags` 有 9 個，顯示 1 個，只顯示部分的條件 **[不確定]**（可能是 `isDisplayable`）。

### L2 點名稱

| 點的名稱 | 網址 | 請求 | 頁面 |
|---|---|---|---|
| 演員 | `/browse/person/<id>` | Falcor `POST /nq/website/memberapi/release/pathEvaluator`。`path` 有 2 個：`["person",<id>,["id","listId","name","requestId","trackIds"]]` 與 `["person",<id>,{"from":0,"to":48},["availability","episodeCount","inRemindMeList","itemSummary","queue","summary"]]`。回應的 `jsonGraph` 有 `person`、`videos` | 格狀，33 張卡片（`title-card-container`），9 個 `slider`。捲到底不再載入 |
| 類型 | `/browse/genre/<id>`（7 位數） | GraphQL `GetBrowsePage`（`45fea3f2-7662-4ecc-ad63-df2167acba79`），`categoryId` 是字串，格式是「5 個英文字母-數字」，`pageSize` 40。另有 `GetGenreSubgenres`（`563f7889-6145-41c4-a335-d3928c9edabd`，`categoryFilter`）與 `GetGenreUnifiedEntityId`（`9a0eeda9-0276-4bf5-8325-104e2294fa33`，`genreIds`） | 多排，和首頁相同的排（`carousel-row-section`）。第 1 次 8 排，`sections.totalCount` 有值，`hasNextPage` true。捲動時送 `FetchMoreSections`（`23353d4c-804d-4494-8461-d534c2761004`），變數有 `pageId`、`sectionsAfterCursor`、`sectionCount`、`pageSize`、`carouselPageSize` |
| 節目性質 | `/browse/genre/<id>`（6 位數） | 和類型相同的 3 個請求 | 多排，內容少（頁高 1152 px），捲到底沒有 `FetchMoreSections` |

- 返回：在片單頁用瀏覽器的上一頁（`history.back()`），回到 `/title/<id>`，詳細視窗是開著的，並重送集清單的 2 個請求。3 種都相同。

### L3 點「更多」

- 右欄的「更多」是 `<a href="#about">`，外層 `data-uia=tag-more`。
- 點了之後，詳細視窗所在的頁面往下捲到「關於」區（`scrollY` 0 → 2769）。網址不變，沒有送請求。
- 「關於」區的演員是完整的名單（17 個），每個名稱都是連結，可以點，結果和 L2 相同。

## A 展開與關閉的動畫

結論：可行，但時間是無頭 Chrome 的量測值。這個 Chrome 每格約 17～25 ms，比一般桌面慢，時間的絕對值 **[不確定]**。曲線與時長以 CDP `Animation` 事件的值為準。

### A1 預覽卡出現（參考）

- 卡片 270x152。滑鼠停住後約 0.6 秒，預覽卡出現在卡片的位置，約 0.47 秒內放大到 405x394。`transform` 的比例從 0.716 到 1.000，不透明度 0.33 到 1。
- `Animation` 事件：預覽卡內的元素是 300 ms，曲線 `linear` 或 `cubic-bezier(0.25, 0.1, 0.35, 1)`。

### A1 展開（按預覽卡右下的展開鈕，`data-uia=expand-to-detail-button`）

- 起點是預覽卡的矩形：x 246，寬 405。
- 終點是詳細視窗：x 16，y 32，寬 865。大圖從 405x228 放大到 865x488。
- 詳細視窗的 `transform` 比例從約 0.47 增加到 1.000，不透明度一直是 1。畫面上從開始到停下約 640～660 ms（3 次：178→841、173→755、234→874 ms）。
- `Animation` 事件：
  - 容器外層、關閉鈕、大圖區：300 ms，`cubic-bezier(0.25, 0.1, 0.35, 1)`。
  - 圖片、片名圖、音量鈕：300 ms，`linear`。
  - `previewModal--info`：67 ms，`linear`。
- 頁面：背後的頁面固定，`scrollY` 從 800 變成 0（網頁鎖住背後的頁面）。網址的路徑仍是 `/browse`。
- 背景變暗：沒有量到（遮罩的元素沒有找到）**[不確定]**。

### A2 關閉

- 關閉鈕（X，`data-uia=previewModal-closebtn`）、`Esc`、點視窗外面：3 種都相同。
- 詳細視窗縮回原本卡片的位置與大小（270x152），同時淡出：`transform` 比例 1.000 → 0.31，不透明度在中段從 1 降到 0。畫面上約 390～460 ms（230→617、201→659、260→691 ms）。
- `Animation` 事件：1 個 510 ms `cubic-bezier(0.55, 0, 1, 0.45)`，容器 250 ms `linear`，圖片 200 ms `linear`，資訊區與關閉鈕 67 ms `linear`。
- 關閉後 `scrollY` 回到開啟前的值（800），沒有再出現預覽卡。

### A3 其他開啟方式

- 點預覽卡的資訊區：和展開鈕相同，從預覽卡的矩形放大到詳細視窗。
- 從「請繼續觀賞」的卡片開：相同，起點是那張卡片的位置。關閉時縮回那張卡片。

## N 頂端列

| 項目 | 網址 | 請求 | 排 | 結論 |
|---|---|---|---|---|
| 節目 | `/browse/genre/83` | `GetBrowsePage`，`categoryId` 格式「5 個英文字母-2 位數」，`pageSize` 40，`sectionCount` 8，`sectionsAfterCursor` null。另有 `GetGenreSubgenres`、`GetGenreUnifiedEntityId` | 第 1 次 8 排（`totalCount` 49），捲動送 `FetchMoreSections` 6 次，到 48 排 | 可行 |
| 電影 | `/browse/genre/<id>`（5 位數） | 同上，`categoryId` 是「5 個英文字母-5 位數」 | 同上，49 排 | 可行 |
| 最新熱門 | `/latest` | 沒有 `GetBrowsePage`。用 Falcor `pathEvaluator`，`path` 是 `["locos",<lolomo id>,{"from":4,"to":50},…]`，讀 `componentSummary` 與每排 `{"from":0,"to":20}` 的 `itemSummary`、`reference`。另有 `MiniModalByVideoIdQuery` | 6 個 `slider`，48 張卡片。捲到底沒有新的請求 | 不確定（舊的 Falcor 路徑，lolomo id 的取得方式沒有確定） |
| 通知鈴 | － | 滑鼠停在鈴上、點 1 次，都沒有送請求。清單項目（`navigation+notifications+item`）在頁面載入時已經在 DOM，9 個。資料來源 **[不確定]**（可能在頁面的初始資料中） | － | 不確定 |

- 點通知鈴時，網址沒有改變。清單中的項目沒有點。
- L2 的類型頁和「節目」「電影」用同一組請求（`GetBrowsePage`、`FetchMoreSections`），只有 `categoryId` 不同。

## 其他紀錄

- 開 `/title/<id>` 與人物頁時，網頁會自動播放預告。log 有 `POST /nq/msl_v1/cadmium/pbo_licenses/^1.0.0/router` 與影片分段的請求。腳本在每秒把 `video` 暫停與靜音，每段結束時轉到 `about:blank`。
- 季選單打開時，DOM 中也有通知清單的項目。腳本只記錄數量，沒有記文字。

## 沒有做的項目

- Disney+：9336 的瀏覽器沒有 Disney+ 的登入狀態（開 `/home` 會轉到 `/identity/login`）。登入只能由使用者做，所以這次沒有做。
- E：1 季超過 30 集的分頁請求。
- A：背景遮罩的變暗時間與不透明度。
