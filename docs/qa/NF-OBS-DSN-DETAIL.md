# qa 觀察：Disney+ 詳細頁（第 78～80 項）

- **日期：** 2026-12-24 23:16～23:20
- **租約：** NF-OBS-DSN-DETAIL（Disney+，lead 核准），23:20 歸還。不播放。
- **網頁：** 9336 的 Chrome 開在 `tools/headless.sh` 裡，經 CDP 讀網路回應。用網址直接開詳細頁，不點海報。做完回到 `about:blank`，用 `/json/close` 關分頁，沒有登出，沒有切換設定檔。
- **記錄規則：** 只記鍵名、型別、數量與標記類的值（畫質標記、`heading`、`style.name`）。不記 header、token、cookie、帳號資料，不截圖。自我掃描（`eyJ`、`Bearer`、`@`、網址）0 筆。
- **對象：** 電影 1 部（`entity-0007d7a0-…`），影集 3 部（`entity-0185e7db-…`、`entity-044bf30e-…`、`entity-93d59aa6-…`）。

## 結論

- 詳細頁的請求是 `GET disney.api.edge.bamgrid.com/explore/v1.21/page/entity-<uuid>`，查詢鍵 `disableSmartFocus`、`enhancedContainersLimit`、`limit`。
- 上映年份只有 `releaseYearRange.startYear`，型別是字串。沒有完整上映日期的欄位。
- 畫質與音效標記在 `metastringParts.audioVisual.flags[]`，每項 3 個鍵：`value`、`tts`、`imageId`。
- `credits[]` 在 `details` 容器的 `visuals` 裡，每組 2 個鍵：`heading`、`items[]`。沒有表示角色種類的鍵，只能靠 `heading` 的文字分組。
- `standard_art` 容器在 `getPage` 回應中已經有卡片（電影：8 張）。捲到底沒有送新的請求。
- 片單的加入與移除：網頁版送的是 `POST /envelope`（事件），不是 GraphQL。
- 這次網頁版的設定檔看影集時，3 部的詳細頁都有 `restriction`，沒有容器。影集的 `credits[]` 與 `standard_art` 沒有觀察到。

## 第 78 項：`getPage` 回應

| 項目 | 電影 | 影集 |
|---|---|---|
| 頁面 | `data.page`：`type` 是 `page`，`style.name` 是 `details_standard` | 同左 |
| `data.page.visuals` 的鍵 | `metastringParts` 等 | `title`、`artwork`、`metastringParts`、`restriction` |
| `metastringParts` 的鍵 | `genres`、`audioVisual`、`ratingInfo`、`releaseYearRange`、`runtime` | `genres`、`audioVisual`、`ratingInfo`、`releaseYearRange`、`seasonsAvailable`（字串） |
| `releaseYearRange` | `startYear`（字串）。`details` 容器裡另有 1 份：`label`（字串）、`startYear`（字串） | `startYear`（字串） |
| `ratingInfo` | 鍵 `rating`（物件）、`advisories`（陣列）。`details` 容器裡多 1 個 `label`（字串） | `rating`、`advisories` |
| `ratingInfo.advisories[]` | 0 項（所有位置都是 0） | 0 項 |
| 上映日期的欄位 | 名稱含 release、date、year、premier 的鍵只有 `releaseYearRange` 與 `startYear` | 同左 |

### `metastringParts.audioVisual`

- 結構：`audioVisual.flags[]`，每項是 `{value: 字串, tts: 字串, imageId: 字串}`。
- 電影的 `value`（12 項，照回應的順序）：`three_dimensional`、`uhd`、`hd`、`imax_enhanced`、`dolby_vision`、`hdr_10_plus`、`hdr_10`、`dolby_atmos`、`dts_x`、`dolby_51`、`closed_captions`、`audio_description`。
- 影集的 `value`：`hd`、`dolby_51`、`closed_captions`、`audio_description`。另 1 部只有 `hd`、`closed_captions`。
- `tts` 是畫面的念法。例如：
  - `hd`：「高畫質」。`uhd`：「4K 超高畫質」。
  - `dolby_51`：「5.1」。`closed_captions`：「字幕 / 隱藏式字幕」。`audio_description`：「口述影像」。
