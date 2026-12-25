# Y-PLAYLISTS-OBS2：媒體庫 `lockupViewModel` 的結構

- **日期：** 2026-12-26
- **用途：** `docs/triage/DEF-YT-PLAYLISTS-LOCKUP.md` 的「要 qa 補記的項目」第 1～4 點，給 #920 用。第 5 點不做。
- **方式：**
  - 用 lead 開的測試瀏覽器 9337（已登入），開 `/feed/playlists`，等 6 s。
  - 用 `Runtime.evaluate` 只讀 `ytInitialData`，不點，不播放。
  - 只記鍵名、路徑、型別、個數與 id 的字首。不記清單名稱、完整 id、cookie、token。
  - 用完已歸還 lead。
- **前次觀察：** `docs/qa/Y-PLAYLISTS-OBS.md`。這次同樣是 19 個 `lockupViewModel`。

路徑都從 `lockupViewModel` 算起，陣列的索引寫成 `[]`。

## 1. `lockupViewModel` 的直接子鍵

| 鍵 | 個數（共 19） |
|---|---|
| `contentId` | 19 |
| `contentType` | 19 |
| `contentImage` | 19 |
| `metadata` | 19 |
| `rendererContext` | 19 |
| `itemPlayback` | 18 |

- 沒有 `itemPlayback` 的是 `WL`（稍後觀看）。

## 2. id 的路徑

- 19 個都有 `contentId`。
- 19 個都有 `rendererContext.commandContext.onTap.innertubeCommand` 下面的 `playlistId`：
  - 18 個是 `watchEndpoint.playlistId`。
  - 1 個是 `reelWatchEndpoint.playlistId`（字首 `YS` 的那個）。
- 有 `itemPlayback` 的 18 個，`itemPlayback.inlinePlayerData.onSelect.innertubeCommand` 與 `onVisible.innertubeCommand` 下面也有 `playlistId`。`YS` 的 `onSelect` 是 `reelWatchEndpoint`，`onVisible` 是 `watchEndpoint`。
- 比對 `contentId` 與這些 `playlistId`：
  - `watchEndpoint.playlistId`：19 個的完整值都和 `contentId` 相同。
  - `reelWatchEndpoint.playlistId`（`YS`）：只比對了字首，相同。
- 其他也有 `playlistId` 的路徑：
  - 選單：`metadata.lockupMetadataViewModel.menuButton…addToPlaylistCommand.videoCommand.watchEndpoint.playlistId`。
  - 刪除：`…deletePlaylistEndpoint.playlistId`，`PL` 的 9 個與 `FL` 的 1 個有。
- `metadata.lockupMetadataViewModel.metadata.contentMetadataViewModel.metadataRows[].metadataParts[].text.commandRuns[].onTap.innertubeCommand.browseEndpoint.browseId`：
  - 字首 `VL` 的 16 個。
  - 字首 `UC`、長度 24 的 6 個，是頻道。

## 3. 影片數

- 路徑：`contentImage.collectionThumbnailViewModel.primaryThumbnail.thumbnailViewModel.overlays[].thumbnailOverlayBadgeViewModel.thumbnailBadges[].thumbnailBadgeViewModel.text`。
- 文字的格式是「數字＋`videos`」，1 個是「數字＋`video`」（單數）。

| 字首 | `contentType` | 個數 | 有沒有影片數 |
|---|---|---|---|
| `WL` | `LOCKUP_CONTENT_TYPE_PLAYLIST` | 1 | 有 |
| `LL` | `LOCKUP_CONTENT_TYPE_PLAYLIST` | 1 | 有 |
| `PL` | `LOCKUP_CONTENT_TYPE_PLAYLIST` | 11 | 有（10 個 `videos`，1 個 `video`） |
| `PL` | `LOCKUP_CONTENT_TYPE_COURSE` | 1 | 同一個路徑的文字以數字開頭，`icon` 是 `GRADUATION_CAP`。單位沒有記錄 |
| `RD` | `LOCKUP_CONTENT_TYPE_PLAYLIST` | 3 | 沒有。`text` 是 3 個字的文字，`icon` 是 `MIX` |
| `FL` | `LOCKUP_CONTENT_TYPE_PLAYLIST` | 1 | 有 |
| `YS` | `LOCKUP_CONTENT_TYPE_PLAYLIST` | 1 | 有 |

## 4. 「其他 2 個」的 id

- `Y-PLAYLISTS-OBS.md` 的「其他」是下面 2 個：
  - `FL`：1 個，`watchEndpoint`。
  - `YS`：1 個，`contentId` 只有 2 個字元，`rendererContext` 用 `reelWatchEndpoint`（短片的播放）。
- 前次表內的 `PL` 12 個，包含課程的 1 個。

## 記錄範圍

只記鍵名、路徑、型別、個數與 id 的字首。不記清單名稱、完整 id、cookie、token。沒有截圖，沒有點選與播放。
