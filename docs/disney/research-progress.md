# Disney+ 讀回觀看進度的研究（R-DSN-PROGRESS）

本文件回答 issue #356 的 6 個研究問題。需求來源是 `handoff/USER-DSN-PROGRESS-READ.md`（任務 DSN-PROGRESS-READ）。格式照 `docs/disney/research.md`：每題分成結論、怎麼查、查到什麼、不確定的部分。

研究方式：只讀開源程式、本 repo 的程式與文件、網頁版用戶端的公開 JS。研究期間沒有送任何請求到 Disney+ 的網域，沒有讀 `~/.config/omniplay/`，沒有播放。本文件沒有 token、cookie、id 的實際值。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| SG | Kodi 附加元件 `slyguy.disney.plus` | 同 `docs/disney/research.md` 0.1 節：repo commit `e7b2b44f3af42cb5de366a55dde3431ef910994c`，zip 0.20.34（sha256 開頭 `b8a092840e38e63e`） |
| WEB | 網頁版用戶端的公開 JS。DEF-DSN-MULTIMAP、DEF-DSN-PROGRESS-400 的 triage 在 2026-12-15 下載。本研究只讀這份副本，沒有重新下載 | `App-ze6aDdlQ.js`（sha256 開頭 `44ef7dd7c9e7154a`）、`clientEntry-DqQ-OCm_.js`（`254b4c48d893c4d7`）、`js-client-sdk-WPf8JOpi.js`（`0116eb2fe89a8c01`） |
| 本 repo | `src/disney_catalog.rs`、`src/disney_play.rs`、`src/browse_details.rs`、`src/browse.rs`、`src/playreport.rs`、`src/catalog.rs` | 分支起點 `5b5b68b2` |
| QA400 | `docs/qa/DEF-DSN-PROGRESS-400.md` 的「Redo」段 | main `26fdcac` 的實測 |

引用方式：

- SG 的路徑字首 `dsn/` 是 `slyguy.disney.plus/resources/lib/`，行號是解開 zip 後的行號。
- WEB 的檔案只有 1 行，位置寫位元組位移，和 `docs/triage/DEF-DSN-PROGRESS-400.md` 第 2 節的寫法相同。
- 本文件只描述協定行為，沒有複製 SG 或 WEB 的程式碼。

### 0.2 標記

- **[不確定]**：程式或文件沒有直接證明。第 5 節有對應的觀察項目。
- **[SG 特有]**：只在 SG 的 Android TV 身分下成立。

### 0.3 名詞

| 名詞 | 意思 |
|---|---|
| pid | 片名、集、季的個人化 id，在回應的 `personalization.pid`。`getUserState` 用它查進度 |
| userState | 1 個 pid 的觀看狀態。欄位 `progress.progressPercentage`（整數百分比）與 `progress.secondsRemaining`（剩餘秒數） |
| bookmark | omniplay 的書籤位置（`bookmark_s`，秒）。播放從這裡開始（`src/browse.rs` 3357～3360 行） |

---

## 1. 讀回進度的端點與欄位

**結論：** 進度有 3 個來源，都是 explore API 或播放 API。

1. `getUserState`：POST pid 清單，回傳每個 pid 的百分比與剩餘秒數。網頁版用它取得集清單每集的進度。
2. 目錄回應內建的 `personalization.userState`：詳細頁（`getPage`）與「繼續觀看」排（`getSet`）的每個項目自己帶進度，不用另外請求。
3. 播放 API（`mediaPayload`）回應的 `playhead`：播放開始時的準確書籤位置。

「上次看到哪一集」沒有專用的欄位。網頁版的做法是用詳細頁的播放動作：動作的 `deeplinkId` 是要播的集，`visuals.displayText` 是按鍵文字，`options[].type` 是 `resume` 或 `from_beginning`。季清單的 `focus.seasonId` 是預設顯示的季。`getUpNext` 是播放結束時的下一集，不是詳細頁的資料。

### 1.1 怎麼查

