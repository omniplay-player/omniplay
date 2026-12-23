# UX-HOME-REFRESH：首頁的更新時機照網頁版

來源：REQ-UX-089（`docs/requirements/ux-flow.md`）、`docs/qa/NF-OBS-REFRESH.md`、lead 決定 164。

網頁版首頁沒有定時重讀。首頁資料帶事件（`eventListeners`），事件發生時由服務決定要不要換新頁面。omniplay 照這個機制做，不自己加重讀時機。現有的 4 種重讀時機（啟動、切換設定檔或加入服務、重新登入、重試）不變。

## 事件解析（`src/catalog_pinot.rs`）

`PinotPage.meta`（`PageMeta`）在讀首頁資料時一起解析。事件來自頁面與各排的 `eventListeners`。

| 欄位 | 來源 | 用途 |
|---|---|---|
| `version` | 頁面的 `version`（字串或數字） | `UpdatePage` 的 `pageVersion` |
| `exit_action` | 第 1 個 `PinotExitPlayerEventListener` 的動作 id | `UpdatePage` 的 `actionId` |
| `timeouts_ms` | 每個 `PinotTimeoutEventListener` 的 `timestamp`（Unix 毫秒） | 計時 |

- 動作 id：先找 `actions` 中的 `PinotPageUpdateAction`，再找任何有 `actionId`（或 `id`）的動作，最後找 listener 自己的 `actionId`。
- `timestamp`：數字或數字字串。小於 10^11 當作秒，換成毫秒。
- **[不確定]** qa 只記了型別名稱，沒有記動作 id 與頁面版本的欄位名稱，也沒有記 `timestamp` 的格式。欄位名稱與格式是推測。讀不到時，這個事件不存在，不送請求，不印 log。要由 qa 實測確認（REQ 驗收 (10)）。
- 沒有版本或沒有動作 id：`can_update()` 是 false，播放後不送 `UpdatePage`。
- 其他 listener（`PinotServerNotificationEventListener` 等）不讀。

## `UpdatePage`

- GraphQL mutation，persistedQuery `d7ba2a51-1706-49cc-bd21-5e851068fa7d`，version 102，operationName `UpdatePage`。
- `variables.input`：`pageId`、`pageVersion`、`actionData`（`[{actionId}]`）。
- 其他變數：和 `FetchMoreSections` 共用的網頁版常數（`pageSize` 40、圖片參數等），加 `carouselPageSize` 18、`sectionCount` 8。**[不確定]** 網頁版 `GetBrowsePage` 的變數沒有完整記錄，這 2 個值照 `docs/qa/NF-OBS-REFRESH.md`。
- 標頭和 `FetchMoreSections` 相同，不經過重試：失敗就是失敗，1 次請求。
- 回應 `data.updatePinotPage`：
  - 有 `modifiedPage`：換排（下節）。
  - `__typename` 含 `NotFound`：整頁重讀（網頁版這時重建頁面）。**[不確定]** 型別名稱是推測。
  - 其他：不變。
  - `errors` 或非 200 或網路錯誤：`error`。

## 換排（`Catalog::apply_modified`）

- `modifiedPage.sections` 中的排，依 section id 換掉首頁資料中同 id 的排。id 不在首頁資料的排不處理。沒有換到任何排：`unchanged`。
- 新排的卡片照首頁的做法讀標題與海報（Falcor `videos`，1 次請求），前 `per_row` 張。
- 換掉的排：該排的分頁快取（`rows`）與卡片詳細資料快取（`details`、`modals`）一起清掉。頁面版本更新成 `modifiedPage.version`，下次 `UpdatePage` 用新版本。
- 世代（`generation`）不變，其他排的 `RowId` 仍有效。

## 整頁重讀（`Catalog::reload_page`）

計時事件與「找不到」使用。讀 `/browse`，成功後才換掉首頁快取、Pinot 排與卡片詳細資料快取，世代加 1。讀取失敗時，原本的首頁資料放回去（世代不變，舊的排仍有效），回傳錯誤，畫面不動。

## 畫面（`src/browse.rs`）

新的工作 `Job::PageUpdate { service, event }`，回覆 `Reply::PageUpdate(Res<PageUpdate>)`。`Job::kind` 是獨立的值，有自己的 lane（每個服務 1 條），和首頁讀取不排在同一條。世代（`Slot::Home`）和首頁共用：之後送出的首頁讀取會讓它的回覆被丟掉。

`PageUpdate` 有 3 種：

| 結果 | 畫面 | log 的 `result` |
|---|---|---|
| `Unchanged` | 不動 | `unchanged` |
| `Modified(home)` | 只換 `home.rows` 的排（同 list id） | `modified` |
| `Reloaded(home)` | 換這個服務的全部排（計時、找不到） | `modified` |
| 錯誤 | 不動 | `error` |

### 焦點與捲動位置

- 垂直捲動位置不變。換排不改排高，不呼叫捲動。`Reloaded` 沿用 `set_rows` 的錨點。
- `Modified`：
  - 焦點所在的排被換掉：焦點留在原本那張卡片（用片子 id 比對）。卡片不在新的排：焦點移到同一排的第 1 張（`col` 0、`left` 0）。
  - 其他被換掉的排：`col` 0、`left` 0。
  - 焦點所在的排沒被換：焦點不動。
- `Reloaded`：卡片 id 的順序和重讀前相同的排，保留 `col` 與 `left`。焦點所在的排，規則同 `Modified`。焦點的排 list id 不在新資料時，焦點用 `set_rows` 原本的算法（同位置、不超出範圍）。
- 換排後 `home_current` 照常執行：清掉卡片詳細資料快取（`card_meta`）與目前集數（`cur`），「繼續觀賞」排重新讀目前集數。

