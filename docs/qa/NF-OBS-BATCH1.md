# qa 觀察：Netflix 第 1 批（第 67、72、73、71、15、47 項與 UX-REMIND 請求）

- **交接：** lead `wt/lead-build/qa-obs-batch1-lease.md`、`wt/lead-build/qa-obs-batch1-remind.md`，pm `handoff/NF-OBS-NEXT-pm.md` 的「下一批」第 1 批。
- **日期：** 2026-12-24 07:13～07:32。租約 `OBS-BATCH-1`，07:32 歸還。
- **方式：** 9336 的無頭 Chrome（`Chrome/156.0.8078.47`），用 `tools/headless.sh` 開，CDP。選第 2 個設定檔。每次做完回到 about:blank。最後用 `Browser.close` 關掉，沒有登出。
- **記錄規則：** 只記請求名稱、persistedQuery id、鍵名、`__typename`、型別、enum 值、數字位數。字串寫成格式：`a{n}` 是 n 個英文字母，`9{n}` 是 n 位數字。不記片名、類型名稱、通知內容、帳號資料。

## 第 67 項：「最新熱門」頁與通知鈴

### 「最新熱門」頁（`/latest`）

- 開頁時的請求：
  - `CLCSInterstitialLolomo`（`2100e115-7746-4166-b091-6edba2d2511d` v102）。變數有 `format`、`resolutionMode`、`commonParameters.isGamesTabEnabled`，和首頁相同。
  - 卡片的 `MiniModalByVideoIdQuery`（`7e4f6a88-bb00-480a-b4eb-317dce479776` v102）。首頁用的是 `MiniModalQuery`（`2ecba4cb-1b9a-40b4-b296-7aa0184f24d6`）。
  - 往下捲時：Falcor `POST /nq/website/memberapi/release/pathEvaluator`，表單鍵是 `path`、`authURL`。`path` 有 3 個：
    - `["locos",<loco id>,{"from":4,"to":50},"componentSummary"]`
    - `["locos",<loco id>,{"from":4,"to":50},"page",0,{"from":0,"to":20},"itemSummary"]`
    - `["locos",<loco id>,{"from":4,"to":50},"page",0,{"from":0,"to":20},"reference",["availability","episodeCount","inRemindMeList","queue","summary"]]`
  - `<loco id>` 的格式：`NES_` 加 30 位英數字，再加 `_p_` 與 13 位數字。
- 前 4 排（0～3）不另送請求，在頁面內建的 Falcor 快取（`netflix.falcorCache`）裡。最上層的鍵有 `lolomoByCategory`、`locos`、`lists`、`videos`。
  - `lolomoByCategory.comingSoon`：`$type` 與 `value[]`（指向 `locos` 的路徑）。
  - `locos.<loco id>`：`0`～`3`（每排是 `$type`＋`value[]`）、`meta.responseExpiration`（數字）、`meta.statusCode`、`componentSummary.value`（`id`、`length`、`requestId`、`expires`）、`continueWatching`。

### 通知鈴

- 按通知鈴不送請求。通知的資料在頁面內建的 GraphQL 快取（`netflix.reactContext.models.graphql.data`）。
- 位置：`ROOT_QUERY.notifications(…)`，參數的鍵是 `first`、`options`。

| 欄位 | 型別 |
|---|---|
| `notifications.__typename` | `NotificationsConnection` |
| `notifications.totalCount` | 數字 |
| `notifications.edges[]` | 陣列（這次 8 項），每項 `__typename` 是 `NotificationEdge` |
| `edges[].node` | 指向 `Notification` |
| `Notification` | `id`、`isRead`（布林）、`contentType`、`createdAt`、`messageName`、`messageId`（字串）、`landingPage`（這次是 null） |
| `Notification.text` | `NotificationText`：`header`、`body`、`tts`、`textTarget`、`targetUrl`（字串） |
| `Notification.image` | `NotificationImage`：`url`、`altText`、`imageTarget`、`targetUrl`（字串） |
| `Notification.trackingInfo` | `TrackingInfo`：`action`、`messageId`、`notificationItemType`（字串）、`titleId`、`trackId`（數字） |

- 頁面上通知項目的 `data-uia`：`navigation+notifications+item`（8 個），未讀標記是 `notification-badge`。

## 第 72 項：「依語言瀏覽」頁

- 頁面有 2 個選單：`BBLFilterOptionsDropDown`（原音、配音、字幕）與 `BBLFilterLanguageDropDown`（語言，30 項，前 3 項和第 1 個選單相同）。**沒有排序的選單。**
- 選單的每個選項是連結，不是請求：
  - 第 1 個選單：`/browse/original-audio`、`/browse/audio`、`/browse/subtitles`。
  - 語言：`/browse/<原音、配音或字幕>/<genre id>/<語言代碼>`，例如 `/browse/audio/9{8}/fr-ca`。