- 讀 SG 的 `dsn/api.py`、`dsn/plugin.py`、`dsn/progress.py`、`dsn/constants.py`。
- 在 WEB 搜尋 `getUserState`、`entityStates`、`userState`、`progressPercentage`、`secondsRemaining`、`playhead`、`getUpNext`、`focus.seasonId`。讀每個位置前後的程式，確認資料從哪個回應來。
- 讀本 repo 已經送 `getUserState` 的程式（`src/disney_play.rs`），與 QA400 的實測結果。

### 1.2 查到什麼

#### 1.2.1 `getUserState`

| 項目 | 內容 | 來源 |
|---|---|---|
| 端點 | SDK 設定檔 `services.explore.client.endpoints.getUserState.href`，網址有 `{version}` | SG `dsn/api.py:406`、本 repo `src/disney_play.rs:467-481` |
| 方法 | POST，本文 `{"pids": [<pid>, …]}` | SG `dsn/api.py:401-409`、WEB `clientEntry` 位移 113066（`context:"getUserState"`，`exploreParams:{pids}`） |
| 回應 | `data.entityStates`，以 pid 為 key 的物件 | SG `dsn/api.py:409`、WEB `App` 位移 876019 |
| 每個 pid | `progress.progressPercentage`（數字）、`progress.secondsRemaining`（數字） | WEB `App` 位移 876019、778788、SG `dsn/progress.py:216-249` |

- 位置的算法：位置 = 片長 − `secondsRemaining`。沒有 `secondsRemaining` 時，用百分比乘片長，誤差較大（SG `dsn/progress.py:216-230`）。
- SG 的註解寫：百分比會進位，剩 1、2 秒時已經是 100。所以「看完」用 `secondsRemaining <= 0` 判斷，沒有 `secondsRemaining` 時才用百分比 100（SG `dsn/progress.py:233-249`）。
- SG 的「有進度」門檻是位置 60 秒以上（`dsn/constants.py:14-15`）。**[SG 特有]** 這是 SG 自己的值，不是服務的規則。
- 片長從目錄項目取：`visuals.durationMs`（SG 只對有 `durationMs` 的項目查進度，`dsn/plugin.py:335`）。

#### 1.2.2 目錄回應內建的 `personalization.userState`

WEB 在下列位置直接讀項目的 `personalization.userState.progress`，沒有另外請求：

| 畫面 | 回應 | 欄位 | WEB 位置 |
|---|---|---|---|
| 「繼續觀看」排的卡片進度條 | `getSet` 的 `items[]`（排的樣式 `continue_watching`） | `personalization.pid`、`personalization.userState.progress.progressPercentage`。卡片的剩餘時間文字是 `visuals.itemPrompt.text`。集名是 `visuals.fullEpisodeTitle` | `App` 位移 850088（樣式對應在 877547） |
| 清單樣式的卡片（`standard_list_prompt`） | `getSet` 的 `items[]` | `personalization.userState.progress.progressPercentage` | `App` 位移 832785（樣式對應在 877826） |
| 首頁大圖（`hero_immersive`） | `getPage` 的大圖排 | `personalization.userState.progress` 的百分比與剩餘秒數 | `App` 位移 858450 |
| 詳細頁上方的進度條 | `getPage`（`entity-<id>`）的 `data.page` | `personalization.userState.progress.progressPercentage`、`secondsRemaining` | `App` 位移 902936（`Kie`），標籤的文字在 903074 附近（`Zie`） |

- 「繼續觀看」卡片有 2 個動作：`playback` 動作指向要繼續的集。`browse` 動作指向影集詳細頁（WEB `App` 位移 850088 附近）。
- 「繼續觀看」卡片點下去播放的位置：播放動作只有 1 個 `options` 時，用它的 `type` 決定開始的方式。`resume` 與 `play` 對應「從書籤開始」（WEB `App` 位移 753954、758121）。

#### 1.2.3 集清單：網頁版送 `getUserState`

