# qa：Y-HOME-AVATAR-OBS（YouTube 首頁回應的頭像欄位）

- 日期：2026-12-27
- 來源：lead 交接單 `lead-home-style-v3.md` 第 2 點。
- 環境：lead 開的 9337（YouTube，已登入，無頭）。讀完已歸還 lead。

## 1. 方法

- 用 CDP 開首頁 `/`，等 9 秒，用 `Runtime.evaluate` 只讀 `ytInitialData`。
- 回應的 `browse_id` 是 `FEwhat_to_watch`。
- 只讀第 1 頁（頁面載入時的回應）。沒有捲動，沒有讀續頁的回應。
- 沒有播放，沒有截圖。
- 只記欄位路徑、型別、數量與尺寸。沒有記網址的值、頻道名稱與 `a11yLabel` 的值。

## 2. 結果

### 2.1 頭像的欄位路徑

lead 推測的路徑正確：

```
lockupViewModel.metadata.lockupMetadataViewModel.image.decoratedAvatarViewModel.avatar.avatarViewModel.image.sources[].url
```

- `decoratedAvatarViewModel` 的欄位：`avatar`、`a11yLabel`、`rendererContext`。
- `avatarViewModel` 的欄位：`image`、`avatarImageSize`。36 張卡片的 `avatarImageSize` 都是 `AVATAR_SIZE_M`。
- `sources` 都只有 1 筆。欄位是 `url`（字串）、`width`、`height`，尺寸都是 68×68。
- 有頭像時，`lockupMetadataViewModel.image` 只有 `decoratedAvatarViewModel` 這 1 個欄位。沒有頭像時，`image` 不存在。

### 2.2 卡片數

`richGridRenderer` 裡共有 40 個 `lockupViewModel`：

| 所在位置 | `contentType` | 數量 | 有頭像 |
|---|---|---|---|
| `richItemRenderer` | `LOCKUP_CONTENT_TYPE_VIDEO` | 19 | 19 |
| `richSectionRenderer` › `brandVideoShelfRenderer` | `LOCKUP_CONTENT_TYPE_VIDEO` | 17 | 17 |
| `richItemRenderer` | `LOCKUP_CONTENT_TYPE_PLAYLIST` | 1 | 0 |
| `adSlotRenderer` › `inFeedAdLayoutRenderer` | 沒有這個欄位 | 3 | 0 |
| 合計 | | 40 | 36 |

- 影片卡片 36 張，36 張都有頭像。
- 播放清單卡片與廣告裡的卡片沒有頭像。
- Shorts 卡片是 `shortsLockupViewModel`（18 個），不是 `lockupViewModel`，不算在上表。

## 3. 給 sa 與實作的提醒

- 頭像網址在首頁回應裡，不用另外送請求（REQ-YT-105）。
- 播放清單卡片沒有頭像，要有不畫頭像的版面。
- 續頁的回應沒有讀。續頁的卡片有沒有同樣的欄位，未確認。
