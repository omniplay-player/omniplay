# qa 觀察：OBS-BATCH-2（Disney+ 網頁版，第 2 批）

- **日期：** 2026-12-24 07:36～07:55
- **租約：** OBS-BATCH-2（`--service disney`），07:55 已歸還。
- **方式：** 9336 的 Chrome profile，開在 `tools/headless.sh` 裡，經 CDP 操作。CDP 只讀，只用滑鼠事件與頁面內的點選。做完回到 `about:blank`，用 CDP `Browser.close` 關閉，沒有登出。
- **記錄規則：** 只記主機、路徑、查詢參數的鍵名、欄位名稱與型別、數量、語言代碼。不記片名、id、類型名稱、設定檔名稱與帳號資料。不截圖。
- **項目清單：** `handoff/NF-OBS-NEXT-pm.md` 的「下一批」第 2 批。

## 結論

| 項目 | 結論 |
|---|---|
| 第 70 項：格狀頁 | 分頁是頁面回應的 `containers[]`，每個分頁 1 個 `set`。切換分頁送 `GET /explore/v1.21/set/<id>`。捲到底送同一個請求，多 1 個查詢鍵 `after`。卡片欄位見下方 |
| 第 70 項 (4)：電影詳細頁 | 做完。`actions[].type` 有 `playback`、`trailer`、`modifySaves`、`download`、`share`。容器 3 種 |
| 第 21 項：自動預告 | 卡片停留 10 秒、詳細頁停留 10 秒，都沒有影片元素，沒有自動播預告。這 2 段沒有 `mediaPayload`，沒有 license 請求 |
| 第 21 項：播放 | 每次播放送 1 次 `mediaPayload`（`POST /v7/playback/ctr-regular`）、1 次 license。播放清單的 `#EXT-X-KEY` 只有 `METHOD=SAMPLE-AES-CTR` |
| 第 28 項 O5 | 符合預期。`playhead` 存在，`status` 是 `PlayheadFound`。`position` 的單位是秒，和 `getUserState` 的位置相差 0 秒 |
| 第 28 項 O6 | 符合預期。`getUpNext` 有送出（每次播放 1～2 次）。`upNext.items[]` 沒有位置或進度的欄位 |
| 第 30 項 (b) | 第 1 次播放選到的音軌 = 設定檔的 `playbackLanguage`。片子沒有這個語言時，選 `en` |
| 第 30 項 (c) | 播放中換音軌，網頁版會改設定檔的 `playbackLanguage`。之後同一部片與另一部片都用新的語言。沒有看到每部片各自記住的證據 |
| 帳號變更 | (c) 把設定檔的 `playbackLanguage` 改成 `en`。07:53 用同樣的方法改回原本的值，已確認還原 |
| license 釋放 | 10 次播放離開播放頁後，都沒有看到釋放的請求。之後的播放都成功，沒有並行串流的錯誤 |

## 第 70 項：「電影」「影集」格狀頁

### 請求

| 動作 | 請求 | 查詢鍵 |
|---|---|---|
| 開頁 | `GET /explore/v1.21/page/page-<id>` | `disableSmartFocus`、`enhancedContainersLimit`、`limit` |
| 開頁（第 1 個分頁）、切換分頁 | `GET /explore/v1.21/set/<id>` | `layoutId`、`limit`、`pageId`、`pageResolutionId`、`pageStyle`、`setResolutionId`、`setStyle`、`skipEligibilityCheck` |
| 捲到底（`grid-pagination-spy` 進入畫面） | `GET /explore/v1.21/set/<id>` | 上一列的鍵，加 `after` |

- 「電影」頁：第 1 個分頁 31 張，`pagination.hasMore` 是 `false`。第 2 個分頁一開始 48 張，捲動 2 次後 144 張，送 2 次有 `after` 的請求。
- 每頁回應 48 張（`items[]` 是 `arr(48)`）。
- `after` 的值推測是上一頁回應的 `cursorPagination.next` [不確定]：只記了鍵名，沒有比對值。
- 「影集」頁：11 個分頁，第 1 個分頁 7 張，捲到底沒有新的請求。
- 點第 6 個分頁沒有切換（分頁列可能要先捲動）。只確認了第 1、2 個分頁。

### 分頁的名稱與數量

- 來源是頁面回應 `data.page.containers[]`。「電影」頁 17 個，「影集」頁 11 個，和畫面的分頁（`role=tab`）數量相同。
- 每個容器：`type`（`set`）、`id`、`style.name`（`standard_art_dense`）、`visuals.name`（分頁名稱，字串）、`items[]`（空陣列）、`pagination`（`hasMore`、`hasPrev`、`currentOffset`、`totalCount`）、`cursorPagination`（`previous`、`next`）、`params`（`pageStyle`、`pageResolutionId`、`setResolutionId`、`setStyle`、`skipEligibilityCheck`、`pageId`、`layoutId`）、`refresh`（`policy`、`ttlSeconds`）。
- 頁面的 `data.page.style.name` 是 `standard_emphasis_with_navigation`。`visuals.title` 是頁面名稱，`visuals.emptyState` 有空頁的文字。