- 季的集清單來自 `getSeason`（WEB `App` 位移 886092 附近）。季的資料經樣式對應後，`standard_regular_list` 樣式帶一個 `getUserState` 函式（WEB `App` 位移 878486）。
- 這個樣式的每個項目讀 `personalization.pid`，也讀集號 `visuals.episodeNumber`、集名 `visuals.episodeTitle`、片長 `visuals.durationMs`（WEB `App` 位移 833235，`Vne`）。
- 清單顯示時，WEB 收集還沒查過的 pid，送 1 次 `getUserState`。取得的進度併入項目（WEB `App` 位移 376748，`aF`）。載入下一批集時，只查新的 pid。
- 回應中 `progressPercentage` 是 0 或沒有的 pid，WEB 不顯示進度（WEB `App` 位移 876019）。
- 結論：集清單的每集進度，網頁版不是從 `getSeason` 讀，是從 `getUserState` 讀。**[不確定]** `getSeason` 的項目本身有沒有 `userState`（第 5 節 O3）。

#### 1.2.4 詳細頁的播放鍵與「目前的集」

- 播放鍵是詳細頁的動作清單中 `type` 為 `playback` 的動作。按鍵文字是動作的 `visuals.displayText`。沒有時才用介面字串「播放」（WEB `App` 位移 817529，`jI`、動作的分派在 896181 附近的 `Aie`）。
- 文字由服務產生，WEB 不自己組「第幾季第幾集」。所以「繼續播放 第 X 季第 Y 集」的資料在這個動作裡：
  - 要播的集：動作的 `deeplinkId`。
  - 開始的方式：`options[].type`。`from_beginning` 從頭，`resume` 從書籤（WEB `App` 位移 753954 的對照表、761500 附近的 `i2`）。
- 季清單的容器（`type` 是 `episodes`）有 `focus.seasonId`。WEB 用它當預設顯示的季（WEB `App` 位移 885500，`rie`）。
- WEB 的 `getPage` 帶 `disableSmartFocus: true`（WEB `clientEntry` 位移 128294）。omniplay 也帶同一個參數（`src/disney_catalog.rs:846-848`）。所以兩邊的回應結構相同。
- **[不確定]** 影集詳細頁上，播放動作的 `deeplinkId` 是不是「目前的集」。`focus.seasonId` 是不是那一集的季（第 5 節 O1、O2）。

#### 1.2.5 播放 API 回應的 `playhead`

- `mediaPayload` 的回應有 `playhead`，欄位 `position`（數字）、`status`、`last_updated` 或 `last_modified`（WEB `js-client-sdk` 位移 337985 的 `parseMediaPlayhead`、519661 的 `MediaPlayhead`）。
- SG 只在 `status` 是 `PlayheadFound`、位置 60 秒以上時，從 `position` 開始播放。SG 把 `position` 當作秒（SG `dsn/plugin.py:817-838`）。
- 網頁版的播放器在開始方式是「書籤」時，用這個位置開始（WEB `js-client-sdk` 位移 362526 附近）。
- **[不確定]** `position` 的單位。SG 當作秒，WEB 的型別只寫數字（第 5 節 O5）。

#### 1.2.6 `getUpNext`

- 請求：GET，參數 `contentId`，值是播放動作的 `upNextId`。回應 `data.upNext.items[]`（SG `dsn/api.py:457-462`、WEB `clientEntry` 位移 113307）。
- 用途：播放開始時取得「下一部」（WEB `App` 位移 710826 的 `V3e`、759331 的 `bte`、SG `dsn/plugin.py:768`、`881-894`）。SG 用 `type: upNext` 與 `sequentialEpisode` 選下一集。
- 詳細頁、集清單、「繼續觀看」卡片都不用 `getUpNext`。
- **[不確定]** 回應有沒有位置欄位。SG 與 WEB 都沒有讀它的位置（第 5 節 O6）。

### 1.3 不確定的部分

- `getSeason` 的項目有沒有內建 `userState`（O3）。
- 影集詳細頁播放動作的 `deeplinkId` 與 `focus.seasonId` 的意思（O1、O2）。
- `getSet` 的「繼續觀看」項目一定有 `userState`，還是有時要另外查（O4）。SG 一律用 `getUserState` 查（`dsn/plugin.py:333-338`），WEB 直接讀項目。
- `playhead.position` 的單位（O5）。

---

## 2. 網頁版用戶端會不會送這些請求

**結論：** 第 1 節的 5 種請求，網頁版都會送。沒有只屬於 Android TV 身分的端點。

