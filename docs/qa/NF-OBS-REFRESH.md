# qa 觀察：NF-OBS-REFRESH（網頁版首頁何時更新）

- **日期：** 2026-12-24 01:33～02:25
- **租約：** NF-OBS-REFRESH（75 分鐘），02:25 歸還
- **方式：** 9336 的無頭 Chrome（`Chrome/156.0.8078.47`，01:15 用 `NF_HEADLESS_TIMEOUT=7200` 重開），CDP。選第 2 個設定檔（沒有 PIN 畫面）。
- 操作有 6 種：`Page.navigate`、滑鼠移動、點按鈕與頂端列的連結、`history.back()`、`Target.createTarget` 與 `Target.activateTarget`、`Emulation.setFocusEmulationEnabled`。沒有點海報。
- 播放只在 R1，是 lead 開的例外。
- 記錄規則：只記 operationName、persistedQuery id、路徑、時間、片子 id、進度秒數。沒有記 cookie、token、排名稱（排名稱含帳號的名稱）。寫檔前掃描 `eyJ`、`Bearer`、`@`、`http`、`NetflixId`。
- JS bundle：主程式 `akiraClient.7bac2d559114ccb3c535.js`（18836032 bytes），從公開的 `assets.nflxext.com` 下載。沒有帶 cookie。
- 使用者的 omniplay-dev 在開始前與每段之間都沒有播放。
- 做完沒有登出，最後頁面是 `about:blank`（決定 161）。

## 結論

| 項目 | 結論 | 觸發條件與延遲 |
|---|---|---|
| R1 從播放回來 | 會送更新請求，但「請繼續觀賞」的順序 20 秒內沒有變 | 離開播放器時送 1 次 `UpdatePage`（mutation，在 0.1～0.8 秒內）。回應沒有新的頁面資料，畫面不變 |
| R2 閒置 30 分鐘 | 不會更新首頁 | 30 分鐘沒有輸入時，網頁回到設定檔選擇畫面（`CLCSInterstitialProfileGate`），首頁的排消失 |
| R3 分頁重新可見、重新取得焦點 | 不確定 | 無頭 Chrome 的背景分頁仍是 `visible`，沒有觸發。程式中，`visibilitychange` 與 `focus` 只處理到期的計時事件 |
| R4 點「首頁」、首頁 → 節目 → 首頁 | 不會更新首頁 | 回到首頁時沒有首頁的請求，用已有的資料 |

- 首頁的更新由服務決定：首頁資料帶「事件監聽器」與「動作」，網頁只照做。
- 這個帳號的首頁有 1 個計時事件。時間是載入後約 720 分鐘（12 小時），動作是 `PinotPageRefreshAction`（整頁重讀）**[不確定：時間來自 1 次載入]**。

## R1 從播放回來

- 片子：《福音戰士新劇場版：序》（83162991，電影）。在「請繼續觀賞」排的第 5 個。播放前的書籤是 245 秒（`catalog continue`）。
- 播放前的順序：82172678、81697769、81746882、81948358、83162991、83163001。

### 第 1 次：詳細視窗的播放鈕，播約 30 秒，用播放器的返回鍵

- `/title/83162991` 的詳細視窗，點 `data-uia=play-button`。幾秒後路徑變成 `/watch/<id>`。
- 播放正常：`currentTime` 從 246.1 增加到 274.0（28.9 秒），沒有錯誤。
- 點播放器的返回鍵（`data-uia=control-nav-back`）。
- 回到原本的路徑（`/title/<id>`，詳細視窗開著）。是 SPA 的路由切換，不是整頁重新載入（同一個 document）。
- 回來後的請求：
  - 0.8 秒：`UpdatePage`（GraphQL mutation）、`GET /push`、`CLCSInterstitialLolomo`。
  - 播放器的 license 釋放：`POST /nq/msl_v1/cadmium/pbo_licenses/^1.0.0/router`。
- 回來後 20 秒內，每 2 秒讀 1 次「請繼續觀賞」：順序不變。
- 書籤：245 秒 → 274 秒。

### 第 2 次：預覽卡的播放鈕，播 8 秒，用瀏覽器的上一頁

- 在 `/browse` 用排的右箭頭讓卡片進入畫面，滑鼠停在卡片上。預覽卡顯示「4 分鐘/101 分鐘」，按預覽卡的播放鈕。
- 播放正常：`currentTime` 從 275.6 到 283.1。
- `history.back()` 回到 `/browse`，同一個 document（SPA）。
- 回來後的請求：0.1 秒 `UpdatePage`、`GET /push`、`CLCSInterstitialLolomo`，0.2 秒與 1.2 秒 `pbo_licenses/router`。
- 20 秒內「請繼續觀賞」的順序不變。重新載入 `/browse`（`Page.navigate`）後，順序仍不變，83162991 仍是第 5 個。

### `UpdatePage`

- persistedQuery `d7ba2a51-1706-49cc-bd21-5e851068fa7d`，version 102。GraphQL 的 `mutation UpdatePage`，欄位是 `updatePinotPage(input: $input)`。
- `input` 的鍵：`pageId`（字串）、`pageVersion`（字串）、`actionData`（陣列，每項 `{actionId}`）。其他變數和 `GetBrowsePage` 相同（`pageSize` 40、`carouselPageSize` 18 等）。
- 回應：`data.updatePinotPage` 只有 `__typename`。查詢的寫法是：服務回 `PinotModifiedPageResponse` 時才有 `modifiedPage`（新的頁面，含 `version` 與排）。這 2 次都沒有新頁面。

