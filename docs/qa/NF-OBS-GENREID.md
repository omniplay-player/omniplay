# qa 觀察：NF-OBS-GENREID（類型頁的 categoryId 從哪裡來）

- **交接：** lead `wt/lead-build/nf-obs-genreid-qa.md`（2026-12-24）。起因是 UX-DETAIL-LINKS 在 v0.18.0-rc.1 FAIL（`docs/qa/UX-DETAIL-LINKS.md`）。
- **日期：** 2026-12-24 07:03～07:09
- **方式：** 9336 的無頭 Chrome（`Chrome/156.0.8078.47`），CDP，用 `tools/headless.sh` 開。選第 2 個設定檔。開 `/title/<id>` 的詳細視窗，點右欄的類型與節目性質連結。只記鍵名、`__typename`、型別、數字位數、字串格式（`a{n}` 是 n 個英文字母，`9{n}` 是 n 位數字）。做完回到 about:blank，用 `Browser.close` 關掉瀏覽器，沒有登出。Netflix 租約 07:09 歸還。不播放。
- **片子：** 影集 81205849、電影 83162991。

## 1. 類型（`/browse/genre/<genreId>`）

點右欄第 1 個類型後的請求順序（2 部片相同）：

1. `GetBrowsePage`
2. `GetGenreSubgenres`
3. `GetGenreUnifiedEntityId`
4. 其他（`DetailModal`、`MiniModalQuery`）

`GetBrowsePage` 比 `GetGenreUnifiedEntityId` 先送。

### `GetGenreUnifiedEntityId`

| 項目 | 結構 |
|---|---|
| 請求的 `variables` | `genreIds`：陣列，1 項，數字（等於網址的 `genreId`） |
| 請求的 `extensions` | `persistedQuery.id`（UUID 格式的字串）、`persistedQuery.version`（3 位數字） |
| 回應 | `data.genres[]`：陣列，1 項 |
| 回應的葉子 | `data.genres[].__typename`：`Genre` |
| | `data.genres[].genreId`：數字，等於網址的 `genreId` |
| | `data.genres[].unifiedEntityId`：字串，格式 `a{10}:<genreId>`（10 個英文字母、冒號、`genreId`） |

- 回應沒有 `categoryId` 鍵。
- 回應沒有 `errors`。

### `GetBrowsePage` 的 `categoryId`

- 型別是字串，格式是 `genre-<genreId>`：固定字首 `genre`、連字號、網址的 `genreId`（81205849 的類型是 8 位數字，83162991 的類型是 7 位數字）。
- 對照：下面 5 個值相同。
  - `categoryId` 中的數字。
  - 網址中的 `genreId`。
  - `GetGenreUnifiedEntityId` 請求中的 `genreIds[0]`。
  - 回應中的 `genreId`。
  - `unifiedEntityId` 冒號後的數字。
- `categoryId` 不是 `GetGenreUnifiedEntityId` 回應中的任何欄位。`GetBrowsePage` 先送，所以網頁版的 `categoryId` 是用 `genreId` 組成，不是從這個回應取得。
- `GetBrowsePage` 的 `variables` 有 42 個鍵。omniplay 的做法（`FetchMoreSections` 的變數去掉 `pageId`，加 `categoryId`、`sectionCount`、`sectionsAfterCursor`、`carouselPageSize`）比網頁版少 2 個鍵：`channelsCardV2Enabled`、`options`。

## 2. 節目性質（mood）

- 連結也是 `/browse/genre/<id>`。
- 請求順序、`GetGenreUnifiedEntityId` 的請求與回應結構、`categoryId` 的格式（`genre-<id>`）都和類型相同。
- 81205849 的節目性質是 8 位數字的 id，83162991 的是 6 位數字的 id。

## 3. 右欄的節目性質與 `moodTags`

