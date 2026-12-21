# DEF-TRAILER-NOID：Netflix 的詳細頁讀不到預告 id

- 日期：2026-12-21
- 交接單：`wt/lead-build/trailer-noid-triage.md`
- 範圍：讀程式（main `a5af60a7`）、qa 的報告 `docs/qa/UX-TRAILER-BTN.md`、qa 的觀察紀錄、參考實作的公開原始碼。沒有送 Netflix 請求，沒有改 main。

## 1. 結論

- **程式的請求與傳遞沒有問題。問題在 Falcor 回應的 `promoVideo`：沒有這個值，或形狀和解析不同。** 2 種情況要 1 次診斷才能分開（第 4 節）。
- qa 的報告沒有 `promoVideo` 的形狀。現在的 log（`[catalog] details extra keys`）只印 `maturity`、`delivery` 與 `numSeasonsLabel`，沒有印 `promoVideo`。所以只用報告不能判斷。
- `promoVideo` 這個 Falcor 欄位的依據很弱：參考實作在欄位清單中請求它（`resources/lib/utils/api_paths.py` 54 行），但程式中沒有任何地方讀它。所以沒有證據顯示 Falcor 會回這個值，也不知道形狀。
- 網頁版的預告 id 來自 GraphQL（`DetailModal`、`MiniModalQuery` 的 `unifiedEntities[].promoVideo`），不是 Falcor（`docs/qa/NF-OBS-TRAILER.md` 第 19 行）。

## 2. 可能的原因

| 原因 | 判斷 | 依據 |
|---|---|---|
| 請求的 path 沒帶到 | **排除** | `src/catalog.rs` 1072 行的欄位清單有 `promoVideo`，在 `["videos", [id], fields]` 中送出。單元測試檢查這一點（3238 行） |
| `DetailsExtra` 合併時遺失（#412） | **排除** | 1117 行 `trailer_id: promo_video_id(field(&g, v, "promoVideo"))`。選片畫面從 `Details.extra.trailer_id` 讀（`src/trailer.rs` 424 行），印 `detail trailer=`（434 行）。中間沒有其他地方改 `extra`。Netflix 的 `Source` 直接回 `Catalog::details` 的結果 |
| Falcor 沒有 `promoVideo` | **可能** | 參考實作只請求，不讀。回應可能沒有這個鍵，或是 `$type: sentinel`、`error`。這時 `field` 回 `None`，解析回 `None` |
| 形狀不同 | **可能** | `promo_video_id`（1655 行）只讀 `promoVideo.id`，而且要是正整數。下列形狀都讀不到：id 在 `video` 下一層（GraphQL 的形狀有 `video`）、`$type: ref` 指到別的節點後沒有 `id`、atom 沒有 `value` |
| Falcor 把 `promoVideo` 當分支，不是葉節點 | **可能** | 對分支只請求名稱時，Falcor 不展開。要請求下一層的鍵（例如 `["promoVideo", ["id", ...]]`）才有值。診斷的第 2 段檢查這一點 |

## 3. 修正方向（決定 74、119：只用網頁版本身會送的請求種類與欄位）

依第 4 節的結果選 1 個：

| 診斷結果 | 做法 | 還缺的資料 |
|---|---|---|
| 欄位請求就有值，只是形狀不同 | 改 `promo_video_id` 讀實際的形狀。不加請求 | 沒有 |
| 要用分支的 path 才有值 | 詳細頁請求改成 `["videos", [id], "promoVideo", [<鍵>]]`，從結果讀 id。同 1 個請求，不加請求種類 | 沒有 |
| Falcor 都沒有 | 改用網頁版的 GraphQL。下面 3 個都是網頁版本身會送的請求，但對 omniplay 是新的請求種類，要 lead 決定（決定 119 第 1 點寫「不加新的請求種類」） | 見下表 |

GraphQL 的替代做法：

| 請求 | 網頁版什麼時候送 | 好處 | 缺的觀察資料 |
|---|---|---|---|
| `DetailModal` | 開詳細視窗時 | 1 次取得預告 id，同時有演員、類型等詳細資料（REQ-UX-078 現在因為不送它而空白） | 請求的本文：`operationName`、persisted query 的 id 與版本、`variables` 的鍵名與固定值 |
| `MiniModalQuery` | 展開卡片時（NF-OBS-TRAILER 23 次） | 可以在展開卡片時先取得 | 同上 |
| `DetailModalTrailers` | 開詳細視窗時 | 只有預告與更多影片 | 同上，另外要回應的鍵名 |

- omniplay 已經用同樣的方式送 1 個 GraphQL persisted query（搜尋，`src/catalog_gql.rs`）。所以傳送的程式可以共用，缺的只有網頁版的請求內容。
- 預告 id 確定後，manifest 與播放的路徑照現在（決定 119 第 2、3 點），不在本缺陷的範圍。

## 4. 診斷（要 lead 核准，只送目錄請求，不播放）

