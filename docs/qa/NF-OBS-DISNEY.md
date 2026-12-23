# qa 觀察：NF-OBS-DISNEY（Disney+ 網頁版）

- **日期：** 2026-12-24 05:38～05:49
- **租約：** NF-OBS-DISNEY（`--service disney`），已歸還。
- **方式：** lead 開在使用者桌面的 9336 視窗，經 CDP 操作。選第 1 個沒有 PIN 的設定檔（第 3 個）。第 1、2 個有鎖頭圖示。不播放，沒有開播放頁。做完回到 `about:blank`，沒有登出，視窗由 lead 關。
- **記錄規則：** 只記主機、路徑、查詢參數的鍵名、欄位名稱與型別、數量。不記人名、片名、類型名稱與參數值。不截圖。
- **語系：** 網址的字首是 `/zh-hant/`。

## 結論

| 項目 | 結論 |
|---|---|
| 第 13 項：還沒上線的集 | 欄位存在：集的 `visuals.isUnavailable`（boolean）。看過的 62 部片中，有集清單的全部集都是 `false`，沒有找到還沒上線的集。畫面與上線文字：不確定 |
| 第 68 項（L）連結 | 不可行（點選）。詳細頁「詳細資料」分頁的演員、類型都是純文字，沒有連結，資料也沒有 id。替代來源：搜尋 [不確定] |
| 第 68 項（A）動畫 | 詳細頁是另一頁，不是彈出視窗。沒有放大的動畫，只有淡入 |
| 第 68 項（N）頂端列 | 6 項：首頁、我的片單、電影、影集、原創系列、搜尋 |

## 請求（共用）

- 主機：`disney.api.edge.bamgrid.com`。
- 頁面：`GET /explore/v1.21/page/<頁面 id>`，查詢鍵 `disableSmartFocus`、`enhancedContainersLimit`、`limit`。頁面 id 有 2 種字首：`page-`（分類頁）、`entity-`（詳細頁）。
- 排：`GET /explore/v1.21/set/<id>`，查詢鍵 `layoutId`、`limit`、`pageId`、`pageResolutionId`、`pageStyle`、`setResolutionId`、`setStyle`、`skipEligibilityCheck`。「因為你看過」類的排另有 `bywSeedEntityId`、`entity_id`、`entity_type`。
- 詳細頁另送 `POST /explore/v1.21/userState`。
- 搜尋：`GET /explore/v1.21/search`，查詢鍵 `query`。

## 第 13 項：還沒上線的集

- 詳細頁的回應：`data.page.containers[]` 中 `type` 是 `episodes` 的容器（`style.name` 是 `standard_episodic_style`）。
  - `seasons[]`：`id`、`visuals.name`、`visuals.episodeCountDisplayText`、`items[]`、`pagination`（`hasMore`、`hasPrev`、`currentOffset`、`totalCount`）、`cursorPagination`（`previous`、`next`）。
  - 集（`items[]`）：`visuals.episodeNumber`、`visuals.seasonNumber`（都是字串）、`visuals.episodeTitle`、`visuals.durationMs`（數字）、`visuals.metastringParts.runtime.runtimeMs`、`visuals.description`、`visuals.isUnavailable`（boolean）、`actions[]`（`type`、`resourceId`、`availId`、`deeplinkId`、`contentId`）。
- 判斷還沒上線的欄位推測是 `visuals.isUnavailable` [不確定]：看過的集都是 `false`。
- 樣本：「原創系列」頁的 61 部，加「影集」頁 1 部，共 62 部（含電影，電影沒有集清單）。有集清單的，全部集都是 `isUnavailable: false`。
- 沒有看到上線日期或上線文字的欄位。Disney+ 可能不列出還沒上線的集 [不確定]。
- 分頁：1 季的集數多於回應中的集時，`pagination.hasMore` 是 `true`。例如 1 季 22 集，回應有 15 集。第 2 季以後的季，`items` 可能是空的或只有一部分，`hasMore` 是 `true`。
- 集的連結是 `/zh-hant/play/<id>`（播放頁），本次沒有點。

## 第 68 項（L）連結

- 影集的詳細頁有 4 個分頁（`details-page-tab`）。「詳細資料」分頁的元素：`details-tab-title`、`details-tab-description`、`details-tab-release-date`、`details-tab-genre`、`details-tab-rating`、`details-tab-av-badges`、`details-tab-credits`。
- 這個分頁沒有 `a`，沒有 `button`，文字的游標不是手形。演員、導演、類型都不能點。
- 資料：`type` 是 `details` 的容器（`series_details_container_style`）。
  - `visuals.credits[]`：`heading`、`items[]`，項目只有 `displayText` 1 個鍵，沒有 id。
  - `visuals.genres.values[]`：字串陣列，沒有 id。
- 替代來源 [不確定]：取「詳細資料」中 1 個名稱，在搜尋頁輸入（不記名稱）。送 1 次 `GET /explore/v1.21/search?query`，畫面有 9 個結果，`pagination.hasMore` 是 `false`。結果和這個人有沒有關係，沒有確認。
- 電影的詳細頁：沒有做。在「電影」頁點卡片時沒有換頁，租約時間內沒有再試。

## 第 68 項（A）動畫

- 點卡片：卡片有 `transform` 300 ms `ease-out` 與 `opacity` 300 ms `ease` 的轉場，推測是按下或停留的效果 [不確定]。
- 換到詳細頁的 `/browse/entity-<id>`（整頁，不是彈出視窗）。載入中有 800 ms `linear` 的轉圈動畫。載入後多個元素用 `opacity` 200 ms `ease-in-out` 淡入。
- 返回（`history.back()`）：回到上一頁，只有 800 ms 的轉圈動畫，沒有縮回的動畫。

## 第 68 項（N）頂端列

| 項目 | 路徑 | 版面 | 排數與數量 | 捲動時載入更多 |
|---|---|---|---|---|
| 首頁 | `/home` | 多排 | 一開始 5 排、64 張卡片 | 有：捲動後 38 排、507 張，期間另送多次 `set` |
| 我的片單 | `/browse/watchlist` | 不確定 | 0 張（只送 `page`） | 不確定 |
| 電影 | `/browse/movies` | 格狀（`set-grid`），上方有 17 個分頁（類型） | 31 張 | 沒有看到新的請求。頁尾有 `grid-pagination-spy` [不確定] |
| 影集 | `/browse/series` | 格狀，11 個分頁 | 7 張 | 沒有看到新的請求 |
| 原創系列 | `/browse/originals` | 多排 | 6 排、64 張 | 沒有 |
| 搜尋 | `/browse/search` | 輸入框加格狀結果 | － | － |

## 沒有做的項目

- 電影的詳細頁與它的「詳細資料」分頁。
- 還沒上線的集的畫面（沒有樣本）。