| 片子 | `moodTags` 項數 | `isDisplayable` | `isMood` | 右欄顯示 | 「關於」區塊顯示 |
|---|---|---|---|---|---|
| 81205849（影集） | 10 | true 10，false 0 | true 3，false 7 | 3 個 | 3 個 |
| 83162991（電影） | 10 | true 10，false 0 | true 2，false 8 | 2 個 | 2 個 |

- `moodTags` 每項的鍵：`__typename`、`displayName`、`id`、`isDisplayable`、`isMood`。
- 右欄與「關於」區塊顯示的節目性質數等於 `isMood` 是 true 的個數。`isDisplayable` 都是 true，不能用來區分。
- 「顯示的是不是正好是 `isMood` 為 true 的那幾項」只對照了個數，沒有對照每一項的 id **[不確定]**。
- 右欄的類型：81205849 顯示 3 個（`genreTags` 4 個），83162991 顯示 3 個（5 個）。「關於」區塊顯示全部（4 個、5 個）。
- 右欄的演員：連結 4 個（3 位演員與「更多」）。

## 對 omniplay 的影響（給 lead）

- `parse_category_id` 的推測不成立。網頁版的 `categoryId` 是 `genre-<genreId>`，由用戶端組成。
- 決定 163 補充寫「不自己組 `categoryId` 字串」。照網頁版的實際做法，要自己組。請 lead 決定。
- UX-DETAIL-LINKS 的右欄與「關於」區塊顯示全部 10 個節目性質。網頁版只顯示 `isMood` 是 true 的項目。

## GetBrowsePage variables（NF-OBS-BROWSEPAGE）

- **日期：** 2026-12-24 08:05～08:08。租約 NF-OBS-BROWSEPAGE（Netflix），08:08 歸還。不播放。
- **方式：** 9336 的 Chrome 開在 `tools/headless.sh` 裡，經 CDP 只讀。開影集 81205849 的詳細頁，點右欄第 1 個類型（81427756）與第 1 個節目性質（81347806），記錄每頁第 1 次送的 `GetBrowsePage`。做完回到 `about:blank`，用 `Browser.close` 關閉，沒有登出。
- **原因：** v0.18.0-rc.2 的類型頁回 `BAD_REQUEST`（`docs/qa/DEF-GENRE-CATEGORYID.md`）。

### 請求

- `POST www.netflix.com/graphql`，沒有查詢字串。本文的鍵：`operationName`、`variables`、`extensions`。
- `operationName`：`GetBrowsePage`。
- `extensions.persistedQuery`：`id` 是 `45fea3f2-7662-4ecc-ad63-df2167acba79`，`version` 是 `102`。和 omniplay 的 `BROWSE_PAGE_ID`、`BROWSE_PAGE_VERSION` 相同。
- 和 GraphQL 有關的 header 名稱：`x-netflix.context.operation-name`、`x-netflix.context.app-version`、`x-netflix.context.hawkins-version`、`x-netflix.context.locales`、`x-netflix.context.ui-flavor`、`x-netflix.request.id`、`x-netflix.request.attempt`、`x-netflix.request.client.context`、`x-netflix.request.originating.url`、`x-netflix.request.toplevel.uuid`、`content-type`、`accept`。只記名稱。
- 回應：HTTP 200，`errors` 0 個，`data` 的鍵是 `currentProfile`、`page`。
- 送出順序：`GetBrowsePage`、`GetGenreSubgenres`、`GetGenreUnifiedEntityId`。網頁版先送 `GetBrowsePage`，不等另外 2 個。

### `categoryId`

- 類型頁：`genre-81427756`。節目性質頁：`genre-81347806`。節目性質也用 `genre-` 字首。
- 2 頁的 `variables` 除了 `categoryId`，其他完全相同。

### variables（類型頁，第 1 次）

