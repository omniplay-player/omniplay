# Y-CHANNEL-OBS：YouTube 頻道頁觀察

- 任務：Y-CHANNEL-OBS（決定 253，計畫見 lead 的 `y-channel.md` 第 2 節）。
- 日期：2026-12-26，接在 YT-RESUME-OBS 後面。
- 環境：lead 開的測試瀏覽器 CDP 9337（已登入，無頭、`--mute-audio`）。沒有播放頻道頁的影片。
- 頻道：Blender 官方頻道（`@BlenderOfficial`）。比對用：Blender Studio（`@BlenderStudio`）。
- 記錄規則：只記名稱、欄位路徑、數量與是否固定。沒有截圖。沒有記 cookie、header 的值、帳號名稱、頭像。`browseId` 與 `params` 只記雜湊的前 8 碼，用來比對是否相同。

## 1. 上方的欄位

`header.pageHeaderRenderer.content.pageHeaderViewModel` 的欄位，依資料中的順序：

| 順序 | 欄位 | 內容的型別 |
|---|---|---|
| 1 | `title` | `dynamicTextViewModel`（頻道名稱） |
| 2 | `image` | `decoratedAvatarViewModel`（頻道頭像） |
| 3 | `metadata` | `contentMetadataViewModel`。第 1 列：代號（`@...`）。第 2 列：訂閱數（例如「1.26M subscribers」）、影片數（例如「1.5K videos」） |
| 4 | `actions` | `flexibleActionsViewModel`（訂閱按鈕 `subscribeButtonViewModel` 等） |
| 5 | `description` | `descriptionPreviewViewModel` |
| 6 | `attribution` | `attributionViewModel`（外部連結） |
| 7 | `banner` | `imageBannerViewModel` |
| 8 | `layoutPreset` | 版面代號 |
| 9 | `rendererContext` | 點擊與無障礙資料 |

## 2. 分頁

`contents.twoColumnBrowseResultsRenderer.tabs[]`，依順序：

| 順序 | 名稱 | 網址 | 型別 | `params` 長度 |
|---|---|---|---|---|
| 1 | Home | `/@<代號>/featured` | `tabRenderer` | 26 |
| 2 | Videos | `/@<代號>/videos` | `tabRenderer` | 20 |
| 3 | Shorts | `/@<代號>/shorts` | `tabRenderer` | 28 |
| 4 | Live | `/@<代號>/streams` | `tabRenderer` | 28 |
| 5 | Podcasts | `/@<代號>/podcasts` | `tabRenderer` | 24 |
| 6 | Playlists | `/@<代號>/playlists` | `tabRenderer` | 32 |
| 7 | Posts | `/@<代號>/posts` | `tabRenderer` | 22 |
| 8 | Search | `/@<代號>/search` | `expandableTabRenderer` | 20 |

- 每個分頁的 `endpoint.browseEndpoint` 有 `browseId`（頻道 id，`UC` 字首）與 `params`。
- 分頁的數量依頻道不同。Blender Studio 沒有 Podcasts，只有 7 個。
- 選取中的分頁 `selected=true`。

## 3. 各分頁的內容

| 分頁 | 內容的型別 |
|---|---|
| Home | `sectionListRenderer`：1 個 `itemSectionRenderer` 含 `channelVideoPlayerRenderer`（頻道預告片），之後 11 個 `itemSectionRenderer` 各含 1 個 `shelfRenderer` |
| Videos | `richGridRenderer`：30 個 `richItemRenderer`，最後 1 個 `continuationItemRenderer` |

## 4. 「影片」分頁的卡片

`richItemRenderer.content.lockupViewModel` 的欄位：`contentImage`、`metadata`、`contentId`、`contentType`、`themedPalette`、`rendererContext`。

