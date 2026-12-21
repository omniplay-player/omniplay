# qa 觀察紀錄：supplementalVideosList（lead 決定 141，2026-12-21）

- **目的：** 記錄 `DetailModal` 回應 `unifiedEntities[0].supplementalVideosList` 的形狀，給 UX-TRAILER-LIST 第 2 段（#423）用。
- **租約：** `DEF-TRAILER-NOID`（lead 發，16:57～17:42）。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。做法同 `docs/qa/NF-OBS-DM138.md`：用 `Page.navigate` 開 `/title/<id>`，詳細視窗直接開啟，不點海報。每部停 6 秒，每秒把 `video` 靜音並暫停。開完後回到 `about:blank`。
- **記錄規則：** 只記鍵名、型別、數目、布林與片 id。字串的值只記長度。腳本最後掃描 `eyJ`、`Bearer`、`@`、`http`、`NetflixId`，命中 0 個。不截圖。

## 執行經過

| 次 | 時間 | 內容 | 結果 |
|---|---|---|---|
| 1 | 16:58:43～16:59:19 | 開 `/browse`，點第 2 個設定檔，再開 2 部 | 設定檔選擇畫面沒有關閉（點選太早）。沒有 `DetailModal`，不採用 |
| — | 16:59:40 左右 | 開 `/browse`，等 3 秒後點第 2 個設定檔 | 首頁出現 7 排 |
| 2 | 17:00:03～17:00:18 | 開 81697769、83162991 | 2 部都有 `DetailModal`。下面的內容來自這次 |
| 3 | 17:00:20～17:00:38 | 再開 81697769 1 次，比對 node 的 id | 見第 4 項 |

## 第 1 項：`supplementalVideosList` 本身

| 項目 | 81697769（`Show`） | 83162991（`Movie`） |
|---|---|---|
| 有這個鍵 | 有 | 有 |
| 鍵 | `__typename`、`edges`、`pageInfo` | 同左 |
| `__typename` | `"SupplementalsConnection"` | 同左 |
| `edges` 個數 | 2 | 0（空陣列） |
| `pageInfo` | `{__typename: "PageInfo", hasNextPage: false}` | 同左 |

- `pageInfo` 只有 `__typename` 與 `hasNextPage` 2 個鍵。沒有 cursor。

## 第 2 項：`edges[]` 與 `node`（81697769）

```
edges[]:  { __typename: "SupplementalEdge", node: {...} }
node:     { __typename: "Supplemental", videoId: number }
```

- 2 個 edge 的形狀相同。node 只有 `__typename` 與 `videoId` 2 個鍵，沒有巢狀的物件。
- node 沒有標題、圖片、長度的欄位。

## 第 3 項：和 `promoVideo` 的關係

| 項目 | 81697769 | 83162991 |
|---|---|---|
| 有 `promoVideo` | 有 | 有 |
| `promoVideo.id` 等於 `promoVideo.video.videoId` | 是（第 3 次） | — |
| 第 1 個 node 的 `videoId` 等於 `promoVideo.id` | 否 | 沒有 node |
| 任何 node 的 `videoId` 等於 `promoVideo.id` | 否（2 個都不等於） | — |
| node 的 `videoId` 等於這部片的 id | 否（2 個都不等於） | — |

- `supplementalVideosList` 不包含 `promoVideo`。電影 83162991 有 `promoVideo`，但清單是空的。
- **[推論]** 預告清單要放 `promoVideo` 加 `supplementalVideosList` 的 node。這個推論只依 2 部片，沒有對照網頁版畫面的「預告及更多資訊」項目數。

## 自動預告的請求

| 次 | 片 | `/playapi/cadmium/manifest/1` | `/msl/playapi/cadmium/licensedmanifest/1` | `/nq/msl_v1/cadmium/pbo_licenses/…/router` |
|---|---|---|---|---|
| 1（設定檔選擇畫面） | 81697769 | 0 | 4 | 0 |
| 1（設定檔選擇畫面） | 83162991 | 0 | 4 | 0 |
| 2 | 81697769 | 1 | 3 | 0 |
| 2 | 83162991 | 1 | 3 | 2 |
| 3 | 81697769 | 1 | 1 | 1 |

