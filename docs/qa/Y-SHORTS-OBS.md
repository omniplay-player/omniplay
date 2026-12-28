# qa：Y-SHORTS-OBS（YouTube 首頁的 Shorts 區塊，網頁版觀察）

- 日期：2026-12-29
- 方法：用 `tools/cred_browser.py open youtube` 開 9337（headless，已登入的 YouTube 測試設定檔）。看完用 `close 9337` 關閉。
- 讀法：`Page.navigate` 到首頁。`Runtime.evaluate` 只讀 `ytInitialData` 與 DOM。用 `Emulation.setDeviceMetricsOverride` 設 2 種視窗：1920x1080 與 1280x720。為了載入 DOM，頁面往下捲到 6000 px，再捲回頂端。
- 沒有點卡片，沒有播放，沒有截圖。
- 記錄程式寫檔前先過濾。只記鍵名、型別、數量、尺寸、介面文字。不記 cookie、token、`trackingParams`、網址的值與影片標題。
- 介面語言是英文（`views`、`New`、`play Short`）。

## 1. 位置

`richGridRenderer.contents` 的順序（`S` 是 `richSectionRenderer` 的 `richShelfRenderer`，`ad` 是 `adSlotRenderer`，其他是 `lockupViewModel` 的一般影片）：

| 視窗 | 每列影片數 | 第 1 個 Shorts | 第 2 個 Shorts | 清單長度 |
|---|---|---|---|---|
| 1920x1080 | 3 | 第 3 項（`rowIndex=1`） | 第 13 項（`rowIndex=5`） | 26 項，最後 1 項是 `continuationItemRenderer` |
| 1280x720 | 3 | 第 2 項（`rowIndex=1`） | 第 6 項（`rowIndex=3`） | 27 項，最後 1 項是 `continuationItemRenderer` |

- 項目編號從 0 開始。`rowIndex` 從 0 開始。
- DOM 的列（照每個元素的上緣分組）：
  - 1920x1080：第 1 列是 3 部影片，第 2 列是 Shorts，第 3 到 5 列是影片，第 6 列是第 2 個 Shorts。
  - 1280x720：第 1 列是 1 個廣告與 2 部影片，第 2 列是 Shorts，第 3 列是影片，第 4 列是第 2 個 Shorts。
- Shorts 區塊佔 1 整列。前後都是一般影片的列。
- 第 1 頁有 2 個 Shorts 區塊。2 次開啟的位置不同，`rowIndex` 跟著改變。接續頁（continuation）沒有看。

## 2. 卡片數、比例、標題列

| 項目 | 1920x1080 | 1280x720 |
|---|---|---|
| 區塊的矩形 | x=256，寬 1633，高 656 | x=88，寬 1161，高 514 |
| 資料的卡片數（`contents`） | 9 | 9 |
| 畫面的卡片數 | 5 | 5 |
| 卡片（寬 x 高） | 311x544 | 216x402 |
| 縮圖（寬 x 高） | 311x466 | 216x324 |
| 卡片的左緣 | 264、591、917、1244、1570 | 96、328、560、793、1025 |
| 卡片間距 | 16 | 16 |

- 縮圖比例是 2:3（311x466、216x324）。圖檔的 `sources` 有 2 個：405x720（9:16）與 405x608（2:3）。畫面載入的圖是 405x720，裁成 2:3 顯示。縮圖的圓角是 `0px`。
- `isTruncated=true`，`isExpanded=false`：9 張只顯示 5 張。畫面上沒有「顯示更多」的按鈕。
- CSS 變數：`--ytd-rich-grid-items-per-row` 是 3，`--ytd-rich-grid-slim-items-per-row` 是 5。
- DOM 的卡片元素是 `ytm-shorts-lockup-view-model-v2`。
- 標題列：
  - 文字是 `Shorts`（`richShelfRenderer.title`），20px，粗細 600。
  - 左邊有圖示，`icon.iconType` 是 `YOUTUBE_SHORTS_BRAND_24`。
  - 右邊有 1 個選單按鈕，`aria-label` 的開頭是 `Shorts - More action`（`richShelfRenderer.menu.menuRenderer`）。