| 欄位路徑（從 `lockupViewModel` 起） | 內容 |
|---|---|
| `contentId` | 影片 id |
| `contentType` | `LOCKUP_CONTENT_TYPE_VIDEO` |
| `contentImage.thumbnailViewModel.overlays[].thumbnailBottomOverlayViewModel.badges[].thumbnailBadgeViewModel.text` | 片長的文字 |
| 同上的 `animatedText` | 「Now playing」（滑鼠停留時的文字） |
| 同上的 `rendererContext.accessibilityContext.label` | 片長的讀法（「N minutes, N seconds」的格式） |
| `contentImage.thumbnailViewModel.overlays[]` 的 `toggleButtonViewModel` | 「Watch later」／「Added」與「Add to queue」按鈕 |
| `metadata.lockupMetadataViewModel.title.content` | 片名 |
| `metadata.lockupMetadataViewModel.metadata.contentMetadataViewModel.metadataRows[].metadataParts[].text.content` | 觀看次數（例如「NK views」）、上架時間（例如「Nmo ago」） |
| 同上的 `accessibilityLabel` | 觀看次數與時間的完整讀法 |
| `metadata.lockupMetadataViewModel.menuButton` | 「More actions」選單 |
| `themedPalette.lightThemePalette`、`darkThemePalette` | 文字顏色的數值 |
| `rendererContext.commandContext.onTap.innertubeCommand.watchEndpoint.videoId` | 點卡片時開的影片 |

- 卡片沒有頻道名稱。頻道頁的卡片都是同一個頻道。
- 看過的影片的進度欄位見 `docs/qa/YT-RESUME-OBS.md` 第 3 節（`startPercent`、`startTimeSeconds`）。

## 5. 每頁幾部與下一頁

- 第 1 頁：30 部，加 1 個 `continuationItemRenderer`。
- 捲到底：送 `POST /youtubei/v1/browse`，內文的欄位是 `context`、`continuation`。沒有 `browseId` 與 `params`。
- 回應的欄位：`responseContext`、`trackingParams`、`onResponseReceivedActions`。動作是 `appendContinuationItemsAction`。
- 捲 3 次，每次回應 30 個 `richItemRenderer` 加 1 個 `continuationItemRenderer`。

## 6. 請求

所有請求的路徑是 `/youtubei/v1/browse`，網址參數只有 `prettyPrint`。

| 進入方式 | 請求內文的欄位 | 回應的分頁 |
|---|---|---|
| 網址直接開（`/@BlenderOfficial`） | 沒有 `browse` 請求。資料在頁面 HTML 的 `ytInitialData`。另有 1 個 `/youtubei/v1/guide`（`context`、`fetchLiveState`） | Home |
| 點「Videos」分頁 | `context`、`browseId`、`params` | Videos |
| 捲到底 | `context`、`continuation` | Videos 的下一頁 |
| 從觀看頁的頻道列點頻道名稱 | `context`、`browseId`。沒有 `params` | Home |

- 點分頁時的回應欄位：`responseContext`、`contents`、`header`、`metadata`、`trackingParams`、`topbar`、`microformat`、`frameworkUpdates`。和網址進入的 `ytInitialData` 結構相同。
- 請求的 header 名稱：`X-Goog-AuthUser`、`X-Goog-Visitor-Id`、`X-Origin`、`X-Youtube-Bootstrap-Logged-In`、`X-Youtube-Client-Name`、`X-Youtube-Client-Version`。

### 6.1 `browseId` 與 `params` 是否固定

| 分頁 | `params` 雜湊（Blender 官方） | `params` 雜湊（Blender Studio） |
|---|---|---|
| Home | 05172628 | 05172628 |
| Videos | 71be4852 | 71be4852 |
| Shorts | b2715a88 | b2715a88 |
| Live | 6dfe8272 | 6dfe8272 |
| Podcasts | a013c606 | （沒有這個分頁） |
| Playlists | e659a4d0 | e659a4d0 |
| Posts | 2b443f45 | 2b443f45 |
| Search | 7d238ebf | 7d238ebf |

- `params`：每個分頁固定，不同頻道相同。點「Videos」時送出的 `params` 雜湊是 71be4852，和分頁資料的值相同。
- `browseId`：每個頻道固定。同一頻道的所有分頁相同（Blender 官方 161f72ec，Blender Studio 84b0f79a）。
- 從觀看頁進頻道頁：只送 `browseId`（84b0f79a，Blender Studio），不送 `params`，回應是 Home 分頁。和點「Home」分頁不同的是沒有 `params`。

## 7. 給 sa 的觀察重點

- 頻道頁用 `browse`：`browseId` 是頻道 id，`params` 選分頁。`params` 可以直接用分頁資料的值，不用自己產生。
- 從觀看頁進頻道頁只要 `browseId`。
- 「影片」分頁每頁 30 部，下一頁用 `continuation`。
- 分頁的數量依頻道不同，要照 `tabs[]` 顯示，不寫死。
