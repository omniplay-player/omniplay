# qa 觀察：NF-OBS-12E16（還沒上線的集、我的清單、展開卡片、滾輪）

- **日期：** 2026-12-23 23:36～23:45
- **租約：** Netflix，NF-OBS-12E16。23:45 歸還。
- **方式：** 用 9336 的無頭 Chrome（`Chrome/156.0.8078.47`），CDP。使用者的 omniplay-dev 沒有在播放（log 最後幾行是設定檔切換失敗）。
- **動作：** `Page.navigate`，展開集清單的按鈕，我的清單按鈕（第 16 項），滑鼠移動與滾輪（`Input.dispatchMouseEvent`）。沒有點海報，沒有點集，沒有播放。每段結束時頁面轉到 about:blank。
- **記錄的範圍：** 欄位名稱、型別、布林值、文字格式（數字換成 N、M、D）、樣式數值、`operationName`。沒有記 cookie、token、集名、簡介。
- **注意：** 卡片的除錯腳本中斷 1 次，頁面停在 `/browse` 約 1 分鐘，之後轉到 about:blank。這段時間沒有點選。

## 第 12 項：還沒上線的集

樣本：《夢響年代》（81987919）。在「最新熱門」頁找到，是迷你影集。第 1～15 集已上線，第 16～22 集還沒上線，畫面寫「第 3 部將於 12 月 25 日上線」。

### 12e 回應的欄位（派工前提）

集的資料在 GraphQL 的 `__typename: "Episode"` 節點。開詳細頁時送出 `PreviewModalEpisodeSelector` 與 `PreviewModalEpisodeSelectorSeasonEpisodes`。

| 欄位 | 型別 | 可以播放的集（第 1 集） | 還沒上線的集（第 16 集） |
|---|---|---|---|
| `isAvailable` | boolean | `true` | `false` |
| `isPlayable` | boolean | `true` | `false` |
| `availabilityDateMessaging` | string 或 null | `null` | 文字，格式「於M月D日上線」，和畫面相同 |
| `unplayableCauses` | array 或 null | `null` | `[]`（空陣列） |
| `displayRuntimeSec` | number | 片長（秒） | `0` |
| `runtimeSec` | number | 片長（秒） | 有值（不是 0） |
| `liveEvent` | null | `null` | `null` |
| `hasRecurringReleases` | boolean | `false` | `false` |

- 第 16～22 集都是 `isAvailable: false`、`isPlayable: false`。第 1～15 集都是 `true`、`true`。
- 集的節點沒有日期時間的欄位（沒有 `availabilityStartTime`）。只有給畫面用的文字 `availabilityDateMessaging`。`availabilityStartTime`（ISO 8601，UTC，結尾 `Z`）只出現在 `LiveEvent` 節點。
- 影集節點（`Show`）也有 `isAvailable`、`isPlayable`、`hasRecurringReleases`。《夢響年代》的影集節點 `hasRecurringReleases` 的值這次沒有記。
- 第 64b 項的 `episodeAvailKeys`、`availVariants`：這部片的 GraphQL 回應沒有這 2 個鍵。
- 集節點的全部鍵名：`__typename`、`parentSeason`、`videoId`、`hideEpisodeNumbers`、`number`、`title`、`watchStatus`、`contextualSynopsis`、`runtimeSec`、`bookmark`、`playbackEntityRedirect`、`releaseYear`、`artwork`、`availabilityDateMessaging`、`displayRuntimeSec`、`entitlementState`、`isAvailable`、`isInRemindMeList`、`unifiedEntityId`、`unlockButton`、`liveEvent`、`isPlayable`、`unplayableCauses`、`hasRecurringReleases`、`isInPlaylist`、`isInRollingRemindersList`、`playlistActions`。

### 12a 位置

- 清單先列 10 集。點清單下方的展開按鈕（`data-uia=section-expand`）後列出 22 集。
- 還沒上線的集有列出，排在最後，順序和集數相同（第 16～22 集）。

### 12b 樣式（和可以播放的集比較）

| 項目 | 可以播放 | 還沒上線 |
|---|---|---|
| 列的 class | `titleCardList--container episode-item` | 多 `titleCardList--container--notplayable disabled` |
| 列的透明度 | 1 | 1 |
| 文字顏色 | 白色 rgb(255, 255, 255) | 相同 |
| 縮圖的透明度、濾鏡 | 1，沒有濾鏡 | 相同 |
| 進度條 | 沒有（這個帳號沒看過） | 沒有 |
| 播放圖示的元素 | 有 | 有（DOM 有元素，有沒有顯示沒有確認） |

透明度、顏色、縮圖都相同。差別在 class 與 12c 的文字。

### 12c 文字

| 位置 | 可以播放 | 還沒上線 |
|---|---|---|
| 第 1 行 | 集數 24px rgb(210, 210, 210)，集名 16px 白色 | 相同 |
| 集名右邊 | 片長（`duration`），16px 白色 | 上線日期「於M月D日上線」，16px 白色，在片長的位置 |
| 簡介 | 有，14px rgb(210, 210, 210) | 沒有 |

### 12d 操作

- 2 種列的 `tabindex` 都是 `0`，`Tab` 可以停在還沒上線的集。
- 列的 `cursor` 都是 `pointer`。
- 用 CDP 把滑鼠移到還沒上線的列，`:hover` 沒有成立，移到第 1 集時成立。[不確定] 滑鼠停在還沒上線的集時外觀有沒有改變，這次沒有測到。
- 沒有點。

