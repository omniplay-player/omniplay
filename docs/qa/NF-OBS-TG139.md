# qa 觀察紀錄：PreviewModalVideoTitleGroup（lead 決定 139，2026-12-21）

- **目的：** 記錄選集查詢 `PreviewModalVideoTitleGroup` 的請求內容，給 UX-DETAIL-COLLECTION 第 2 段用。
- **租約：** `UX-DETAIL-SIMILAR`（lead 發，15:08～15:48）。lead 指示同一個租約加做本項。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。做法同 `docs/qa/NF-OBS-DM138.md`：用 `Page.navigate` 開 `/title/<id>`，詳細視窗直接開啟，不點海報。每部停 6 秒，每秒把 `video` 靜音並暫停。全部開完後回到 `about:blank`。
- **記錄規則：** 只記鍵名、型別、片 id、數目、布林、短字串與片名。不記 cookie、token、標頭的值。腳本最後掃描 `eyJ`、`Bearer`、`@`、`http`、`NetflixId`，命中的只有腳本自己的 `<查詢名稱>@<ms>` 格式（`@`），沒有其他命中。不截圖。

## 執行經過

| 次 | 時間 | 內容 |
|---|---|---|
| — | 15:09:32 | 開 `/browse`，出現設定檔選擇畫面，點第 2 個設定檔（共 5 個）。首頁出現 7 排 |
| 1 | 15:09:38～15:10:00 | 開 83162991、81697769、81365135 的 `/title/<id>` |
| 2 | 15:10:20 左右 | 再開 83162991 1 次，比對 `variables.ids` 和 `siblings` 的 id |

## 片

| id | 種類 | 片名 | `DetailModal` 的 `titleGroupMemberships` | 送 `PreviewModalVideoTitleGroup` |
|---|---|---|---|---|
| 83162991 | `Movie` | 《福音戰士新劇場版：序》 | 1 個 | 1 次 |
| 81697769 | `Show` | 愛情怎麼翻譯？ | `[]`（空陣列） | 0 次 |
| 81365135 | `Movie` | 裂愛關係 | `[]`（空陣列） | 0 次 |

- 第 4 步（不屬於系列的電影）用 81365135。沒有送這個查詢。

## 第 1 項：`DetailModal` 回應的 `titleGroupMemberships`（83162991）

| 鍵 | 值或型別 |
|---|---|
| `__typename` | 字串 |
| `id` | `"81144076"`（字串） |
| `kind` | `"TITLE"` |
| `title` | 「《新世紀福音戰士》選集」 |
| `siblings` | 陣列，7 個。每個的鍵是 `__typename`、`videoId` |

## 第 2 項：`extensions.persistedQuery`

- 請求：`POST /graphql`。本文的鍵：`operationName`、`variables`、`extensions`。`extensions` 只有 `persistedQuery`。
- `persistedQuery` 的鍵：`id`、`version`。沒有 `sha256Hash`。
- `id`：`0c143185-1a50-4ce6-a3b7-f4e24c3c8cd4`。`version`：`102`。2 次相同。

## 第 3 項：`variables`

| 鍵 | 值 |
|---|---|
| `enableEntityCapabilityStates` | `false` |
| `provideCanonicalEntityView` | `true` |
| `artworkContext` | `{}`（空物件） |
| `loceEnabled` | `true` |
| `ids` | 7 個字串：`"81033445"`、`"60024788"`、`"81033473"`、`"83162991"`（這部片）、`"70129020"`、`"70297628"`、`"83163001"` |

- 系列 id 不帶入：`ids` 沒有 `titleGroupMemberships[].id`（`81144076`），也沒有系列名稱。
- `ids` 就是 `titleGroupMemberships[0].siblings[].videoId`。第 2 次比對：個數相同（7），內容相同，順序也相同。這部片本身也在 `ids` 內（第 4 個）。
- 沒有和登入或裝置有關的值。

## 第 4 項：順序

時間是 `Page.navigate` 之後的 ms。

| 第 1 次 | 第 2 次 |
|---|---|
| `DetailModal` 1019 | `DetailModal` 2404 |
| `PreviewModalVideoTitleGroup` 1562 | `PreviewModalVideoTitleGroup` 2796 |
| `VideoDetailsModalSimilars` 1562 | `VideoDetailsModalSimilars` 2798 |

- `PreviewModalVideoTitleGroup` 在 `DetailModal` 之後約 400～540 ms 送出，和 `VideoDetailsModalSimilars` 同時。每次開啟送 1 次。

## 第 5 項：回應

- `data` 的鍵：`entities`。`errors`：0。
- `entities`：7 個。`__typename` 依序是 `Show`、`Movie`、`Movie`、`Movie`、`Movie`、`Movie`、`Movie`。
- `entities[].videoId` 的順序和 `variables.ids` 相同。
- `Show` 的鍵：`__typename`、`boxart`、`contentAdvisory`、`contextualSynopsis`、`currentEpisode`、`hasRecurringReleases`、`isAvailable`、`isInPlaylist`、`isInRemindMeList`、`isInRollingRemindersList`、`isPlayable`、`latestYear`、`nextLiveEvent`、`numSeasonsLabel`、`playbackBadges`、`playlistActions`、`seasons`、`title`、`unifiedEntityId`、`unplayableCauses`、`videoId`。
- `Movie` 的鍵：`__typename`、`bookmark`、`boxart`、`contentAdvisory`、`contextualSynopsis`、`displayRuntimeSec`、`hasRecurringReleases`、`isAvailable`、`isInPlaylist`、`isInRemindMeList`、`isInRollingRemindersList`、`isPlayable`、`latestYear`、`liveEvent`、`playbackBadges`、`playlistActions`、`title`、`unifiedEntityId`、`unplayableCauses`、`videoId`。
- 這 2 組鍵和同一次 `VideoDetailsModalSimilars` 回應的 `Show`、`Movie` 相同。電影長度是 `displayRuntimeSec`，簡介是 `contextualSynopsis`，圖片是 `boxart`。

## 請求標頭

- 鍵名 19 個，和 `NF-OBS-DM138.md` 第 5 項 `DetailModal` 的 19 個相同。

## 自動預告的請求

| 次 | 片 | `/playapi/cadmium/manifest/1` | `/msl/playapi/cadmium/licensedmanifest/1` |
|---|---|---|---|
| 1 | 83162991 | 1 | 3 |
| 1 | 81697769 | 1 | 2 |
| 1 | 81365135 | 1 | 2 |
| 2 | 83162991 | 1 | 2 |

- 每秒暫停 `video` 擋不住這些請求。全部開完後回到 `about:blank`。

## 另外記錄：`VideoDetailsModalSimilars` 的個數（UX-DETAIL-SIMILAR 用）

- 3 部的 `entities` 都是 25 個，`errors` 0。