- `isTopDividerHidden=false`，`isBottomDividerHidden=false`：區塊上下有分隔線。
- `responsiveContainerConfiguration` 只有 `enableContentSpecificAspectRatio=true`。

## 3. 卡片上的項目

| 項目 | 來源 | 樣式 |
|---|---|---|
| 縮圖 | `thumbnailViewModel.thumbnailViewModel.image.sources[]` | 2:3 |
| 徽章 `New` | `badge.badgeViewModel`，`badgeStyle=BADGE_OVERLAY_WHITE` | 12px，粗細 500，在縮圖上 |
| 標題 | `overlayMetadata.primaryText.content` | 16px，粗細 500，在縮圖下 |
| 觀看次數，例如 `<N>K views` | `overlayMetadata.secondRow.metadataParts[].text.content` | 14px，粗細 400 |
| 選單按鈕 `More actions` | `menuOnTap`、`menuOnTapA11yLabel` | 每張卡片 1 個 |

- 徽章只在部分卡片上：1920x1080 那次 2 個區塊共 18 張有 9 張，1280x720 那次 18 張有 7 張。
- 卡片沒有頻道名稱、片長、上傳時間。
- `accessibilityText` 的結尾格式是 `<標題>, <N> thousand views - play Short`。
- `metadataParts` 每張只有 1 項，是觀看次數。

## 4. `shortsLockupViewModel` 的鍵

路徑：`ytInitialData.contents.twoColumnBrowseResultsRenderer.tabs[].tabRenderer.content.richGridRenderer.contents[].richSectionRenderer.content.richShelfRenderer.contents[].richItemRenderer.content.shortsLockupViewModel`。

`richShelfRenderer` 的鍵：`title`、`contents`、`trackingParams`、`menu`、`isExpanded`、`icon`、`isTopDividerHidden`、`isBottomDividerHidden`、`responsiveContainerConfiguration`、`targetingContext`、`isTruncated`、`rowIndex`。

`shortsLockupViewModel` 的鍵（每種視窗的 18 張卡片都有，另外註明的除外。2 種視窗的鍵相同）：

| 鍵 | 型別 | 子鍵 |
|---|---|---|
| `entityId` | string | — |
| `accessibilityText` | string | — |
| `onTap` | object | `innertubeCommand.commandMetadata.webCommandMetadata.{url, webPageType, rootVe}`、`innertubeCommand.reelWatchEndpoint` |
| `inlinePlayerData` | object | `onVisible.innertubeCommand.watchEndpoint.{videoId, playerParams, playerExtraUrlParams[].{key, value}, watchEndpointSupportedOnesieConfig}`。`ustreamerConfig` 每次只有 18 張中的 2 張有 |
| `menuOnTap` | object | `innertubeCommand.showSheetCommand.panelLoadingStrategy.inlineContent.sheetViewModel.content.listViewModel.listItems[].listItemViewModel.{title.content, leadingImage, rendererContext}` |
| `menuOnTapA11yLabel` | string | — |
| `indexInCollection` | number | 0 到 8，是區塊內的順序 |
| `overlayMetadata` | object | `primaryText.content`、`secondRow.metadataParts[].text.content` |
| `thumbnailViewModel` | object | `thumbnailViewModel.image.sources[].{url, width, height}` |
| `badge` | object | `badgeViewModel.{badgeText, badgeStyle, trackingParams, accessibilityLabel, loggingDirectives}`。只有部分卡片有 |
| `stackedFrameData` | object | — |
| `titleTruncationStyle` | string | 列舉值 |
| `loggingDirectives` | object | `trackingParams`、`visibility.types`、`gestures.types`、`useGreenPath` |