### 12f 播放鍵

- 詳細頁的播放鍵寫「播放」，沒有集數。
- 清單中標示目前這一集（class `current`）的是第 1 集。

## 第 16 項：加入我的清單再移出

樣本：同一部《夢響年代》（81987919）。開始前按鈕是 `add-to-my-list`（沒有在清單裡）。

| 項目 | `AddToPlaylist` | `RemoveFromPlaylist` |
|---|---|---|
| 方法、路徑、狀態碼 | POST `/graphql`，200 | POST `/graphql`，200 |
| persistedQuery `id` | `f3ab760d-ce38-413a-b580-f97a5d22f242` | `c853d043-209a-48da-9f75-c33b61c1dc88` |
| persistedQuery `version` | 102 | 102 |
| 本文的鍵 | `operationName`、`variables`、`extensions` | 相同 |
| `variables` 的鍵 | `enableEntityCapabilityStates`（boolean）、`entityId`、`trackId` | 相同 |
| `entityId` 的格式 | 字串 `Video:<8 位數字>` | 相同 |
| `trackId` 的格式 | 字串，8 位數字 | 相同 |
| 回應 | `data.addEntityToPlaylist.entity` | `data.removeEntityFromPlaylist.entity` |

- 回應的 `entity` 欄位：`__typename`、`isInPlaylist`（boolean）、`isInRemindMeList`（boolean）、`title`、`unifiedEntityId`、`videoId`（number）。
- `trackId` 的來源：這一頁的 GraphQL 回應沒有同樣的值。[不確定] 可能來自頁面的 `reactContext` 或首頁的資料，這次沒有查。
- [不確定] `entityId` 的數字是不是就是片子的 id。只記了位數，沒有比對值。
- 結束時按鈕回到 `add-to-my-list`，這部片已經不在清單裡。

## 第 3 項：展開卡片的內容

- 首頁沒有「精彩冒險任君挑選」排，也沒有找到《不幸職業【鑑定士】實則最強》。這個設定檔的首頁排和使用者的不同。改用「想像力十足的奇幻節目」排的 1 部影集，與「當暗戀對象要你挑一部電影」排的 1 部電影。2 部都沒有進度。
- 卡片的大小：海報 270×152，展開後 405×385。

按鈕下面由上到下（y 是距卡片上緣的 px）：

| 行 | 影集 | 電影 |
|---|---|---|
| 第 1 行（y 約 303） | 「節目」、分級框「13+」、「迷你影集」、「高畫質」 | 「電影」、分級框「13+」、「1 小時 33 分鐘」、「高畫質」 |
| 第 2 行（y 約 340） | 3 個類型標籤 | 3 個類型標籤 |
| 介紹文字 | 沒有 | 沒有 |

- 第 1 行依 x 的順序：種類文字（x 16）、分級框（x 56）、季數或片長（x 108）、高畫質（x 180～221）。字級都是 16px。
- 類型標籤是 `evidence-text`，16px。
- 「動作滿檔的動漫作品」排有 1 部影集有進度，卡片不同：第 1 行是目前這一集的文字，第 2 行是進度「22 分鐘/23 分鐘」。沒有分級、季數與類型。

卡片展開時的請求與資料來源：

| 文字 | 來源 |
|---|---|
| 分級 | `DetailModal` 的 `data.unifiedEntities[].contentAdvisory.certificationValue` |
| 季數（「迷你影集」） | `DetailModal` 的 `data.unifiedEntities[].numSeasonsLabel` |
| 類型標籤 | `DetailModal` 的 `data.unifiedEntities[].moodTags[].displayName` |

- 展開時送 1 次 `DetailModal`（POST `/graphql`）。有進度的影集另送多次 `MiniModalQuery`。沒有 Falcor 的請求。

## 第 9 項：滾輪

1. 首頁的捲動是瀏覽器原生的。`window`、`document`、`document.scrollingElement` 沒有 `wheel` 監聽器，只有 `scroll` 監聽器。沒有 `onwheel` 屬性的元素。`scroll-behavior` 是 `auto`。其他元素上的 wheel 監聽器沒有查。
2. 送 1 次 `mouseWheel`（deltaY 120，deltaMode 0，CDP）後，`scrollY` 的變化：

| 次 | 變化量 | 開始移動 | 停下 |
|---|---|---|---|
| 1 | 120 px | 27 ms | 38 ms |
| 2 | 120 px | 35 ms | 46 ms |
| 3 | 120 px | 30 ms | 41 ms |

   - 沒有看到動畫，1 次就移到底。[不確定] 無頭 Chrome 與 CDP 送的事件可能沒有平滑捲動，桌面 Chrome 的實際手感可能不同。
   - 是不是呼叫了 `preventDefault`：沒有測到。
3. 這個 Chrome 在 Linux 上真實滾輪 1 格的 deltaY 與 deltaMode：不確定。無頭 Chrome 沒有實體滾輪可以量。

## 沒有做的項目

- PIN 的 `profileLock`：這次選擇畫面沒有出現 PIN，沒有記錄。
- 12d 的滑鼠停留外觀、第 3 項的使用者指定的片。