| 鍵 | 型別 | 值 |
|---|---|---|
| `categoryId` | 字串 | `genre-<genreId>` |
| `pageSize` | 數字 | 40 |
| `sectionCount` | 數字 | 8 |
| `carouselPageSize` | 數字 | 13 |
| `sectionsAfterCursor` | null | null |
| `fetchHighResCards` | 布林 | true |
| `loceEnabled` | 布林 | true |
| `channelsCardV2Enabled` | 布林 | false |
| `eddEnabled` | 布林 | false |
| `enableTheming` | 布林 | false |
| `includeEntryPointSectionBackground` | 布林 | false |
| `includeSearchDestinationCards` | 布林 | false |
| `imageParamsFor*`（30 個） | 物件 | 和 omniplay 的 `FETCH_MORE_VARIABLES` 相同（見下方比對） |
| `options` | 物件 | 1 個子鍵 `pageCapabilities`，全文見下方 |

- `options.pageCapabilities.base` 的純量：`canHandleLiveOnChannelEventState` false、`canHandlePlayingLiveOnChannelEvents` false、`canHandlePlayingCloudGames` false、`maxTotalSections` 72、`viewportWidthInBoxshots` 8。
- `options.pageCapabilities.base.capabilitiesBySection` 的子鍵：`pinotCarousel`、`pinotSingleItem`。下面各層是各種排與卡片的 `canHandleEntityKinds`（enum 字串陣列）與數量上限。
- `viewportWidthInBoxshots` 推測和視窗寬度有關 [不確定]。這次的視窗是 `tools/headless.sh` 的預設大小。
- `options` 全文（類型頁與節目性質頁相同，共 228 個純量，沒有帳號資料）：