### 觸發時機（`App`）

| 事件 | 時機 | 條件 |
|---|---|---|
| `ExitPlayer` | 離開播放，回到選片畫面或詳細頁（`end_play`，`AfterClose::Back`，沒有下一集） | 首頁資料有 exit-player 事件與版本 |
| `Timeout` | 到時間（每一幀檢查 `page_timers`） | 目前在選片畫面（`Mode::Browse`） |

- 每次首頁或 `PageUpdate` 回覆成功後，`App::sync_events` 重讀事件（`Source::page_events`，不送請求），更新 `PageTimer { exit_player, timeout_at }`。`timeout_at` 是現在加上最早的未來時間。
- 播放中到時間：`page_timers` 在 `Mode::Browse` 以外不動。回到選片畫面時，`page_after_play` 發現到時間，只送 `Timeout`，不送 `UpdatePage`（整頁重讀取代）。
- 播放下一集（`next`）：不在這一輪送。最後 1 集結束回到選片畫面時才送。
- 預告片結束：不送（預告片不是播放，沿用現有流程）。
- 重讀失敗：`timeout_at` 已清掉，不再重試，直到下一次首頁成功。這避免失敗時每一幀重送。
- 不做：閒置回設定檔選擇、取得焦點時重讀、點「首頁」重讀、其他事件。這些沒有程式碼。
- Disney+：`Source::page_events` 預設沒有事件，`update_page` 預設不變。

## 本機進度（REQ-UX-089 (7)，決定 168 第 2 點）

離開播放回到選片畫面或詳細頁時，不等服務，用本機已知的停止位置更新首頁（`Model::local_progress`，在 `end_play` 呼叫，早於 `after_play` 與 `UpdatePage`）。

- 停止位置：`PlayReport::last()`，播放器最後一次回報的位置與是否播完。第 1 個畫格前就結束的播放沒有位置，不更新。播放失敗不更新。下一集接著播的輪次不更新。預告片不更新。
- 只有 Netflix（`req.title.service`）。Disney+ 不做。
- 看完：`start_position_s(位置, 無, 片長)` 是 0，或播到結尾。進度條畫滿（書籤 = 片長）。位置不到 1 秒且沒播完：不更新（0 會被當成看完）。
- 首頁所有排中這部片的卡片：書籤與片長改成停止位置。影集用剛播的這一集：片長是該集的片長，卡片的季、集、集名（`cur`）改成該集。集資料來自已載入的詳細頁。
- 「請繼續觀賞」排（`continueWatching`）：這部片移到第 1 位。不在排中時插入第 1 位，`length` 加 1。沒有這一排：不新增，`row=none`。
- 焦點與捲動：該排的 `col` 留在同一張卡片（卡片往後移 1 位時 `col` 跟著加 1），`left` 不超過 `col`。垂直捲動不動。
- 服務的資料之後取代本機的：`UpdatePage` 的 `modifiedPage` 換掉同 id 的排、整頁重讀換全部排。`UpdatePage` 沒有 `modifiedPage` 或失敗時，本機的更新留著。沒有離開播放器事件時照做。
- 測試：`browse::tests::local_progress_moves_inserts_and_fills`、`local_progress_replaced_by_service_rows`。

## log

3 種格式，沒有排名稱：

```
[netflix] page update event=exit-player result=<modified|unchanged|error>
[netflix] page refresh event=timeout
[netflix] home progress local pos=<秒> watched=<0|1> row=<moved|inserted|none>
```

- `page update` 在回覆時印（要有 `result`）。
- `page refresh` 在送出時印。重讀失敗不另外印。
- 目錄層（`Catalog`）對 `UpdatePage` 不印行，也不重試，所以失敗時 log 只有 `result=error` 這 1 行。

## 假資料（`tests/fixtures/browse/config.json`）

```json
"page_events": {"exit_player": true, "timeout_s": 3600},
"update_page": {"context": "continueWatching", "items": ["<片子 id>", ...]}
```

- `page_events.exit_player`：假資料有離開播放器的事件。預設資料是 true。
- `page_events.timeout_s`：計時事件在最近一次首頁讀取後幾秒。預設 3600。
- `update_page`：`UpdatePage` 的假回應有 `modifiedPage`，第 1 個 `context` 相符的排換成 `items`。沒有這個鍵：回應沒有 `modifiedPage`。
- `fail` 的 op `update`：讓 `UpdatePage` 失敗。例如 `{"op": "update", "from_s": 0, "to_s": 3600}`。

## 驗收對應

| 驗收 | 測試 |
|---|---|
| (1) 播放回來送 1 次，unchanged | `browse::tests::page_update_unchanged`、`page_after_play_picks_the_event`；`tools/headless.sh` 實測 |
| (2) modified，順序與焦點 | `browse::tests::page_update_modified` |
| (3) 詳細頁播放後 | 同 (1)，事件在 `end_play`，不分頁面 |
| (4) 計時，快取清掉 | `browse::tests::page_refresh_timeout`、`catalog::tests::update_page_reload` |
| (5) 播放中到時間 | `browse::tests::page_after_play_picks_the_event`、`page_timer_fires_in_browse_only` |
| (6) 沒有事件 | `catalog::tests::page_events_of_the_home`、`page_after_play_picks_the_event` |
| (7) 失敗 | `browse::tests::page_update_error`、`catalog::tests::update_page_error` |
| (8) 焦點、首頁按鈕、節目頁 | 沒有程式碼路徑；實測確認 log 沒有 `page update`、`page refresh` |
| (9) 請求的鍵 | `catalog_pinot::tests::update_page_request_keys` |
| (10) Netflix 實測 | qa |