- 選單的選項在開頁時已經在頁面中，不另送請求。
- 開頁（`/browse/original-audio`）：
  - `CLCSInterstitialLolomo`。
  - Falcor `["genres",<6 位數字>,"su",{"from":0,"to":48},"reference",["availability","episodeCount","inRemindMeList","queue","summary"]]`。
  - 往下捲時：`{"from":49,"to":96}` 的 `itemSummary` 與 `reference`。
  - 頁面的 Falcor 快取最上層有 `genres`。
- 改選項（配音、選語言）時的 Falcor `path`：
  - `["genres",<8 位數字>,["id","listId","name","requestId","trackIds"]]`
  - `["genres",<8 位數字>,"su","requestId"]`
  - `["genres",<8 位數字>,"su",{"from":0,"to":48},"itemSummary"]` 與同範圍的 `reference`。
- 回應（`jsonGraph`）：
  - `genres.<id>`：`id`（數字）、`listId`、`name`、`requestId`（字串）、`trackIds.value`（`trackId`、`trackId_jaw`、`trackId_jawEpisode`、`trackId_jawTrailer`，數字）。
  - `videos.<id>`：`availability.value`（`isPlayable`、`unplayableCause`）、`episodeCount`、`inRemindMeList`、`queue.value`（`available`、`inQueue`）、`summary.value`（`id`、`isOriginal`、`type`、`unifiedEntityId`）。
- 格狀清單用 Falcor 的 `genres.<id>.su`（從 0 開始，每次 49 項）。

## 第 73 項：首頁卡片的圖

- 首頁的資料在頁面內建的 GraphQL 快取。卡片圖是 `PinotContextualArtwork` 的 `artwork(…)` 欄位，參數如下（網頁程式的常數）：
  - `params.artworkType`：`SDP`
  - `params.dimension`：`{"width":342,"height":192}` 與 `{"width":665,"height":375}` 2 組
  - `params.features`：`{"enableLockBadgeChecks":true,"fallbackStrategy":"STILL"}`
  - 同參數另有 `allArtworksByEventState(…)`，多 `supportedCapabilities`（`canHandleLiveEventState`、`canHandleLiveOnChannelEventState`，都是 true）。
- `artwork` 的值：`__typename`、`url`、`key`（字串）、`width`、`height`（數字）。
- `topContentTypeBadge`：頁面的 GraphQL 快取與 Falcor 快取都沒有這個字。
- 角標：首頁的一般卡片（`data-uia=standard-card`，147 張）裡沒有角標的元素。只有「繼續觀看」的集卡片有 `card-image-logo`（7 張）。服務自製內容的角標在圖片本身，沒有獨立的欄位或元素。
- 沒有比對自製片與非自製片的圖參數。首頁的 GraphQL 實體（`Show`、`Movie`）沒有自製的欄位。依語言瀏覽頁的 Falcor `summary.isOriginal` 有。**[不確定]**

## 第 71 項：評分的寫入

- 片子：83162991（原本沒有評分）。
- 開始前：`DetailModal` 的 `thumbRating` 與 `thumbsRating` 都是 `THUMBS_UNRATED`。

| 操作 | 請求 | `variables` | 回應 | HTTP |
|---|---|---|---|---|
| 按「讚」 | GraphQL `SetEntityThumbRating`（`41504e1e-dbdf-4ef9-9883-ddcca93eed94` v102） | `entityId`（字串，`a{5}:9{8}`）、`rating`（`THUMBS_UP`）、`trackId`（數字）、`enableEntityCapabilityStates`（false） | `data.setEntityThumbRating`（`SetEntityThumbRatingResult`）：`entity`（`Movie`：`thumbRating`、`unifiedEntityId`、`videoId`、`title`）、`errors`（null） | 200 |
| 再按 1 次（取消） | 同上 | 同上，`rating` 是 `THUMBS_UNRATED` | `entity.thumbRating` 是 `THUMBS_UNRATED` | 200 |

- 評分的選項：滑鼠移到 `thumbs-rate-button`，出現 `thumbs-selection-popover`，內有 `thumbs-down-button`、`thumbs-up-button`、`thumbs-wayup-button`。按讚後，讚的按鈕變成 `thumbs-up-rated-button`。
- 「不喜歡」與「超讚」送的值沒有實測。依命名推測是 `THUMBS_DOWN`、`THUMBS_WAY_UP` **[不確定]**。
- 目前的評分：`DetailModal` 回應的 `data.unifiedEntities[].thumbRating`（字串 enum）與 `thumbsRating`（同值）。
- 還原：結束後 `thumbRating` 是 `THUMBS_UNRATED`，和開始前相同。