- 類似影片的卡片（`containers[].items[].visuals.metastringParts`）沒有 `audioVisual`。

### `credits[]`（電影）

- 位置：`data.page.containers[]` 中 `type` 是 `details`（`style.name` 是 `movie_details_container_style`）的 `visuals.credits[]`。
- 2 組，順序如下：

| 順序 | `heading` | 鍵 | `items[]` 每項的鍵 |
|---|---|---|---|
| 1 | `導演：` | `heading`（字串）、`items`（陣列，1 項） | `displayText`（字串） |
| 2 | `主演：` | `heading`（字串）、`items`（陣列，6 項） | `displayText`（字串） |

- 沒有表示角色種類的鍵（例如 `role`、`type`）。`heading` 的文字帶全形冒號。

### 影集

- 3 部的 `data.page.visuals` 都有 `restriction`（鍵 `iconType`、`message`，都是字串）。頁面有 `details-restriction` 與 `icon-play-disabled`。
- 回應沒有 `containers`。所以影集的 `credits[]`、`details` 容器、類似影片都沒有觀察到。
- 原因推測：網頁版目前的設定檔有分級限制，擋下這 3 部影集 [不確定]。照條件不切換設定檔。

## 第 79 項：`standard_art` 容器（電影）

- `getPage` 回應的 `data.page.containers[]`（5 個）：

| `style.name` | `type` | `items[]` |
|---|---|---|
| `standard_art` | `set` | 8 |
| `standard_compact_list` | `set` | 9 |
| `standard_compact_list` | `set` | 2 |
| `movie_details_container_style` | `details` | 沒有 `items` |

- `standard_art` 容器的鍵：`type`、`id`、`style`、`actions`、`visuals`、`items`、`infoBlock`、`pagination`、`refresh`、`params`、`cursorPagination`。
- `items[]` 不是空的（8 張）。捲到底（8 次，每次 1200 px）沒有送新的 `page` 或 `set` 請求。
- 捲動時的請求只有靜態檔與設定（`pcs.bamgrid.com`）。

## 第 80 項：加入與移除片單

- 片子：電影 `entity-0007d7a0-…`。觀察前 `personalization.userState` 只有 1 個鍵 `inWatchlist`，值是 false。按鈕是 `add-to-watchlist-button`。
- 只做 1 組加入與移除。

| 步驟 | 請求 | 本文 | 回應 | 按鈕 |
|---|---|---|---|---|
| 加入 | `POST disney.api.edge.bamgrid.com/envelope`，狀態 200 | 陣列，每項：`data`（`action_info_block`、`page_info_block`、`event_type`、`event_occurred_timestamp`，都是字串）、`datacontenttype`、`subject`、`source`、`type`、`schemaurl`、`id`、`time`（都是字串） | 陣列，每項：`eventId`（字串）、`status`（字串）、`error`（null）、`retriesExhausted`（null） | 變成 `remove-from-watchlist-button` |
| 移除 | 同上，`POST /envelope`，狀態 200 | 同上 | 同上 | 變成 `add-to-watchlist-button` |

- 2 次都沒有 GraphQL 或 `explore` 的請求。加入後另有 `pcs.bamgrid.com` 的設定請求與播放器程式檔的下載（沒有播放）。
- 結束：重新載入詳細頁，`inWatchlist` 是 false，按鈕是 `add-to-watchlist-button`。片單和觀察前相同。
- 沒有記 `event_type`、`type` 的值（本文只記鍵名與型別）。片單的寫入走事件的 `action_info_block`，是不是只有這 1 個請求，這次只看 bamgrid 的主機 [不確定]。

## 給 sa 與 lead

- sa（REQ-UX-092～094）：上映年份用 `releaseYearRange.startYear`（字串）。標記用 `audioVisual.flags[].value`。`credits[]` 只有 `heading` 可以分組，順序是導演、主演。`standard_art` 的卡片在 `getPage` 裡已經有，不用另外送請求。
- lead（第 80 項，決定 74）：網頁版的片單寫入是 `POST /envelope` 的事件，本文帶 `action_info_block`。要用同樣的方式時，要決定是否送這種事件。`event_type` 的值要另外觀察。
- 影集的部分要換 1 個看得到影集的設定檔才能補，要 lead 決定。