### 格狀卡片的欄位（`data.set.items[]`）

| 欄位 | 型別 |
|---|---|
| `type` | 字串，`view` |
| `id`、`refreshId` | 字串 |
| `actions[]` | 1 個：`type` `browse`、`pageId`、`deeplinkId`、`navDeeplinkId`、`pageStyle.name`（`details_standard`）、`visuals.title`、`visuals.displayText`、`infoBlock` |
| `visuals.title` | 字串 |
| `visuals.description.brief`、`medium`、`full` | 字串 |
| `visuals.metastringParts.genres.values[]` | 字串陣列 |
| `visuals.metastringParts.ratingInfo.rating.text`、`imageId`、`advisories[]` | 字串、字串、陣列 |
| `visuals.metastringParts.releaseYearRange.startYear` | 字串（4 位數字） |
| `visuals.metastringParts.runtime.runtimeMs`、`visuals.durationMs` | 數字 |
| `visuals.isUnavailable` | boolean |
| `visuals.badges.slot2`：`style`、`brief`、`full`、`displayTextTts` | 字串 |
| `visuals.networkAttribution.slug`、`ttsText` | 字串 |
| `visuals.videoArtwork.full_bleed.videoId` | 字串 |
| `visuals.artwork.<用途>.<種類>.<比例>` | 圖片 id，用途有 `center`、`collection`、`details`、`fixed`、`hero`、`imax`、`matchup` 等 |
| `personalization.pid` | 字串 |
| `infoBlock` | 字串 |

- set 本身：`type`、`id`、`visuals.name`、`items[]`、`pagination`、`cursorPagination`、`params`、`infoBlock`。

### 電影詳細頁（第 68 項沒做完的部分）

- 進入方式：在格狀頁取卡片連結（`/browse/entity-<id>`），用網址前往，沒有點海報。
- 請求：`GET /explore/v1.21/page/entity-<id>`。
- `data.page.actions[].type`：`playback`、`trailer`、`modifySaves`、`download`、`share`。`playback` 有 `resourceId`、`contentType`（`vod`）、`options[].type`（`from_beginning`）、`availId`、`deeplinkId`、`upNextId`、`internalTitle`。
- `data.page.containers[]`：`type` 有 `set`、`details`。`style.name` 有 `standard_art`（推薦）、`standard_compact_list`（額外收錄）、`movie_details_container_style`（詳細資料）。
- 畫面元素：`playback-action-button`、`trailer-action-button`、`add-to-watchlist-button`、`details-page-tab` 3 個（影集是 4 個）。「詳細資料」分頁的元素和影集相同。
- 播放按鈕的文字：沒有進度是「播放」，有進度是「繼續」。

## 第 21 項：卡片停留與詳細頁

| 段落 | 時間 | 影片元素 | `mediaPayload` | 播放清單 | license |
|---|---|---|---|---|---|
| 首頁卡片停留 | 10 秒 | 0 個 | 0 次 | 0 個 | 0 次 |
| 電影詳細頁 | 10 秒 | 0 個 | 0 次 | 0 個 | 0 次 |
| 每次播放 | 約 10～20 秒 | 2 個 | 1 次 | 5～7 個 | 1 次 |

- 卡片停留時只多送 1 次 `set` 與 4 次 `pcs.bamgrid.com` 的設定請求，沒有預告。
- 詳細頁的預告要按 `trailer-action-button`，本次沒有按。
- 播放：
  - `mediaPayload`：`POST disney.playback.edge.bamgrid.com/v7/playback/ctr-regular`。
  - 憑證：`GET playback-certs.bamgrid.com/static/v1.0/widevine.bin`，每次 1 次。
  - license：`POST disney.playback.edge.bamgrid.com/widevine/v1/obtain-license`，每次 1 次。
  - 另送 `GET /explore/v1.21/playerExperience/<id>`（v1.21 與 v1.6 各 1 次）、`GET /v2/media/<id>/thumbnails`。
- `#EXT-X-KEY`：2 部片的主播放清單與媒體播放清單共 6 行，全部是 `METHOD=SAMPLE-AES-CTR`。
- 主播放清單：`#EXT-X-STREAM-INF` 12～14 個。音軌分 3 組（`eac-3`、`aac-128k`、`aac-64k`），每種語言在每組都有。

## 第 28 項：O5、O6