```json
{"pageCapabilities":{"base":{"canHandleLiveOnChannelEventState":false,"canHandlePlayingLiveOnChannelEvents":false,"capabilitiesBySection":{"pinotCarousel":{"base":{"capabilitiesBySectionTreatment":{"pinotCharacter":{"base":{"capabilitiesByEntityTreatment":{"pinotCharacterCircle":{"base":{"canHandleEntityKinds":["CHARACTER"]}}},"maxTotalEntities":150}},"pinotEmpty":{},"pinotStandard":{"base":{"capabilitiesByEntityTreatment":{"pinotContinueWatching":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotRankedBoxshot":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotStandardBoxshot":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotStandardEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotEpisodicPodcast":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotCuratedStandardEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotCuratedPodcastEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotTimelyStandardEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotTimelyPodcastEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotStandardCloudAppIcon":{"base":{"canHandleEntityKinds":["GAME"]}},"pinotStandardMobileAppIcon":{"base":{"canHandleEntityKinds":["GAME"]}},"pinotStandardSportClip":{"base":{"canHandleEntityKinds":["SPORT_CLIP"]}},"pinotStandardDestination":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["NAVIGATE_TO_COLLECTION_PAGE","NAVIGATE_TO_GAMES_PAGE"]}}}},"pinotEmphasizedDestination":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["NAVIGATE_TO_COLLECTION_PAGE","NAVIGATE_TO_GAMES_PAGE"]}}}},"pinotCreatorEmphasizedDestination":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["NAVIGATE_TO_COLLECTION_PAGE","NAVIGATE_TO_GAMES_PAGE"]}}}}},"maxTotalEntities":150}},"pinotStandardEpisodic":{"base":{"capabilitiesByEntityTreatment":{"pinotStandardEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotStandardSportClip":{"base":{"canHandleEntityKinds":["SPORT_CLIP"]}}},"maxTotalEntities":150}},"pinotEpisodicPodcast":{"base":{"capabilitiesByEntityTreatment":{"pinotEpisodicPodcast":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotCuratedPodcastEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotTimelyPodcastEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotStandardDestination":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["NAVIGATE_TO_COLLECTION_PAGE","NAVIGATE_TO_GAMES_PAGE"]}}}},"pinotEmphasizedDestination":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["NAVIGATE_TO_COLLECTION_PAGE","NAVIGATE_TO_GAMES_PAGE"]}}}},"pinotCreatorEmphasizedDestination":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["NAVIGATE_TO_COLLECTION_PAGE","NAVIGATE_TO_GAMES_PAGE"]}}}}},"maxTotalEntities":150}},"pinotTextButtonWithChevron":{"base":{"capabilitiesByEntityTreatment":{"pinotContinueWatching":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotRankedBoxshot":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotStandardBoxshot":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotStandardEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotEpisodicPodcast":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotCuratedStandardEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotCuratedPodcastEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotTimelyStandardEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotTimelyPodcastEpisodic":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]}},"pinotStandardCloudAppIcon":{"base":{"canHandleEntityKinds":["GAME"]}},"pinotStandardMobileAppIcon":{"base":{"canHandleEntityKinds":["GAME"]}},"pinotStandardSportClip":{"base":{"canHandleEntityKinds":["SPORT_CLIP"]}}},"maxTotalEntities":150}},"pinotStandardChannel":{"base":{"capabilitiesByEntityTreatment":{"pinotStandardChannel":{"base":{"canHandleEntityKinds":["CHANNEL"]}}}}}}}},"pinotSingleItem":{"base":{"capabilitiesBySectionTreatment":{"pinotSpotlight":{"base":{"maxTotalEntities":1,"capabilitiesByEntityTreatment":{"pinotCloudAppIconSpotlight":{"base":{"canHandleEntityKinds":["GAME"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["START_GAME","NAVIGATE_TO_DISPLAY_PAGE"]}}}}}}},"pinotBillboard":{"base":{"capabilitiesByEntityTreatment":{"pinotStandardBillboard":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["ENTITY_PLAYBACK","NAVIGATE_TO_DISPLAY_PAGE","ENTITY_ADD_TO_REMINDERS"]}}}},"pinotPrelaunchBillboard":{"canHandleClientSideTransitionsForLiveEvents":true,"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["ENTITY_PLAYBACK","NAVIGATE_TO_DISPLAY_PAGE","ENTITY_ADD_TO_REMINDERS"]}}}},"pinotAwardsBillboard":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["ENTITY_PLAYBACK","NAVIGATE_TO_DISPLAY_PAGE"]}}}},"pinotEpisodicBillboard":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["ENTITY_PLAYBACK","NAVIGATE_TO_DISPLAY_PAGE","NAVIGATE_TO_EPISODES_PAGE"]}}}},"pinotReminderBillboard":{"base":{"canHandleEntityKinds":["MOVIE","SHOW","EPISODE","SEASON","SUPPLEMENTAL","SPORT_EVENT"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["ENTITY_ADD_TO_REMINDERS","NAVIGATE_TO_DISPLAY_PAGE"]}}}},"pinotCloudAppIconBillboard":{"base":{"canHandleEntityKinds":["GAME"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["START_GAME","NAVIGATE_TO_DISPLAY_PAGE","ENTITY_ADD_TO_REMINDERS"]}}}},"pinotMobileAppIconBillboard":{"base":{"canHandleEntityKinds":["GAME"]},"capabilitiesByButton":{"pinotHawkins":{"base":{"canHandleActions":["GET_MOBILE_APP","SEND_TO_MOBILE_DEVICE","NAVIGATE_TO_DISPLAY_PAGE"]}}}}},"maxTotalEntities":1}},"pinotBanner":{"base":{"capabilitiesByEntityTreatment":{"pinotBannerWithTrailer":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]}}},"maxTotalEntities":1}},"pinotHeader":{"base":{"capabilitiesByEntityTreatment":{"pinotHubHeader":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]}},"pinotCreatorHubHeader":{"base":{"canHandleEntityKinds":["GENERIC_CONTAINER"]}}},"maxTotalEntities":1}}}}}},"maxTotalSections":72,"viewportWidthInBoxshots":8,"canHandlePlayingCloudGames":false}}}
```

### 和 omniplay 比對