- 執行檔已 build：基底 `ca836689`（`src/` 與 `a5af60a7` 相同），改動只在 triage 的 scratchpad，沒有 commit。改動的 diff 交 lead 審閱（`wt/lead-build/trailer-noid-diag.diff`）。`cargo test --release --lib catalog` 通過。
- `catalog details` 每次印 3 行 `[diag-tr]`，只有鍵名與型別：
  - 回應的上層鍵（`graph_keys`）與這部片節點的鍵（`node_keys`）。
  - `promoVideo` 的形狀，最多 3 層：`$atom(...)`、`$ref[<路徑的第 1 段>,len=<長度>]->(指到的節點)`、`$sentinel`、`$error`、`missing`，物件只印鍵名與型別。
  - 現在的解析有沒有讀到 id（`parsed_trailer=yes|no`）。
- 設 `NF_DIAG_TR_BRANCH=1` 時，同 1 個詳細頁請求多 1 個 path：`["videos", [id], "promoVideo", ["id", "computeId", "offset", "video"]]`。只在第 2 段用，避免它影響第 1 段的結果。
- lead 補充（2026-12-21）：qa 在 UX-DETAIL-FILL-NF 的租約中看到，Falcor 的詳細頁回應 2 部片都沒有 `promoVideo`。所以第 1 段（只請求欄位）不用再跑，原因 2 的形狀不同也不成立。
- 只跑第 2 段，2 部片：83162991（12-19 網頁版有預告）、81697769（NF-OBS-TRAILER 網頁版有預告）。
- 請求數：`/browse` 2 次、`details` 2 次。
- qa 的步驟：`wt/lead-build/trailer-noid-diag-qa.md`。

## 5. 診斷結果與根因（2026-12-21）

- qa 在租約中跑第 2 段，時間是 12:28:50～12:28:58。結果寫在 `wt/lead-build/qa-trailer-noid-result.md`。
- 2 部片的結果相同：
  - `promoVideo=missing`，`parsed_trailer=no`。
  - 沒有 `Error` 行。
  - `graph_keys` 只有 `videos`，沒有 `$error` 或 `$sentinel`。
- 分支 path（`promoVideo` 下的 `id`、`computeId`、`offset`、`video`）也沒有回。
- 同一個請求的 `delivery`、`maturity`、`numSeasonsLabel` 有回。所以請求本身有效，只是服務不回 `promoVideo`。
- 只請求欄位的結果在 UX-DETAIL-FILL-NF 的租約中已看過，也沒有這個鍵（`docs/qa/UX-DETAIL-FILL-NF.md` 58 行）。
- 同一個欄位清單中的 `requestId`、`trackIds` 也沒有回。這 2 個不影響預告。
- **根因：Netflix 的 Falcor 詳細頁請求不提供 `promoVideo`，請求欄位或分支都一樣。** 決定 119 第 1 點的前提「`promoVideo.id` 可以從現有的 Falcor 詳細頁請求取得」不成立。程式的請求、解析與傳遞都照決定 119 做，沒有錯。

## 6. 修正方向

- lead 決定 138（`50cfbe8f`）：採用 `DetailModal`。下面是 triage 當時的分析與建議的觀察項目。

Falcor 沒有替代欄位。預告 id 只能從網頁版的 GraphQL 取得。這要加 1 個新的請求種類，和決定 119 第 1 點不同，所以要 lead 決定。

建議用 `DetailModal`：

- 網頁版開詳細視窗時送這個請求。omniplay 開詳細頁的時機相同，請求次數也相同。
- 預告 id 在回應的 `data.unifiedEntities[].promoVideo.id`。NF-OBS-TRAILER 第 19 項確認它就是預告 manifest 的 `viewableId`。
- 同一個回應還有演員、類型、`titleGroupMemberships`。以後可以用來補 REQ-UX-078 的空白，不用再加請求。
- 傳送的方式和搜尋相同：persisted query，送到 `catalog_gql::URL`。標頭可以共用 `catalog_gql::headers`，但要先確認網頁版的標頭相同。

不建議用另外 2 個：

- `MiniModalQuery`：在展開卡片時送，時機和 omniplay 的詳細頁不同。
- `DetailModalTrailers`：只有預告清單，觀察資料最少。

修正前要先補的觀察資料。由 qa 用網頁版開 1 部片的詳細視窗，只記鍵名、型別與固定值，不記片名與帳號資料：

1. `DetailModal` 請求的本文：`operationName`、`extensions.persistedQuery` 的 `id` 與 `version`（網頁版的常數，可以記值）。
2. `variables` 的鍵名。也要記下哪些是固定值（記值），哪些隨片或隨工作階段改變（只記型別）。
3. 標頭的名稱。和搜尋的 `SearchPageQueryResults` 比較有沒有不同。
4. `promoVideo.id` 在回應中的位置。NF-OBS-TRAILER 記錄回應中有 2 個 `promoVideo.id`。每 1 個都記下所在項目的 `__typename`。也記下該項的 `videoId` 是否等於所開的片。
5. 影集與電影各開 1 部，比較第 4 點的結果。

觀察完成後，修正交接單的範圍：

- `src/catalog_gql.rs`：加 `DetailModal` 的本文與回應解析。
- `src/catalog.rs`：`details()` 改從 GraphQL 取預告 id，並刪除 Falcor 欄位清單中的 `promoVideo`。
- GraphQL 失敗時，`trailer_id` 為 `None`，詳細頁照常顯示，只是沒有預告按鈕。詳細頁不能因為這個請求失敗而失敗。