### 2.1 怎麼查

- 在 WEB 找每個操作名稱的呼叫位置。
- 讀 QA400：omniplay 以網頁版身分送 `getUserState` 的實測結果。

### 2.2 查到什麼

| 請求 | 網頁版會送 | 證據 |
|---|---|---|
| `getUserState` | 會。集清單每次載入新的集時送 | WEB `App` 位移 376748、876019、878486、`clientEntry` 位移 113066、`js-client-sdk` 位移 502377、790809 的操作名稱表 |
| `getPage`（含 `personalization`） | 會。omniplay 已經送 | WEB `clientEntry` 位移 128294、`src/disney_catalog.rs:852-863` |
| `getSet`（含 `personalization`） | 會。omniplay 已經送 | WEB `App` 位移 877547、`src/disney_catalog.rs:535-541` |
| `getSeason` | 會。omniplay 已經送 | WEB `App` 位移 886092、`src/disney_catalog.rs:669-672` |
| `mediaPayload`（含 `playhead`） | 會。omniplay 已經送 | WEB `js-client-sdk` 位移 340895、`src/disney_play.rs` 的 `master_url` |
| `getUpNext` | 會，只在播放時 | WEB `App` 位移 710826 |

- omniplay 已經用網頁版身分送過 `getUserState`。QA400 的 Redo 實測：`progress userstate: progressPercentage=3 secondsRemaining=6765`，片長 7035 秒，和停止的位置差 29.6 秒。
- 所以 `getUserState` 用網頁版的 token 與設定檔，能讀到同一個設定檔的進度。
- 送法和網頁版一樣：POST pid 清單。網頁版 1 次送 1 批集的 pid。SG 1 次送 1 頁清單的 pid（`dsn/plugin.py:335-338`）。

### 2.3 不確定的部分

- 網頁版 1 次 `getUserState` 送幾個 pid。WEB 用目前載入的那批集，批次大小是常數 `SET_ITEM_LIMIT_FIRST_BATCH` 與 `SET_ITEM_LIMIT_SUBSEQUENT_BATCH`（WEB `App` 位移 884708 附近），值沒有查（O3）。

---

## 3. omniplay 現有的請求中，已經帶回、沒有讀的欄位

**結論：** 有。詳細頁、「繼續觀看」排、播放 API 的回應已經有進度。只有集清單要多 1 個請求（第 4 節）。

### 3.1 怎麼查

- 讀 `src/disney_catalog.rs` 的 `details`、`episodes`、`title_ref`、`continue_watching`。對照第 1 節的欄位。
- 讀 `src/disney_play.rs` 的 `deeplink_id`、`playback_target`、`user_state_line`。

### 3.2 查到什麼

| 請求 | omniplay 的位置 | 已經在回應中、沒有讀的欄位 | 用途 |
|---|---|---|---|
| `getPage`（`entity-<id>`） | `details`（`src/disney_catalog.rs:634-662`，`bookmark_s: None` 在 653 行，`current_episode: None` 在 660 行） | `page.personalization.userState.progress.progressPercentage`、`secondsRemaining` | 電影：詳細頁的 `bookmark_s`（片長 − 剩餘秒數） |
| 同上 | 同上 | `page.actions[]` 中 `type` 是 `playback` 的動作：`deeplinkId`、`options[].type`、`visuals.displayText` | 影集：`current_episode.id`，與「繼續播放」 |
| 同上 | `parse_seasons`（`src/disney_catalog.rs:880-897`） | `containers[type=episodes].focus.seasonId` | 影集：`current_episode.season` |
| `getSet`（首頁各排、「繼續觀看」排） | `title_ref`（`src/disney_catalog.rs:920-942`，`bookmark_s: None` 在 939 行） | `items[].personalization.userState.progress.progressPercentage`、`secondsRemaining` | 卡片的 `bookmark_s`，與「繼續觀看」的進度條 |
| `getSeason` | `episodes`（`src/disney_catalog.rs:669-723`，`bookmark_s: None` 在 703 行） | `items[].personalization.pid` | 第 4 節 `getUserState` 的輸入 |
| `mediaPayload` | `src/disney_play.rs` 的 `master_url` | `playhead.position`、`playhead.status` | 播放開始的準確位置（選用，4.4 節） |