- 播放方式：首頁「繼續觀看」排（4 張）的第 1 張卡片，播放約 20 秒後回到 `about:blank`。這部是電影。
- O5：
  - `mediaPayload` 回應有 `playhead`：`position`（數字）、`status`（字串）、`last_modified`（字串，日期時間）。
  - `status` 是 `PlayheadFound`。沒有進度的片是 `NoPlayhead`（4 次）。
  - 首頁「繼續觀看」的 `set` 回應：`items[].personalization.userState.progress.secondsRemaining`（數字）、`progressPercentage`（數字）。
  - 片長（`runtimeMs` ÷ 1000）−`secondsRemaining` = 30。`playhead.position` = 30。相差 0 秒，單位是秒。
  - 影片元素的 `currentTime` 不能當作片中位置：沒有進度的片在開播 5 秒時是 21.3。
- O6：
  - `GET /explore/v1.21/upNext`，查詢鍵 `contentId`。每次播放送 1～2 次。
  - `data.upNext.items[]`（10 個）：`type`（`upNext`）、`sequentialEpisode`（boolean）、`item.type`（`view`）、`item.id`、`item.actions[]`（`playback`、`browse`）、`item.visuals`（`title`、`description`、`prompt`、`metastringParts`、`artwork`、`durationMs`、`itemPrompt`、`isUnavailable`）。
  - 沒有位置或進度的欄位，只有片長（`durationMs`、`runtimeMs`）。

## 第 30 項：預設音軌

- 設定檔的語言欄位：GraphQL `me` 的 `account.activeProfile.attributes.languagePreferences`，鍵 `playbackLanguage`、`subtitleLanguage`、`appLanguage`、`subtitlesEnabled`、`preferSDH`、`preferAudioDescription`。觀察前 `playbackLanguage` 是 `cmn-TW`，`subtitleLanguage` 是 `zh-Hant`。
- 主播放清單的音軌（`#EXT-X-MEDIA TYPE=AUDIO`）：每條都是 `AUTOSELECT=YES`，沒有 `DEFAULT` 屬性。播放器不是依播放清單的預設選軌。
- 判斷選到的音軌：看播放器請求的音軌播放清單名稱中的語言代碼，並看播放器「音訊選項」選單的勾選項。

### (b) 第 1 次播放

| 片 | 播放前 | 有 `cmn-TW` 音軌 | 選到的音軌 |
|---|---|---|---|
| A（電影） | 「播放」 | 有 | `cmn-TW` |
| C（電影） | 「播放」 | 沒有（有 `en` 等 20 種） | `en` |

- 有和設定檔相同的語言時，選這個語言。沒有時選 `en`。`en` 是不是原文音軌：不確定。

### (c) 換音軌之後

| 步驟 | 選到的音軌 | 設定檔的 `playbackLanguage` |
|---|---|---|
| 1. 播 A，在「音訊選項」選 English | `cmn-TW`，換成 `en` | 送 `updateProfileLanguagePreferences`，變成 `en` |
| 2. 離開，從詳細頁重播 A | `en` | `en` |
| 3. 播 B（電影，之前播過 1 次） | `en` | `en` |
| 4. 還原：播 A，選 Chinese | `en`，換成 `cmn-TW` | 送 `updateProfileLanguagePreferences`，變回 `cmn-TW` |

- 換音軌的請求：`POST /v1/public/graphql`，`operationName` 是 `updateProfileLanguagePreferences`。`variables.input` 的鍵：`playbackLanguage`、`subtitleLanguage`、`subtitlesEnabled`、`preferSDH`、`preferAudioDescription`。
- 服務記住的是設定檔的語言，不是每部片的選擇。B 之前用 `cmn-TW` 播過，換成 `en` 後也跟著用 `en`。
- 每部片各自記住的可能：步驟 2 的結果和設定檔相同，所以分不出來。沒有證據 [不確定]。
- 還原後確認：`playbackLanguage` 是 `cmn-TW`，`subtitleLanguage` 是 `zh-Hant`，其他 4 個鍵和觀察前相同。

## 播放與帳號的紀錄

- 共播放 10 次，每次 10～20 秒（要開選單的幾次超過 10 秒）。
  - 片 A 播了 5 次（1 次第 1 次播放、3 次換音軌與重播、1 次還原）。A 原本沒有進度，現在有進度。
  - 片 B 播 2 次，片 C 播 1 次，原本都沒有進度。
  - 「繼續觀看」第 1 張播 1 次，從原本的位置往後約 20 秒。
  - 另有 1 次因為詳細頁還沒載入完，沒有開始播放。
- license：每次播放 1 次 license 請求。離開播放頁後沒有看到釋放的請求。下一次播放都成功，沒有並行串流的錯誤。
- 設定檔的 `playbackLanguage` 改過 1 次，已還原。其他帳號設定沒有改。沒有加入片單，沒有登出。