- 對象：main `1d540f6b` 的 `src/catalog_pinot.rs`，`browse_page_body`（`FETCH_MORE_VARIABLES` 加上 `categoryId`、`sectionsAfterCursor`、`sectionCount`、`carouselPageSize`）。`src/catalog.rs` 傳入 `SECTION_COUNT`（8）與 `CAROUSEL_PAGE_SIZE`（13）。
- 用程式逐鍵比對：

| 種類 | 鍵 |
|---|---|
| omniplay 少的鍵 | `options` |
| omniplay 多的鍵 | 沒有 |
| 值不同的鍵 | 沒有。`imageParamsForCharacterCircle.artworkType` 的值在記錄時遮掉了（長度 24），omniplay 的值也是 24 個字元，推測相同 [不確定] |

- `channelsCardV2Enabled`：omniplay 已經有送，值也是 false。
- 結論：omniplay 和網頁版只差 `options`。rc.2 的 `BAD_REQUEST`（路徑 `page`）推測是少了 `options` [不確定]。補上上面的 `options` 全文後，再實測 1 次可以確認。

## GetGenreSubgenres variables

- **租約：** NF-OBS-SUBGENRES（Netflix），2026-12-24，09:26 歸還。不播放。
- **方式：** 9336 的 Chrome 開在 `tools/headless.sh` 裡，經 CDP 只讀。每頁做 2 次：
  - 直接開網址 `/browse/genre/83`、`/browse/genre/34399`。
  - 從首頁點頂端列的連結開。
- 做完回到 `about:blank`，用 `Browser.close` 關閉，沒有登出。

### 結果

| 項目 | 值 |
|---|---|
| 請求 | `POST /graphql`（`www.netflix.com`），狀態 200。內文的鍵是 `operationName`、`variables`、`extensions` |
| persisted query | id `563f7889-6145-41c4-a335-d3928c9edabd`，version 102。和 omniplay 的 `SUBGENRES_ID`、`SUBGENRES_VERSION` 相同 |
| 節目頁的 `variables` | `{"options":{"aroGalleryEnabled":true,"categoryFilter":["genre-83"]}}` |
| 電影頁的 `variables` | `{"options":{"aroGalleryEnabled":true,"categoryFilter":["genre-34399"]}}` |
| 電影頁的 genreId | 34399。首頁頂端列的「電影」連結是 `/browse/genre/34399`，電影頁的 `GetBrowsePage` 的 `categoryId` 是 `genre-34399` |

- `variables` 只有 1 個鍵 `options`，裡面有 2 個鍵：
  - `aroGalleryEnabled`：布林 true。
  - `categoryFilter`：字串陣列，1 個元素 `genre-<genreId>`。
- 這個 `options` 和 `GetBrowsePage` 的 `options` 不同。`GetBrowsePage` 的 `options` 是 `pageCapabilities` 等內容（見上一節）。
- 直接開網址時，網頁不送 `GetGenreSubgenres`。資料在頁面的 `ROOT_QUERY`，鍵是 `navigationMenuCategories({"options":{"aroGalleryEnabled":true,"categoryFilter":["genre-83"]}})`。從首頁點連結時才送這個請求。
- 2 頁的請求順序都是 `GetBrowsePage`、`GetGenreSubgenres`、`GetGenreUnifiedEntityId`。

### 和 omniplay main（`0ba37fdc`）比較

- omniplay 送 `{"categoryFilter":"genre-83"}`：鍵在 `variables` 的第 1 層，值是字串。
- 網頁版把 `categoryFilter` 放在 `options` 裡，值是陣列，另外有 `aroGalleryEnabled`。
- 伺服器回 `ValidationError`，log 是 `vars=options`，符合「少了 `options`」。UX-NAV-GENRE (8) FAIL 的原因推測是這個差異 [不確定]。改成網頁版的 `variables` 後，再實測 1 次可以確認。