- omniplay 已經讀 `personalization.pid` 2 次：詳細頁的 `getPage`（`src/disney_play.rs:687`），與 `getDeeplink` 的播放動作（`src/disney_play.rs:722`）。用途是播放結束時的 `progress userstate` log（`src/disney_play.rs:819-850`）。這證明 `getPage` 的回應有 `personalization`。
- `title_ref` 的片長已經讀 `visuals.durationMs`（`src/disney_catalog.rs:938`）。「繼續觀看」的項目是 1 集時，這是那一集的片長，和剩餘秒數一起算書籤。**[不確定]** 影集項目在「繼續觀看」排中有沒有 `durationMs`，值是不是集的片長（O4）。
- `title_ref` 的 id 先用 `browse` 動作的 `pageId`（`src/disney_catalog.rs:945-953`）。「繼續觀看」的影集卡片會開影集的詳細頁，詳細頁再用自己的資料選集。和網頁版相同。

### 3.3 不確定的部分

- 第 1.3 節的 O1～O5。

---

## 4. 要加的請求

**結論：** 只加 1 種：`getUserState`，用在集清單。其他畫面用現有回應的欄位。

### 4.1 加哪 1 個

- `getUserState`，POST `{"pids": [<該頁每集的 pid>]}`。端點和 `src/disney_play.rs` 的 `user_state_line` 相同。
- 時機：`episodes` 讀完 1 頁 `getSeason` 後，用這頁的 pid 送 1 次。沒有任何 pid 時不送。
- 網頁版也在集清單載入時送（第 2 節）。不是新的請求種類：omniplay 播放結束時已經送 `getUserState`（`src/disney_play.rs:819-850`）。

### 4.2 每開 1 頁多幾個

| 畫面 | 現在的請求 | 加了以後 | 多幾個 |
|---|---|---|---|
| 首頁、節目、電影、我的清單 | `getDeeplink`、`getPage`、各排 `getSet` | 不變 | 0 |
| 「繼續觀看」排 | `getSet` | 不變 | 0 |
| 電影的詳細頁 | `getPage` | 不變 | 0 |
| 影集的詳細頁 | `getPage`、`getSeason` 1 頁 | `getPage`、`getSeason` 1 頁、`getUserState` 1 次 | 1 |
| 切換季、捲動到下一頁集 | `getSeason` 1 頁 | `getSeason` 1 頁、`getUserState` 1 次 | 1 |

- omniplay 1 頁 `getSeason` 最多 45 集（`catalog::PAGE`，`src/catalog.rs:20`）。所以 1 次 `getUserState` 最多 45 個 pid。**[不確定]** 服務 1 次接受的 pid 上限（O3）。

### 4.3 回應中要讀的欄位

| 欄位 | 型別 | 轉成 omniplay 的值 |
|---|---|---|
| `data.entityStates.<pid>.progress.secondsRemaining` | 數字（秒） | `bookmark_s` = `runtime_s` − `secondsRemaining`，最小 0 |
| `data.entityStates.<pid>.progress.progressPercentage` | 數字（0～100） | 沒有 `secondsRemaining` 時：`bookmark_s` = `runtime_s` × 百分比 ÷ 100 |
| 沒有這個 pid，或百分比是 0 | | `bookmark_s: None` |

- `runtime_s` 是 `getSeason` 項目的 `visuals.durationMs`（omniplay 已讀，`src/disney_catalog.rs:702`）。沒有片長時不算書籤。
- 「已看」與「繼續播放」照現有的規則，不另寫 Disney+ 專用的規則：
  - 看完：書籤在片長的 90% 以後（沒有片尾資料時，`src/playreport.rs:79-97`）。
  - 已看標示：`watched`（`src/browse_details.rs:62-64`）。
  - 選集：`pick_episode`（`src/browse_details.rs:72-83`）。
