# qa 觀察紀錄：DetailModal（lead 決定 138，2026-12-21）

- **目的：** Netflix 預告 id 改用 GraphQL `DetailModal`（lead 決定 138）。記錄它的請求內容，作為 UX-TRAILER-BTN Redo 的前提。
- **租約：** `NF-OBS-DM138`（lead 發，12:31～12:46）。12:35:35 歸還。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。用 `Page.navigate` 開 `/title/<id>`，詳細視窗直接開啟，不點海報。每部停 6 秒，每秒把 `video` 靜音並暫停。2 部都開完後回到 `about:blank`。
- **片：** 81697769（影集）、83162991（電影）。
- **記錄規則：** 只記鍵名、型別、片 id、布林與短字串。不記 cookie、token、標頭的值、URL 參數。腳本最後掃描 `eyJ`、`Bearer`、`@`、`http`、`NetflixId`，命中 0 個。不截圖。
- **使用者的程序：** 開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

## 執行經過

| 次 | 時間 | 內容 | 結果 |
|---|---|---|---|
| 1 | 12:34:08～12:34:30 | 開 2 部的 `/title/<id>` | 出現設定檔選擇畫面，GraphQL 只有 `CLCSInterstitialProfileGate`，沒有 `DetailModal`。每部有 4 次 `licensedmanifest` |
| — | 12:34:59 | 開 `/browse`，點第 2 個設定檔（共 5 個） | 首頁出現 7 排。回到 `about:blank` |
| 2 | 12:35:00～12:35:22 | 再開 2 部的 `/title/<id>` | 2 部都有 `DetailModal`。下面的內容都來自第 2 次 |

## 第 1 項：`extensions.persistedQuery`

- 本文的鍵：`operationName`、`variables`、`extensions`。`extensions` 只有 `persistedQuery`。
- `persistedQuery` 的鍵：`id`、`version`。沒有 `sha256Hash`。
- `id`：`42535bbd-83bd-4498-8534-02516dce0ca2`。`version`：`102`。2 部相同。
- 對照：`VideoDetailsModalSimilars` 的 `id` 是 `a10fe1f8-67dd-433d-b9c5-71bcc06df2a1`，`version` 也是 `102`。

## 第 2 項：`variables`

2 部的鍵與值都相同，只有 `unifiedEntityId` 不同。

| 鍵 | 值 |
|---|---|
| `enableEntityCapabilityStates` | `false` |
| `provideCanonicalEntityView` | `true` |
| `loceEnabled` | `true` |
| `includeUnlockButton` | `false` |
| `minimizeUnlockButtonEvidence` | `false` |
| `opaqueImageFormat` | `"WEBP"` |
| `transparentImageFormat` | `"WEBP"` |
| `videoMerchEnabled` | `true` |
| `fetchPromoVideoOverride` | `false` |
| `hasPromoVideoOverride` | `false` |
| `promoVideoId` | `0` |
| `videoMerchContext` | `"BROWSE"` |
| `isLiveEpisodic` | `false` |
| `includeCroppedLogo` | `false` |
| `artworkContext` | `{}`（空物件） |
| `textEvidenceUiContext` | `"ODP"` |
| `unifiedEntityId` | `"Video:<id>"`（例如 `"Video:83162991"`） |

- 沒有和登入或裝置有關的值。

## 第 3 項：順序與次數

時間是 `Page.navigate` 之後的 ms。

| 81697769（影集） | 83162991（電影） |
|---|---|
| `CLCSInterstitialLolomo` 1006 | `CLCSInterstitialLolomo` 1450 |
| `DetailModal` 1016 | `DetailModal` 1489 |
| `GetBrowsePage` 1292 | `GetBrowsePage` 1535 |
| `PreviewModalEpisodeSelector` 1783 | `PreviewModalVideoTitleGroup` 1906 |
| `VideoDetailsModalSimilars` 1787 | `VideoDetailsModalSimilars` 1906 |
| `DetailModalTrailers` 1790 | — |
| `PreviewModalEpisodeSelectorSeasonEpisodes` 1854 | — |
| `DetailModal` 5222 | `DetailModal` 4378 |
| `MiniModalQuery` 7 次（5222～5224） | `MiniModalQuery` 7 次（4378～4379） |

- `DetailModal` 先送，`VideoDetailsModalSimilars` 等其他詳細視窗的查詢晚約 400～800 ms。
- 每次開啟送 2 次 `DetailModal`。第 2 次和 7 次 `MiniModalQuery` 同時送出，時間在背景首頁載入之後。
- **[不確定]** 第 2 次 `DetailModal` 的對象。腳本只解析第 1 次，第 2 次可能是背景首頁的主打區。
- 影集另有 `DetailModalTrailers`。電影沒有。

## 第 4 項：回應的 `promoVideo`

| 項目 | 81697769 | 83162991 |
|---|---|---|
| `data` 的鍵 | `unifiedEntities` | `unifiedEntities` |
| `unifiedEntities` 個數 | 1 | 1 |
| `__typename` | `Show` | `Movie` |
| `errors` | 0 | 0 |
| 有 `promoVideo` | 有 | 有 |

`promoVideo` 的鍵與型別（2 部相同）：

```
__typename: string
computeId:  string
id:         number
offset:     number
video:      { __typename: string, videoId: number }
```

- `id` 是數字。所以現有的 `promo_video_id`（讀 `promoVideo.id` 的數字）可以直接用在這個回應。

## 第 5 項：請求標頭

- `DetailModal` 與 `VideoDetailsModalSimilars` 的標頭鍵名完全相同，沒有只在一邊的鍵。
- 鍵名（19 個）：`accept`、`content-type`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-model`、`sec-ch-ua-platform`、`sec-ch-ua-platform-version`、`user-agent`、`x-netflix.context.app-version`、`x-netflix.context.hawkins-version`、`x-netflix.context.locales`、`x-netflix.context.operation-name`、`x-netflix.context.ui-flavor`、`x-netflix.request.attempt`、`x-netflix.request.client.context`、`x-netflix.request.id`、`x-netflix.request.originating.url`、`x-netflix.request.toplevel.uuid`。
- 這是 `Network.requestWillBeSent` 的標頭，cookie 不在這裡。

## 自動預告的請求（lead 要求記錄）

| 次 | 片 | `/playapi/cadmium/manifest/1` | `/msl/playapi/cadmium/licensedmanifest/1` |
|---|---|---|---|
| 1（設定檔選擇畫面） | 81697769 | 0 | 4 |
| 1（設定檔選擇畫面） | 83162991 | 0 | 4 |
| 2 | 81697769 | 1 | 3 |
| 2 | 83162991 | 1 | 3 |

- 腳本每秒暫停 `video`，但擋不住這些請求。2 部都開完後回到 `about:blank`。
- 租約用 `tools/nflease.py return` 歸還，沒有錯誤。