### 程式的流程（bundle，函式名稱 `handleDeppActions`）

1. 首頁資料的每個頁面與排可以帶 `eventListeners`。
2. 事件發生時，執行 listener 的 `actions`：
   - `PinotPageUpdateAction`：讀快取中頁面的 `version`，送 `UpdatePage`（`pageId`、`pageVersion`、`actionData: [{actionId}]`）。回 `PinotModifiedPageResponse` 時，用 `modifiedPage` 更新畫面。回「找不到」時重建頁面。
   - `PinotPageRefreshAction`：從快取移除 `PinotDefaultBrowsePage:<pageId>`，頁面整個重讀。
3. listener 的種類（bundle 中有的）：`PinotExitPlayerEventListener`（離開播放器）、`PinotTimeoutEventListener`（到時間，欄位 `timestamp`）、`PinotServerNotificationEventListener`（服務推播，欄位 `notificationMessage`）、`PinotNrtsEventListener`、`PinotAddToPlaylistEventListener`、`PinotRemoveFromPlaylistEventListener`、`PinotRemoveFromContinueWatchingEventListener`、`PinotComponentMountEventListener`。另有其他種類，和首頁的更新無關。
4. 這個帳號 `/browse` 的頁面資料中有：`PinotExitPlayerEventListener` 1、`PinotServerNotificationEventListener` 2、`PinotComponentMountEventListener` 1、`PinotRemoveFromContinueWatchingEventListener` 1、`PinotTimeoutEventListener` 1，與 `PinotPageUpdateAction` 4、`PinotPageRefreshAction` 2。哪個 listener 配哪個動作，只確定計時事件配 `PinotPageRefreshAction` **[不確定：其他是從文字位置推測]**。
5. 首頁資料嵌在 `/browse` 的 HTML 中。首頁載入時沒有 `GetBrowsePage` 請求。

## R2 閒置

- `/browse` 在前景，用 `Emulation.setFocusEmulationEnabled` 保持焦點，30 分鐘沒有輸入。開始與結束時都是 `visible`、有焦點。
- 30 分鐘內的請求（不含影片分段）：
  - 0 秒與 1799 秒：記錄用的 `/log/www/cl/2`。
  - 1794 秒：`CLCSInterstitialProfileGate`、`useProfilesSummaryQuery`。
  - 1794～1796 秒：`licensedmanifest`（首頁大圖的預告）。
- 沒有定時的首頁請求。每 60 秒讀 1 次「請繼續觀賞」，到 1742 秒順序都不變。1802 秒時首頁的排消失，畫面是設定檔選擇。
- bundle 的常數：
  - 設定檔選擇的閒置時間 `profileIdleTimeout`：預設 30 分鐘（設定值沒有時用 30）。帳號有 2 個以上的設定檔、目前不是兒童設定檔時，關閉視窗並顯示設定檔選擇。`keydown`、`mousemove` 重設計時，30 秒最多 1 次。播放中每 60 秒重設 1 次。
  - 首頁的計時：取所有 `PinotTimeoutEventListener` 中最早的未來 `timestamp`，用 `setTimeout` 排到那個時間。這次的值是約 720 分鐘後。
  - 沒有找到首頁資料的 `ttl`、`staleTime`、`maxAge` 等固定有效時間。

## R3 分頁重新可見、重新取得焦點

- 開第 2 個分頁（about:blank）切過去。這個無頭 Chrome 的 `/browse` 分頁仍是 `visible`，有焦點，所以沒有觸發 `visibilitychange`。
  - 隱藏 60 秒後切回：只有預告影片的請求，沒有首頁的請求。
  - 隱藏 600 秒後切回：沒有請求。
- 焦點：關掉焦點模擬並送 `blur`，5 秒後打開並送 `focus`：沒有請求，順序不變。
- bundle：計時器的模組對 `visibilitychange` 與 `focus` 做同一件事：執行已經到時間的 `PinotTimeoutEventListener`，再重新排下一個。沒有到時間的事件時，不送請求。
- 結論：不確定。只有計時事件已到時間，才會在切回時更新。這次的計時是 12 小時後，所以切回時預期不更新。真實瀏覽器的背景分頁沒有實測。

## R4 其他觸發

- 在 `/browse` 點頂端列的「首頁」：沒有請求，同一個 document，順序不變。
- 首頁 → 節目 → 首頁：
  - 節目頁送 `GetBrowsePage`、`GetGenreSubgenres`、`GetGenreUnifiedEntityId`。
  - 回到首頁時沒有首頁的請求，只有預覽卡與預告的請求。
  - 「請繼續觀賞」的順序不變。
- 結論：不會更新首頁。

## 其他紀錄

- 「請繼續觀賞」的順序：R2 的頁面（01:41 載入）是 82172678、81697769、81746882、81948358。R3 的頁面（02:13 載入）中，81948358 與 81746882 互換了。這段時間 qa 沒有播放這 2 部，變化的原因 **[不確定]**。
- `catalog continue`（omniplay 的 API）與網頁的順序不同：API 是 82172678、81746882、81948358、83162991…，網頁的第 2 個是 81697769。

## license 與書籤

- 網頁版播放 2 次（合計約 37 秒）。每次離開播放器都有 `pbo_licenses/router` 請求（網頁的釋放流程）。之後 9336 停在 `about:blank`，沒有播放中的分頁。
- omniplay 在這次租約中沒有播放。
- 書籤：《福音戰士新劇場版：序》（83162991）245 秒 → 274 秒（第 1 次）→ 282 秒（第 2 次）。其他片子沒有播放。