- `secondsRemaining` 是 0 時，書籤等於片長，照上面的規則算已看。
- `entityStates` 的型別：SG 與 WEB 都當作物件（pid 是 key）。`src/disney_play.rs:842-846` 也接受陣列。沿用這個寫法。

### 4.4 播放開始的位置（選用，不加請求）

- 現在的做法：瀏覽視窗用目錄的 `bookmark_s` 算開始位置，再 `seek`（`src/browse.rs:2630-2650`、`3336-3360`）。第 4.3 節補上 `bookmark_s` 後，Disney+ 照這個做法就能從書籤開始。
- `mediaPayload` 回應的 `playhead.position` 是播放當下的位置，比目錄的值新。目錄的值可能是幾分鐘前的快取。
- 建議：第 1 版只用目錄的 `bookmark_s`。`playhead` 只寫 1 行 log（`status` 與「有沒有位置」），和書籤比對。O5 確認單位後，再決定要不要改用它。

### 4.5 不確定的部分

- pid 的上限（O3）。
- `progressPercentage` 與 `secondsRemaining` 一定同時出現，還是只有 1 個（O3）。

---

## 5. 要用帳號觀察的項目

第 28 項（`handoff/NF-OBS-NEXT-pm.md`）原本要找 4 種資料的來源。第 1～4 節已經從程式找到請求與欄位。觀察範圍縮小成「確認欄位存在與意思」。

條件照第 28 項：qa 用測試瀏覽器 9335 的 Disney+ 網頁版。只記端點名稱、欄位名稱、型別，與下表指定的比較結果。不記值、片名、id。

| 編號 | 畫面與請求 | 要確認什麼 | 預期 |
|---|---|---|---|
| O1 | 開 1 部看過一部分的影集的詳細頁。看 `getPage` 的 `data.page.actions[]` | `type` 是 `playback` 的動作有沒有 `deeplinkId`、`options[].type`、`visuals.displayText`。`deeplinkId` 和集清單中「有進度的那一集」的播放動作 `deeplinkId` 是否相同（只記相同或不同） | 3 個欄位都有。相同。`options[].type` 是 `resume` |
| O2 | 同上。看 `data.page.containers[]` 中 `type` 是 `episodes` 的容器 | 有沒有 `focus.seasonId`。它和 O1 那一集的季是否相同（只記相同或不同） | 有。相同 |
| O3 | 同上，集清單顯示時。看 `getSeason` 與 `getUserState` | `getSeason` 的 `items[]` 有沒有 `personalization.userState`。`getUserState` 有沒有送出、本文的 pid 數量、和 `getSeason` 的集數是否相同。回應的 `entityStates.<pid>.progress` 有哪些欄位 | `getSeason` 沒有 `userState`。`getUserState` 有送出。`progress` 有 `progressPercentage` 與 `secondsRemaining` |
| O4 | 首頁「繼續觀看」排。看這一排的 `getSet` | `items[]` 有沒有 `personalization.userState.progress`、`visuals.durationMs`。影集的項目的 `durationMs` 和那一集的片長是否相同（只記相同或不同）。這一排的 `setId` 和 `src/disney_catalog.rs` 的 `CONTINUE_WATCHING_SET` 是否相同（只記相同或不同） | 都有。相同 |
| O5 | 從「繼續觀看」卡片播放 1 次，30 秒內停止（要 Disney+ 租約，由 lead 決定） | `mediaPayload` 回應有沒有 `playhead`，`status` 的值。`position` 換算成秒後，和 `getUserState` 的位置（片長 − `secondsRemaining`）差幾秒 | 有 `playhead`。`status` 是 `PlayheadFound`。差 30 秒以內 |
| O6 | 同 O5 | `getUpNext` 有沒有送出。回應的 `upNext.items[]` 有沒有位置或進度的欄位（只記欄位名稱） | 有送出。沒有位置欄位 |

- O1～O4 不用播放。O5、O6 要播放，可以省略：省略時，第 4.4 節維持「只用目錄的書籤」。
- 帳號中沒有看過一部分的影集時，照第 28 項：用 Disney+ 租約播 1 部 1 分鐘，再做 O1～O4。
- 第 28 項原本的 (1)～(4) 和本表的對應：(1) 是 O1、O2，(2) 是 O3，(3) 是 O4，(4) 是 O6。

