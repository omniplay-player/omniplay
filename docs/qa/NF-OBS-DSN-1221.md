# qa 觀察：Disney+ 網頁版的預告與進度（NF-OBS 第 55～58 項、第 28 項 O1～O4）

- **日期：** 2026-12-21 23:07～23:16
- **租約：** Disney+ `NF-OBS-DSN`（lead 發，到 00:07）。做完後歸還。
- **瀏覽器：** lead 開的測試瀏覽器 CDP 9335（Chrome 156，視窗 1920x993）。沒有用 9336。
- **方式：** CDP 只讀：`Network` 事件與回應本文，`Runtime.evaluate` 只讀 DOM。操作只有 `Page.navigate`、點季選單、點 1 次預告鍵、`history.back()`。沒有在頁面插入攔截程式。
- **記錄規則：** 只記主機與路徑、欄位名稱、型別、個數、「相同或不同」。不記值、片名、id、cookie、token、license 內容。不截圖。
- **播放：** 只播 1 次預告（第 57 項），約 24 秒。沒有播正片。結束時瀏覽器在 `about:blank`，瀏覽器由 lead 關。

## 結論

| 項目 | 結果 |
|---|---|
| 55 預告的位置 | 詳細頁上方動作列的第 2 個鍵（播放鍵的右邊），圖示鍵 48x48，`aria-label` 是「預告」，`data-testid=trailer-action-button`。另外「額外收錄」分頁的第 1 個項目也是同一個預告 |
| 55 點了怎麼播 | 換到播放器頁面 `/zh-hant/play/<id>`，和正片相同的整頁播放器。不是在詳細頁中播放。`document.fullscreenElement` 是 null（不是瀏覽器全螢幕） |
| 56 預告 id 的來源 | `getPage`（`/explore/v1.21/page/entity-<id>`）的 `data.page.actions[]`，`type` 是 `trailer` 的動作 |
| 56 omniplay 現有的請求 | 同一個端點 `getPage`。omniplay 用 `v1.10`（`src/disney_catalog.rs` 的 `EXPLORE_VERSION`），網頁版用 `v1.21`。**[不確定]** `v1.10` 的回應有沒有 `trailer` 動作，qa 沒有驗證 |
| 57 scenario | `POST /v7/playback/ctr-regular`。和 omniplay 正片的 `SCENARIO`（`ctr-regular`）相同 |
| 57 加密 | 有加密。分段的 rendition 名稱有 `CENC_CTR`。先取 `playback-certs` 的 `widevine.bin`，再送 license |
| 57 license | `POST /widevine/v1/obtain-license` 1 次（200） |
| 57 結束 | 離開播放器後沒有 release 類的請求，也沒有新的分段請求（0 個）。播放器頁面期間沒有其他 license 請求 |
| 58 沒有預告的片 | 動作列沒有預告鍵（播放鍵右邊直接是加入片單鍵）。影集沒有「額外收錄」分頁。電影可能仍有「額外收錄」分頁（其他影片） |
| O1 | 符合預期。3 個欄位都有，`deeplinkId` 相同，`options[].type` 是 `resume` |
| O2 | 符合預期。有 `focus.seasonId`，季相同 |
| O3 | 和預期不同的部分：第 1 次開詳細頁時沒有 `getSeason`，集清單在 `getPage` 內。換季時才送 `getSeason`。其他符合預期 |
| O4 | 符合預期。都有，片長相同，`setId` 相同 |

## 第 55 項：預告的位置

看了 14 部片的詳細頁（首頁的連結，依序開，不播放）：影集 4 部、電影 10 部。

| 種類 | 部數 | 動作（`data.page.actions[].type`） | 分頁 |
|---|---|---|---|
| 電影，有預告 | 9 | `playback`、`trailer`、`modifySaves`、`download`、`share` | 推薦影片、額外收錄、簡介（1 部另有「版本」） |
| 電影，沒有預告 | 1 | `playback`、`modifySaves`、`download`、`share` | 推薦影片、額外收錄、版本、簡介 |
| 影集，有預告 | 1 | `playback`、`trailer`、`modifySaves`、`share` | 集數、推薦影片、額外收錄、簡介 |
| 影集，沒有預告 | 3 | `playback`、`modifySaves`、`share` | 集數、推薦影片、簡介 |