`onTap.innertubeCommand.reelWatchEndpoint` 的子鍵：`videoId`、`playerParams`、`thumbnail.{thumbnails[].{url, width, height}, isOriginalAspectRatio}`、`overlay.reelPlayerOverlayRenderer.{style, trackingParams, reelPlayerNavigationModel}`、`params`、`sequenceProvider`、`sequenceParams`、`loggingContext.{vssLoggingContext, qoeLoggingContext}.serializedContextData`、`ustreamerConfig`、`autoAdvanceConfig.isUserAutoAdvanceEnabled`。

- `entityId` 的長度是 29。影片 id 在 `onTap.innertubeCommand.reelWatchEndpoint.videoId` 與 `inlinePlayerData.onVisible.innertubeCommand.watchEndpoint.videoId`。
- 卡片的頂層沒有 `title` 或 `viewCount` 的鍵。標題與觀看次數只在 `overlayMetadata` 與 `accessibilityText`。
- 點卡片走 `reelWatchEndpoint`（Shorts 播放頁），不是一般影片的 `watchEndpoint`。`inlinePlayerData` 的 `watchEndpoint` 可能用在滑鼠停在卡片上的預覽播放（推測，沒有驗證）。

## 沒有看的項目

- 接續頁的 Shorts 區塊。
- 選單按鈕與徽章以外的互動（沒有點）。
- 其他語言的介面文字。

## 5. 接續頁（第 2 次觀察，2026-12-29）

- 方法：同第 1 次，9337，看完關閉。另外開 `Network`，只解析 `/youtubei/v1/browse` 回應的 `onResponseReceivedActions[].appendContinuationItemsAction.continuationItems[]`。回應內容在程式內解析，只記種類、數量與 `rowIndex`。
- 頁面每次往下捲 1 個視窗高，等 1.5 s，直到載入 4 到 6 個接續頁。
- 沒有點，沒有播放。

### 5.1 結果

| 視窗 | 第 1 頁的 Shorts（項目編號、`rowIndex`） | 接續頁數 | 接續頁的 Shorts |
|---|---|---|---|
| 1920x1080 | 第 4 項 `rowIndex=2`，第 9 項 `rowIndex=4` | 4 | 0 |
| 1280x720 | 第 3 項 `rowIndex=1`，第 7 項 `rowIndex=3` | 6 | 0 |

- 接續頁的回應都是狀態碼 200。每頁 25 到 27 項，只有 `lockupViewModel`、`adSlotRenderer` 與最後 1 個 `continuationItemRenderer`。沒有 `richSectionRenderer`。
- 1920x1080 的第 1 到 3 個接續頁有 `adsControlFlowOpportunityReceivedCommand`，第 4 個沒有。
- 接續頁沒有 Shorts 區塊，所以 `rowIndex` 是接著算還是從 0 算，這次看不到。
- 2 次都是第 1 頁有 2 個 Shorts 區塊，和第 1 次觀察相同。

### 5.2 `rowIndex` 與項目位置

- `rowIndex` 從 0 算，算的是區塊前面有幾列。Shorts 區塊本身也算 1 列。每列 3 張（`--ytd-rich-grid-items-per-row` 是 3）。
- 1280x720：第 3 項前面有 3 張，是 1 列，`rowIndex=1`。第 7 項前面有 6 張與 1 個區塊，是 2 列加 1 列，`rowIndex=3`。
- 1920x1080 對不上資料的項目數：第 4 項前面的資料只有 4 張（1 個廣告、3 部影片），`rowIndex` 卻是 2。DOM 在第 1 個區塊前面有 6 個 `ytd-rich-item-renderer`，在第 2 個區塊前面有 9 個。照 DOM 算，`rowIndex` 是 2 與 4，對得上。
- DOM 多出來的 2 個項目是什麼，這次沒有查。
- 所以只用資料的項目數，不一定能算出 `rowIndex`。