---

## 6. 建議的實作範圍

**結論：** 1 個 swe 任務，只改 `src/disney_catalog.rs`（含測試與 `tests/fixtures/disney/` 的假回應）。UI 不用改。粗估 250～400 行（含測試），約 1 個工作天。

### 6.1 改哪些函式

| 函式 | 改什麼 | 請求 |
|---|---|---|
| 新增 `user_progress(v)` | 從 `personalization.userState.progress` 或 `entityStates` 的 1 項，加片長，算出 `bookmark_s`（第 4.3 節） | 無 |
| `title_ref` | `bookmark_s` 用項目的 `personalization.userState` | 無 |
| `details` | 電影：`bookmark_s` 用 `page.personalization.userState`。影集：`current_episode` 用播放動作的 `deeplinkId`，季號用 `focus.seasonId` 對到 `parse_seasons` 的季 | 無 |
| `episodes` | 讀完 `getSeason` 後，收集 `items[].personalization.pid`，送 1 次 `getUserState`，填各集的 `bookmark_s` | +1 |
| `Http` trait（`src/disney_catalog.rs:292-296`） | 加 1 個 POST JSON 的方法。重試、401、錯誤碼的處理和 `get` 相同 | 無 |

- `current_episode.id` 要和 `Episode.id` 用同一種 id。`episode_id`（`src/disney_catalog.rs:956-964`）在只有 `playback` 動作時用 `deeplinkId`。播放動作的 `deeplinkId` 也照同一個規則比對。
- `getUserState` 失敗時，集清單照常顯示，各集沒有進度。log 只寫請求名稱與 HTTP 狀態碼（REQ-MSV-061，同 `get`）。
- `getUserState` 的回應不放進目錄快取檔，和現在的 `getSeason` 相同（每次開詳細頁都重新取）。

### 6.2 不在範圍內

- `src/browse_details.rs`、`src/browse.rs` 的選集與按鍵文字：現在的規則已經用 `current_episode` 與 `bookmark_s`（`src/browse_details.rs:115-175`）。Netflix 已經在用，不用改。
- `Source::current`（`src/service.rs:299-305`，卡片展開時的「目前的集」）：Disney+ 先維持預設的空結果。要做時另開任務，資料可以用「繼續觀看」排的項目，不用新的請求。
- 播放按鍵直接顯示服務的 `visuals.displayText`：介面字串由 omniplay 產生（`play_label`，`src/browse_details.rs:86-92`），不改。
- `mediaPayload` 的 `playhead`：第 4.4 節的 log 可以放在同一個任務，或等 O5 之後再做。改 `src/disney_play.rs` 時，Scope 要另外列。

### 6.3 驗收條件的建議（給 sa）

1. 單元測試：假的 `getPage` 有 `personalization.userState` 時，電影的 `bookmark_s` = 片長 − `secondsRemaining`。
2. 單元測試：假的影集 `getPage` 有播放動作與 `focus.seasonId` 時，`current_episode` 的 id 與季號正確。
3. 單元測試：`episodes` 讀 1 頁後，送 1 次 POST，本文的 pid 數量等於有 pid 的集數。各集的 `bookmark_s` 正確。
4. 單元測試：`getUserState` 回 HTTP 500 時，集清單照常回傳，`bookmark_s` 都是 `None`，log 沒有 token、pid、本文。
5. qa 帳號實測（O1～O4 之後）：用同一個設定檔比對。omniplay 的播放鍵、集清單、「繼續觀看」卡片和網頁版一致。條件見 `handoff/USER-DSN-PROGRESS-READ.md` 的建議驗收 1～4。

---

## 7. 查證紀錄

- 本研究沒有送任何網路請求。SG 的 zip 用 D0 下載的副本（git commit 和 0.1 節相同）。WEB 的 JS 用 2026-12-15 下載的副本。
- 沒有請求以下網域：Disney+ 的網站與說明中心、`bamgrid.com`、`dssott.com`。
- 沒有讀 `~/.config/omniplay/`，沒有播放，沒有執行 SG 或 WEB 的任何程式。
