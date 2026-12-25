# Y-HOME-CHIPS-OBS：網頁版首頁的分類標籤列（qa，含 DEF-YT-HOME-MORE 的記錄項目）

- 日期：2026-12-26 00:05～00:20（台北）。
- 瀏覽器：lead 開的 9337（`yt-test/chrome`，已登入）與 9338（`yt-test/anon-fresh`，全新，未登入）。
- 方式：
  - 用 CDP 讀 `ytInitialData`。
  - 在頁面內掛 `fetch`，原樣轉送，讀 `/youtubei/v1/browse` 的回應。
  - 用 CDP Network 讀請求 body 的鍵名。body 是 gzip，在記錄程式內解開後只取鍵名。
  - 標籤用滑鼠事件點第 2 個。
- 只記 renderer 名稱、路徑、個數、布林值、固定名稱（`targetId`、`style`、`slot`）。不記 token、continuation 的值、cookie、影片標題、頻道名稱。
- 路徑的陣列寫成 `[]`。

## 1. 已登入的首頁（9337）

### 標籤列

- 位置：`ytInitialData.contents.twoColumnBrowseResultsRenderer.tabs[0].tabRenderer.content.richGridRenderer.header.feedFilterChipBarRenderer`。
- 不在卡片的陣列裡。卡片在同一個 `richGridRenderer` 的 `contents`。
- `feedFilterChipBarRenderer` 的鍵：`contents`、`trackingParams`、`nextButton`、`previousButton`、`styleType`。
- 每個標籤是 `contents[]` 裡的 `chipCloudChipRenderer`。
- 標籤數量：每次載入不同，3 次是 21、20、18 個。
- 網頁的元素是 `yt-chip-cloud-chip-renderer`，數量和回應相同。

### 「全部」怎麼標示選中

- 第 1 個標籤的文字是「All」。測試瀏覽器的介面語言是英文。
- 回應：
  - 只有第 1 個有 `isSelected: true`。
  - 它沒有 `navigationEndpoint`。鍵是 `style`、`text`、`trackingParams`、`isSelected`。
- 其他標籤：
  - 沒有 `isSelected` 這個鍵。
  - 有 `navigationEndpoint.continuationCommand`，子鍵是 `token`、`request`、`command`、`invalidationGroupId`。
  - 其中 1 個另外有 `targetId`。
- 所有標籤的 `style` 都是 `STYLE_HOME_FILTER`。
- 網頁：選中的元素有 `selected` 屬性。點第 2 個之後，`selected` 移到第 2 個。

### 點 1 個標籤

- 請求：`POST /youtubei/v1/browse`，body 用 gzip。
- body 的鍵只有 `context`、`continuation`。沒有 `browseId`，也沒有 `params`。
- 所以點標籤是用標籤的 `continuationCommand.token` 送續載請求，不是換 `browseId`。
- 回應：
  - 頁面網址不變，還是 `/`。
  - 頂層鍵：`responseContext`、`header`、`trackingParams`、`onResponseReceivedActions`、`frameworkUpdates`。
  - `header` 是 `feedTabbedHeaderRenderer`。回應裡沒有新的標籤列。
  - 動作：1 個 `reloadContinuationItemsCommand`，`targetId` 是 `browse-feedFEwhat_to_watch`，`slot` 是 `RELOAD_CONTINUATION_SLOT_BODY`。

| 次 | `continuationItems` | 最後 1 項是 `continuationItemRenderer` | 回應裡的 `continuationCommand` |
|---|---|---|---|
| 第 1 次 | `richItemRenderer` 24、`continuationItemRenderer` 1 | 是 | 有（沒有記個數） |
| 第 2 次 | `richItemRenderer` 14、`richSectionRenderer` 3 | 否 | 0 |

- 2 次點的都是「第 2 個標籤」。2 次載入的標籤不同，所以內容可能不是同一個分類。
- 第 2 次的回應沒有續載的 token，點了這個標籤後往下捲不會再載入。

## 2. 未登入的首頁（9338，全新設定檔）

- `ytInitialData` 裡沒有 `feedFilterChipBarRenderer`，也沒有 `chipCloudChipRenderer`。
- 網頁沒有 `yt-chip-cloud-chip-renderer`，也沒有卡片（`ytd-rich-item-renderer` 0 個）。
- `LOGGED_IN` 是 false。所以沒有標籤可以點。
- 和 `docs/qa/Y-ANON-OBS.md` 一致：全新未登入的首頁一開始只有提示，沒有卡片。