## 第 15 項：片頭與「跳過片頭」

- 片子：《德魯納酒店》第 3 集（81205853），開始前已看完（書籤 4367 秒，長度 4429 秒）。網頁版從 0 秒開始播放。
- 時間線（第 1 次播放，約 200 秒）：

| 經過時間 | 影片時間 | 畫面上的按鈕 |
|---|---|---|
| 0 秒 | 還沒開始 | 沒有 |
| 2.0 秒 | 0.3 秒 | `player-skip-intro` 出現 |
| 8.6 秒 | 6.9 秒 | `player-skip-intro` 消失 |
| 到 198 秒 | 198 秒 | 沒有再出現 |

- 「跳過片頭」按鈕在影片 0.3～6.9 秒出現，大約 6.6 秒。沒有點它。消失的原因（片頭區段結束，或按鈕自動隱藏）沒有判斷 **[不確定]**。
- 片頭位置的欄位：manifest 是 `POST /msl/playapi/cadmium/licensedmanifest/1`，經 MSL 加密，CDP 讀不到內容。播放中的 Falcor 請求只有 `["videos",<id>,"current","preplay",<9 位數字>,"experience"]`。頁面的 Falcor 快取沒有這部片的資料。**沒有找到片頭區段的欄位。**
- 第 2 次（約 40 秒，為了讀 Falcor 快取）：從書籤 198 秒開始，沒有出現按鈕。
- 書籤：開始前 4367 秒，結束後 199 秒（看完的集改成 199 秒）。
- 停止：直接回到 about:blank，沒有找到播放器的返回鍵。log 沒有看到 license 釋放的請求（MSL 的請求看不到內容）。之後沒有再播放，下一次播放時要確認沒有 E123 **[不確定]**。

## 第 47 項：`recommendedMedia.audioTrackId`

- 沒有做完。manifest 經 MSL 加密，CDP 讀不到內容。

## UX-REMIND 請求

- 片子：「最新熱門」頁 Falcor 快取中 `availability.isPlayable` 是 false 的片（id 8 位數字），用 `/title/<id>` 開詳細頁，沒有點海報。
- 這部片的 Falcor：`availability.value.isPlayable` 是 false，`unplayableCause` 是 `NOT_AVAILABLE_FOR_ED`。這頁的 20 部未上線片中，17 部是 `NOT_AVAILABLE_FOR_ED`，3 部是 null。
- `DetailModal`：`isInRemindMeList` false、`isPlayable` false、`unplayableCauses` 是空陣列，另有 `isAvailable`、`isInRollingRemindersList`、`broadcastAvailabilityMessage`。
- 開始前：按鈕是 `add-to-remind-me`，`isInRemindMeList` 是 false。

| 操作 | 請求 | `extensions` | `variables` | 回應 | HTTP |
|---|---|---|---|---|---|
| 第 1 次按 | `AddReminder` | `persistedQuery.id` 是 `f207ca26-730b-46d5-955c-cbbe1b8c98cf`，`persistedQuery.version` 是數字，沒有其他鍵 | `entityId`：字串 `Video:<8 位數字>`。`trackId`：字串（8 位數字）。`enableEntityCapabilityStates`：false | `data.addUnifiedEntityToRemindMe`（`__typename` 是 `Movie`）：`isInRemindMeList` true、`isInPlaylist`、`playlistActions[]`（`REMOVE_REMIND_ME` 格式）、`unifiedEntityId`、`videoId` | 200 |
| 第 2 次按 | `RemoveReminder` | `persistedQuery.id` 是 `9068e090-bcd4-40ef-97cb-4503f8573a72`，其他相同 | 同上 | `data.removeUnifiedEntityFromRemindMe`：`isInRemindMeList` false，其他欄位相同，`playlistActions[]` 是 `ADD_REMIND_ME` 格式 | 200 |

- 每次按完，網頁版另外送 1 次 `UpdatePage`（`d7ba2a51-1706-49cc-bd21-5e851068fa7d`），HTTP 200。
- 按鈕的 `data-uia`：`add-to-remind-me` 和 `add-to-remind-me-added` 互換。
- 結束時：按鈕是 `add-to-remind-me`，`isInRemindMeList` 是 false，和開始前相同。
- **注意：** 2 個回應的 `isInPlaylist` 都是 true。結束後重讀「最新熱門」頁，這部片的 `queue.value.inQueue` 是 true（「我的片單」）。開始前沒有記錄 `inQueue`，所以無法確定是否原本就在「我的片單」 **[不確定]**。lead 判斷前不動它。
