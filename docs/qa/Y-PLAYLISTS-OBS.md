# Y-PLAYLISTS-OBS：網頁版媒體庫的播放清單

- **日期：** 2026-12-26
- **來源：** lead 在 #897 的留言（驗收 6 的 `playlists=0`），backlog 第 174 列。
- **方式：**
  - 用 lead 開的測試瀏覽器 9337（已登入）。
  - 用 CDP 開 `/feed/playlists` 與 `/feed/you`，每頁等 6 s。
  - 用 `Runtime.evaluate` 只讀 `ytInitialData` 與頁面文字。
  - 只看，不點，不播放，不改帳號。
- **比較對象：** omniplay main `503ba7d0` 的 `browse`，真實 cookie，開「播放清單」頁。
- **結論：** 網頁版有 19 個播放清單，omniplay 是 `playlists=0`。這是解析的缺陷，交 triage 開 DEF。

## 1. 網頁版 `/feed/playlists`

- 頁面的 `browse_id` 是 `FEplaylist_aggregation`，和 omniplay 用的 `BROWSE_PLAYLISTS` 相同。
- 清單的位置是 `contents.twoColumnBrowseResultsRenderer.tabs[].tabRenderer.content.richGridRenderer.contents[].richItemRenderer.content.lockupViewModel`，共 19 個。
- `lockupViewModel.contentType`：
  - `LOCKUP_CONTENT_TYPE_PLAYLIST` 18 個。
  - `LOCKUP_CONTENT_TYPE_COURSE` 1 個。
- `playlistId` 的種類（字首）：

| 種類 | 數量 |
|---|---|
| `WL`（稍後觀看） | 1 |
| `LL`（喜歡的影片） | 1 |
| `PL`（使用者建立或儲存的清單） | 12 |
| `RD`（合輯） | 3 |
| 其他 | 2 |

- 頁面文字有「Watch later」與「Liked videos」。
- 這一頁沒有 `gridPlaylistRenderer`，也沒有 `playlistRenderer`。

## 2. 網頁版 `/feed/you`

- 有 28 個 `lockupViewModel`，`playlistId` 的種類和第 1 節相同：`WL` 1、`LL` 1、`PL` 12。
- 頁面文字也有「Watch later」與「Liked videos」。

## 3. omniplay

- log：`/youtubei/v1/browse status=200`，`youtube reply page=playlists playlists=0`，畫面是「這裡沒有影片」。
- `youtube_catalog.rs` 的 `playlists_of` 只找 `gridPlaylistRenderer` 與 `playlistRenderer`。網頁版的清單是 `lockupViewModel`，所以讀到 0 個。
- omniplay 的請求和網頁版是同一個 `browse_id`。回應的格式是否也是 `lockupViewModel`，omniplay 的 log 沒有印，要由 triage 用 omniplay 的回應確認。

## 記錄範圍

只記主機、路徑、欄位名稱、型別、數量與 id 的字首。不記清單的名稱與完整 id、cookie、token。沒有截圖。9337 用完已歸還 lead。