## 3. omniplay 現在的首頁 log

- `reply renderers=[…]` 只列前 8 名，看不到 `feedFilterChipBarRenderer`。
- 未登入時的首頁回應有 `feedNudgeRenderer`、`richGridRenderer`、`richSectionRenderer`、`tabRenderer`、`twoColumnBrowseResultsRenderer`。

## 4. DEF-YT-HOME-MORE 要的項目（9337，已登入）

### 4.1 首頁第 1 個回應

網頁的第 1 個回應在原始碼裡（`ytInitialData`），不是另外的 `browse` 請求。

- `richGridRenderer` 的直接子鍵：`contents`、`trackingParams`、`header`、`targetId`、`reflowOptions`、`layoutSizing`。
- 標籤列：有 `header.feedFilterChipBarRenderer`。這次有 18 個 `chipCloudChipRenderer`，其中 17 個有 `navigationEndpoint.continuationCommand`，第 1 個「All」沒有。
- `richGridRenderer.contents`：27 項，`richItemRenderer` 24、`richSectionRenderer` 2、`continuationItemRenderer` 1。最後 1 項是 `continuationItemRenderer`。
- 整個回應的 `continuationCommand`：18 個。

| 路徑 | 個數 |
|---|---|
| `.contents.twoColumnBrowseResultsRenderer.tabs[].tabRenderer.content.richGridRenderer.contents[].continuationItemRenderer.continuationEndpoint.continuationCommand` | 1 |
| `.contents.twoColumnBrowseResultsRenderer.tabs[].tabRenderer.content.richGridRenderer.header.feedFilterChipBarRenderer.contents[].chipCloudChipRenderer.navigationEndpoint.continuationCommand` | 17 |

### 4.2 往下捲的續載回應（3 次）

| 次 | 動作與順序 | `targetId` | `continuationItems` | 最後 1 項是 `continuationItemRenderer` |
|---|---|---|---|---|
| 1 | `appendContinuationItemsAction`，再 `adsControlFlowOpportunityReceivedCommand` | `browse-feedFEwhat_to_watch`（第 2 個動作沒有） | `richItemRenderer` 25、`continuationItemRenderer` 1 | 是 |
| 2 | `appendContinuationItemsAction` | `browse-feedFEwhat_to_watch` | `richItemRenderer` 24、`continuationItemRenderer` 1 | 是 |
| 3 | `appendContinuationItemsAction` | `browse-feedFEwhat_to_watch` | `richItemRenderer` 24、`continuationItemRenderer` 1 | 是 |

- 3 次的 `continuationCommand` 都是 1 個，路徑是 `.onResponseReceivedActions[].appendContinuationItemsAction.continuationItems[].continuationItemRenderer.continuationEndpoint.continuationCommand`。
- 續載回應裡沒有標籤列。

### 4.3 點 1 個標籤的回應

見第 1 節的「點 1 個標籤」。動作是 `reloadContinuationItemsCommand`，不是 `appendContinuationItemsAction`。

### 4.4 搜尋與訂閱的第 1 個回應

2 個都在原始碼裡（`ytInitialData`）。搜尋用「Sintel」。

| 頁 | `continuationCommand` 個數 | 路徑與個數 |
|---|---|---|
| 搜尋 | 6 | `.contents.twoColumnSearchResultsRenderer.primaryContents.sectionListRenderer.contents[].continuationItemRenderer.continuationEndpoint.continuationCommand`：1。`.header.searchHeaderRenderer.chipBar.chipCloudRenderer.chips[].chipCloudChipRenderer.navigationEndpoint.continuationCommand`：5 |
| 訂閱 | 1 | `.contents.twoColumnBrowseResultsRenderer.tabs[].tabRenderer.content.richGridRenderer.contents[].continuationItemRenderer.continuationEndpoint.continuationCommand`：1 |

- 搜尋也有標籤列，renderer 是 `chipCloudRenderer`，位置在 `header.searchHeaderRenderer.chipBar`。這和首頁的 `feedFilterChipBarRenderer` 不同。
- 首頁和搜尋的標籤都有 `continuationCommand`。用 `continuationCommand` 找續載 token 時，要分開標籤的與卡片的。卡片的續載 token 在 `continuationItemRenderer` 底下。
