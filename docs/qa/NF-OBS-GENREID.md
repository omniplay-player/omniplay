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