- 電影與影集的預告鍵位置相同：動作列的第 2 個，播放鍵（110x48）右邊 20 px。
- 預告鍵是連結（`<a>`），`href` 是 `/zh-hant/play/<預告的 deeplinkId>`。
- 「額外收錄」分頁：`data.page.containers[]` 中 `style.name` 是 `standard_compact_list`、`visuals.name` 是「額外收錄」的容器。
  - 項目的 `visuals` 有 `title`、`durationMs`、`artwork`、`description`。
  - 項目只有 `playback` 動作。
  - 檢查了 2 部有預告的片（電影 1 部、影集 1 部）。2 部都是：`trailer` 動作的 `deeplinkId` 等於「額外收錄」第 1 個項目的播放 `deeplinkId`。
- 這個網頁版的詳細頁沒有「預告」分頁。

## 第 56 項：預告 id 的欄位

- 請求：`GET /explore/v1.21/page/entity-<id>`，query 鍵 `disableSmartFocus`、`enhancedContainersLimit`、`limit`。
- 欄位：`data.page.actions[]` 中 `type` 是 `trailer` 的物件（電影與影集相同）。

| 鍵 | 型別 |
|---|---|
| `type` | string（`trailer`） |
| `deeplinkId` | string |
| `resourceId` | string |
| `availId` | string |
| `internalTitle` | string |
| `options` | array（每項 `displayText`、`infoBlock`、`type`；`type` 是 `from_beginning`） |
| `visuals` | object（`displayText`） |

- 和正片的 `playback` 動作比較，`trailer` 動作沒有 `contentType`、`legacyPartnerFeed`、`partnerFeed`、`upNextId`。
- 播預告時，`mediaPayload` 本文的 `playbackId` 等於 `trailer` 動作的 `resourceId`，不等於正片的 `resourceId`。
- omniplay 的詳細頁也用 `getPage`（`entity_page`），query 和網頁版相同 3 個鍵。版本是 `v1.10`，網頁版是 `v1.21`。omniplay 讀 `actions[]` 的 `playback` 動作（`src/disney_play.rs`），沒有讀 `trailer`。

## 第 57 項：播 1 次預告

操作：在有預告的電影詳細頁點預告鍵。在播放器頁面停約 24 秒。用 `history.back()` 回詳細頁，再到 `about:blank`。

| 時間 | 請求 | 狀態 |
|---|---|---|
| 0 秒 | `GET /explore/v1.21/playerExperience/<id>` | 200 |
| 1 秒 | `POST disney.playback.edge.bamgrid.com/v7/playback/ctr-regular` | 200 |
| 2 秒 | `GET .m3u8`（主清單，rendition 名稱有 `CENC_CTR`） | 200 |
| 2 秒 | `GET playback-certs.bamgrid.com/static/v1.0/widevine.bin` | 200 |
| 2 秒 | `POST disney.playback.edge.bamgrid.com/widevine/v1/obtain-license` | 200 |
| 2 秒 | `GET /v2/media/<id>/thumbnails` | 200 |

- `mediaPayload` 本文的鍵：`playbackId`、`playback`（`attributes`、`adTracking`、`tracking`）、`allowedCreatives`、`allowedInsertionVisuals`、`targeting`。
  - `attributes` 的鍵：`resolution`、`supportsVp9Hdr`、`protocol`、`assetInsertionStrategies`、`playbackInitiationContext`、`frameRates`、`videoSegmentTypes`、`encryption`、`codecs`、`maxSlideDuration`、`supportsPlaylistFiltering`、`promosSupported`、`iframe`。
