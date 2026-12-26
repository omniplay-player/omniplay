# qa：Y-MEMBERS-OBS（YouTube 會員專屬影片的網頁版標示）

- 日期：2026-12-28
- 來源：queue-local 第 274 列，pm `handoff/Y-MEMBERS-OBS-pm.md`。
- 環境：lead 開的 2 個測試瀏覽器，都是無頭，加 `--mute-audio`。
  - 9337：已登入。介面語言是英文。
  - 9338：未登入，用暫時的設定檔。
- 方式：
  - 每頁用整頁載入（`Page.navigate`）。
  - 只讀頁面本來就有的 `window.ytInitialData` 與 `window.ytInitialPlayerResponse`，沒有另送請求。
  - 掃描與「member」「會員」有關的字串，只帶回欄位路徑、renderer 名稱、徽章的 style 與文字、數量。
  - 會員影片的 id 只記觀看頁用的 1 個。
- 沒有記 cookie、token、已訂閱頻道的名稱。沒有截圖。會員影片沒有播放：觀看頁回 `UNPLAYABLE`。
- 用的片：`Drblz9QAZYY`。它是已登入首頁「Get more from memberships」區塊的第 1 張，屬於 1 個公開頻道的會員專屬影片。

## 1. 標示的欄位（第 1 點）

網頁版有 2 種格式，欄位不同：

| 格式 | 出現的頁面 | 欄位路徑 | 值 |
|---|---|---|---|
| `lockupViewModel`（新格式） | 首頁、頻道頁、播放清單 | `lockupViewModel.metadata.lockupMetadataViewModel.metadata.contentMetadataViewModel.metadataRows[].badges[].badgeViewModel.badgeStyle` | `BADGE_MEMBERS_ONLY` |
| 同上 | 同上 | `…metadataRows[].badges[].badgeViewModel.badgeText` | `Members only` |
| `videoPrimaryInfoRenderer`（觀看頁的標題區） | 觀看頁 | `twoColumnWatchNextResults.results.results.contents[].videoPrimaryInfoRenderer.badges[].metadataBadgeRenderer.style` | `BADGE_STYLE_TYPE_MEMBERS_ONLY` |
| 同上 | 觀看頁 | `…badges[].metadataBadgeRenderer.label` | `Members only` |

- 新格式的徽章在標題下面的資料列（`metadataRows`），不在縮圖上（`thumbnailOverlays`）。
- 徽章的文字跟著介面語言。2 個瀏覽器都是英文介面，所以中文的文字沒有觀察。判斷要用 style，不用文字。

## 2. 各頁面（第 2、3 點）

| 頁面 | 未登入（9338） | 已登入，不是會員（9337） |
|---|---|---|
| 首頁 | 沒有會員影片 | 12 張有 `BADGE_MEMBERS_ONLY`，都在 `richSectionRenderer.content.brandVideoShelfRenderer` 區塊。區塊標題是「Get more from memberships」，按鈕連到 `/channel_memberships`（`FEchannel_memberships`） |
| 訂閱 | 沒有看（未登入沒有這頁） | 沒有會員影片 |
| 搜尋（`會員專屬`） | 結果沒有會員專屬影片，只有標題含「會員」的一般影片 | 同左 |
| 觀看頁（`Drblz9QAZYY`） | 標題區有 `BADGE_STYLE_TYPE_MEMBERS_ONLY`。推薦清單沒有會員影片 | 同左 |
| 頻道頁 | 有 `Members-only videos` 區塊（`shelfRenderer`）。12 張有 `BADGE_MEMBERS_ONLY`。另有「Our members」區塊（`recognitionShelfRenderer`） | 有 `Members-only videos` 與「Our members」區塊。這次的掃描沒有找到卡片的 `BADGE_MEMBERS_ONLY`（原因沒有查） |
| 頻道的「會員」分頁 | 分頁清單沒有這個分頁（`Home, Videos, Shorts, Playlists, Posts, Search`）。開 `/membership` 回到頻道首頁的內容 | 同左 |
| 播放清單（`UUMO` 加頻道 id，會員專屬影片清單） | 標題 `Members-only videos`。63 張有 `BADGE_MEMBERS_ONLY` | 同左（63 張） |

- 已是會員的狀態：未觀察（沒有會員帳號）。
- 會員專屬影片清單的 id 是 `UUMO` 加頻道 id 去掉 `UC` 的部分。

## 3. 點會員專屬影片時（第 5 點）

`ytInitialPlayerResponse.playabilityStatus`：

| 欄位 | 未登入 | 已登入，不是會員 |
|---|---|---|
| `status` | `UNPLAYABLE` | `UNPLAYABLE` |
| `errorScreen` 的 renderer | `playerLegacyDesktopYpcOfferRenderer` | 同左 |
| `errorScreen.playerLegacyDesktopYpcOfferRenderer.itemTitle` | `Members-only content` | 同左 |
| `errorScreen.playerLegacyDesktopYpcOfferRenderer.offerId` | `sponsors_only_video` | 同左 |
| `streamingData` | 沒有 | 沒有 |

- 2 個狀態都有 `reason` 鍵，但掃描沒有讀到文字。
- 未登入時，加入會員的按鈕帶 1 個對話方塊（`modalWithTitleAndButtonRenderer`），文字是「Sign in to become a member.」。頻道頁也有這個對話方塊。

## 4. omniplay 的回應與處理（第 4 點）

- omniplay 的 YouTube 目錄用 `WEB` 用戶端讀 InnerTube 的回應。**[推論]** 回應的格式和網頁版的 `ytInitialData` 相同，所以有第 1 節的欄位。這次沒有用 omniplay 實際讀同一部片的回應。
- main 的 `src/youtube_catalog.rs` 怎麼處理會員專屬（REQ-YT-041）：

| 格式 | 程式 | 結果 |
|---|---|---|
| `videoRenderer` 等舊格式 | `classify`（第 955 行）看 `badges[].metadataBadgeRenderer.style` 是 `BADGE_STYLE_TYPE_MEMBERS_ONLY` | 跳過，log `[youtube] catalog skipped … members=<n>` |
| `lockupViewModel` | `classify_lockup`（第 1054 行）只看縮圖上的徽章有沒有 `LIVE` | 不看 `badgeViewModel.badgeStyle`，會員專屬影片當成一般影片顯示 |

- **[推論]** 已登入首頁的 12 張與頻道頁、播放清單的會員專屬影片，omniplay 會顯示成一般卡片。按下後，觀看頁的回應是 `UNPLAYABLE`。
