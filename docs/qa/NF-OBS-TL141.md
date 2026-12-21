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