- 播放器頁面期間的分段請求 9 個，`obtain-license` 1 次。
- 離開後 6 秒內：
  - 沒有 `/playback/`、`obtain-license`、release 類的請求。
  - 分段請求 0 個。
  - 有 `GET /explore/v1.21/page/entity-<id>`（回詳細頁重讀）。
- **[不確定]** 畫面：播放器頁面中，第 1 個 `<video>` 的大小是 0x0，`currentTime` 是 0。播放器可能用另一個元素顯示畫面。qa 沒有再播 1 次確認。
- **[不確定]** 網頁版正片的 scenario 這次沒有觀察（不播正片）。表中的「相同」是和 omniplay 的 `SCENARIO` 比較，它的來源是 `docs/qa/D0.md` T2 的網頁版觀察。

## 第 58 項：沒有預告的片

- 影集（3 部）：動作列是播放鍵與加入片單鍵。分頁是集數、推薦影片、簡介。沒有預告鍵、沒有「額外收錄」，也沒有空位或「沒有預告」的文字。
- 電影（1 部）：動作列是播放鍵與加入片單鍵（加入片單鍵在 x=201，也就是有預告時預告鍵的位置）。分頁仍有「額外收錄」（12 個項目）與「版本」。

## 第 28 項 O1～O4（不播放）

- 影集：「繼續觀看」排中唯一有集資料（`episodeNumber`）的項目所屬的影集。帳號已有看過一部分的影集，不需要先播。
- 開詳細頁時的請求：`getPage`（`/explore/v1.21/page/entity-<id>`）1 次，`POST /explore/v1.21/userState` 1 次。沒有 `getSeason`。

| 編號 | 結果 |
|---|---|
| O1 | `type` 是 `playback` 的動作有 2 個。第 1 個的 `options[].type` 是 `resume`，第 2 個是 `from_beginning`。2 個都有 `deeplinkId` 與 `visuals.displayText`。第 1 個的 `deeplinkId` 和集清單中有進度的那一集的播放 `deeplinkId` **相同** |
| O2 | `episodes` 容器有 `focus`，鍵是 `seasonId`（string）與 `itemId`（string）。`focus.seasonId` 和 O1 那一集的季**相同**。`focus.itemId` 也是那一集 |
| O3 | 見下方 |
| O4 | `getSet` 的 4 個項目都有 `personalization.userState.progress` 與 `visuals.durationMs`（number）。影集項目的 `durationMs` 和集清單中那一集的 `durationMs` **相同**。這一排的 `setId` 和 `CONTINUE_WATCHING_SET` **相同** |

O3：

- 第 1 次開詳細頁：
  - `getPage` 的 `episodes` 容器有 5 季。只有 `focus.seasonId` 的那一季帶 `items`（15 集），其他 4 季的 `items` 是空的。
  - 集的 `personalization` 只有 `pid`，沒有 `userState`。
  - `POST /explore/v1.21/userState` 本文 `pids` 15 個，和 `items` 的 `pid` 全部相同。
- 換季（季選單選第 2 季）：
  - 送 `GET /explore/v1.21/season/<id>`（query 鍵 `limit`），`data.season.items` 15 個，`personalization` 只有 `pid`，沒有 `userState`。
  - 接著送 `POST /explore/v1.21/userState`，`pids` 15 個，和這一季的 `pid` 全部相同。
- `userState` 的回應：`data.entityStates.<pid>` 的鍵只有 `progress`。`progress` 的鍵是 `progressPercentage`、`secondsRemaining`。
- `getPage` 的 `data.page.personalization` 有 `pid` 與 `userState`（`inWatchlist`、`progress`），`progress` 的鍵相同。

## 其他

- 網頁版的 explore 版本是 `v1.21`（`getPage`、`getSet`、`getSeason`、`userState`、`deeplink`、`globalNav`、`playerExperience`）。omniplay 是 `v1.10`。
- 季選單的選項是「第 1 季」～「第 5 季」（`role=option`）。
- O5、O6 這次沒有做（lead）。