- 這次出現了 `pbo_licenses` 路徑的請求。NF-OBS-DM138 與 NF-OBS-TG139 沒有。只記路徑與次數，沒有記內容。
- 每秒暫停 `video` 擋不住這些請求。每次開完後回到 `about:blank`。

## 追加：`DetailModalTrailers`（lead 決定 141 補充）

- **時間：** 17:02:12，同一個租約。開 81697769 的 `/title/<id>` 1 次，做法同上。腳本掃描命中 0 個。
- **這次的 `DetailModal`：** `promoVideo.id` 是 `82177340`。`supplementalVideosList` 的 2 個 node 的 `videoId` 依序是 `82616388`、`82616387`。

### 第 5 項：請求

- `POST /graphql`。本文的鍵：`operationName`、`variables`、`extensions`。`extensions` 只有 `persistedQuery`。
- `persistedQuery` 的鍵：`id`、`version`。`id`：`b7d883ac-ee4f-4b49-b8f1-d1b72bb01f6b`。`version`：`102`。
- 請求標頭的鍵名和 `DetailModal` 完全相同。

| `variables` 的鍵 | 值 |
|---|---|
| `enableEntityCapabilityStates` | `false` |
| `provideCanonicalEntityView` | `true` |
| `artworkContext` | `{}`（空物件） |
| `videoIds` | 2 個數字：node[0] 的 `videoId`、node[1] 的 `videoId`（`82616388`、`82616387`） |
| `opaqueImageFormat` | `"WEBP"` |

- `videoIds` 就是 `supplementalVideosList` 的 node 的 `videoId`，順序相同。
- `videoIds` 沒有 `promoVideo.id`（`82177340`）。
- 沒有 `isKids`，也沒有這部片的 id。

### 第 6 項：回應

- `data` 的鍵：`videos`。`errors`：0。
- `videos`：2 個，順序和 `videoIds` 相同。第 1 個的鍵與型別如下（第 2 個只確認有 `videoId`）：

```
__typename: "Supplemental"
videoId: number
boxartMerchStill: { __typename: "Image", available: boolean,
  focalPoint: { __typename: "Point", x: number, y: number },
  height: number, key: string, status: string, url: string, width: number }
title: string
unifiedEntityId: string
contextualSynopsis: { __typename: "ContextualSynopsis", evidenceKey: string, text: string }
isAvailable: boolean
isPlayable: boolean
unplayableCauses: null
bookmark: null
latestYear: number
contentAdvisory: null
playbackBadges: array（1 個字串）
hasRecurringReleases: boolean
isInPlaylist: boolean
isInRemindMeList: boolean
isInRollingRemindersList: boolean
playlistActions: array（0 個）
displayRuntimeSec: number
```

- 標題是 `title`，圖片是 `boxartMerchStill`（有 `url`、`width`、`height`），長度是 `displayRuntimeSec`。

### 第 7 項：順序

時間是 `Page.navigate` 之後的 ms。

| 查詢 | ms |
|---|---|
| `DetailModal` | 4123 |
| `PreviewModalEpisodeSelector` | 4613 |
| `VideoDetailsModalSimilars` | 4613 |
| `DetailModalTrailers` | 4613 |
| `PreviewModalEpisodeSelectorSeasonEpisodes` | 4831 |
| `DetailModal`（第 2 次）與 `MiniModalQuery` 7 次 | 7270～7272 |

- `DetailModalTrailers` 在 `DetailModal` 之後 490 ms 送出，和 `VideoDetailsModalSimilars` 同時。開 1 次送 1 次。
- 這次的自動預告請求：`/playapi/cadmium/manifest/1` 1 次，沒有 `licensedmanifest` 與 `pbo_licenses`。
- **[推論]** 「預告及更多資訊」的項目是 `promoVideo` 加 `DetailModalTrailers` 回應的 `videos`。`promoVideo` 本身的標題與圖片不在這個回應。
