# DEF-EP-NOTITLE：選集的集名只有「第 N 集」，沒有簡介

- 日期：2026-12-20
- 交接單：`wt/lead-build/play-opens-detail-triage.md` 最後一段
- 範圍：讀程式、使用者的 log（過濾後，只讀 `[browse]` 行）、qa 的觀察紀錄。沒有送 Netflix 請求。磁碟上的目錄快取只有首頁（`home.json`），沒有集資料，所以沒有讀到這部片的回應。

## 1. 結論

- **集名「第 N 集」是服務的資料，不是缺陷。**
  - 詳細頁的選集清單直接畫服務的 `title` 欄位，不另外加集數（`src/browse_details.rs` 438 行）。清單寫「第 N 集」，表示這個欄位的值就是「第 N 集」。
  - 網頁版也一樣：`docs/qa/NF-OBS-1219.md` 第 39 項找到 2 部集名是「第 N 集」的影集（81205849、81167119），網頁版的清單照原樣顯示。
  - 使用者的 log 在 523.258 與 574.687 用 ⌄ 開了 81167119 的詳細頁，並捲動選集清單。所以使用者看的很可能是這部片 **[推論]**。
  - 交接單的「順便確認」：卡片的「第 1 季第 1 集：第 1 集」，服務的集名欄位是「第 1 集」嗎？**是**（依據同上）。照 REQ-UX-006 照原樣顯示，不是缺陷。
- **簡介空白：觀察前判為缺陷，觀察後不是缺陷（第 4 節）。** 網頁版在集名同樣是「第 N 集」的 81205849，清單每列都有簡介的欄位（第 39 項）。使用者截圖的 omniplay 清單沒有簡介。81167119 在網頁版有沒有簡介，第 39 項沒有記 **[待觀察]**。
  - 簡介只讀 1 個欄位：Falcor 路徑 `["seasons", <季 id>, "episodes", {from, to}, [..., "synopsis"]]` 的 `synopsis`（`src/catalog.rs` 1081～1122 行，欄位清單在 42 行 `EPISODE_FIELDS`）。
  - 這個欄位沒有值、是 `$type: sentinel` 或 `error`、或不是字串時，`str_field` 回空字串，畫面就不畫簡介（`src/catalog.rs` 1514～1568 行，`src/browse_details.rs` 442 行）。沒有其他欄位可以補。
  - 「賭金」「媽媽朋友的兒子」有簡介，表示同 1 個路徑對大多數片子有值。這部片的 `synopsis` 是空的，原因 **[待觀察]**。可能的方向：
    - 服務對這類片子只在別的欄位放簡介（例如 `regularSynopsis`，或網頁版 GraphQL 的 `contextualSynopsis`）。
    - 這部片的 `synopsis` 是 `sentinel`（沒有中文版本）。
  - 網頁版用 GraphQL 讀集資料（NF-OBS-1219 第 40 項的 `PreviewModalVideoTitleGroup`），omniplay 用 Falcor。2 邊的來源不同。

## 2. 要觀察的項目（交 lead，只送目錄請求，不播放）

需要 lead 核准只送目錄請求。只記鍵名、`$type`、「有或沒有值」與字數，不記內容。

1. omniplay 的 Falcor 請求：81167119 第 1 季，前 3 集。每集記：
   - 影片節點上的鍵名。
   - `title`、`synopsis`、`regularSynopsis` 3 個欄位各自的 `$type`（`atom`、`sentinel`、`error`、沒有包裝）、有沒有值、字數。
   - 對照組：使用者說有簡介的 1 部片，同樣記前 3 集。
   - 做法：用診斷 build 在 `episodes()` 印上面的結構，不印值。`EPISODE_FIELDS` 暫時加 `regularSynopsis`。
2. 網頁版（qa，不播放，不點海報）：開 81167119 的詳細頁。記選集清單第 1～3 列有沒有簡介。從 `PreviewModalVideoTitleGroup` 或集清單的 GraphQL 回應記簡介的鍵名與它在第幾層。

判讀：

| 結果 | 結論與做法 |
|---|---|
| `synopsis` 是空的或 `sentinel`，`regularSynopsis` 有值 | `synopsis` 沒有值時改用 `regularSynopsis`。先確認它的語言（`docs/catalog/api.md` 441 行：參考實作說它是英文）。是英文時，lead 決定要不要顯示 |
| Falcor 2 個欄位都沒有值，網頁版有 | 簡介只在 GraphQL。改用網頁版的集清單查詢讀這部片的簡介，範圍與做法由 lead 決定 |
| 網頁版也沒有簡介 | 服務的資料本來就沒有，不是缺陷 |

## 3. 修正方向（觀察後）

- Scope：`src/catalog.rs`（`EPISODE_FIELDS`、`episodes()`，加 1 個單元測試：`synopsis` 是 `sentinel` 時的處理）。
- 集名不改。

## 4. 2026-12-20：觀察結果與結論

觀察：`docs/qa/DEF-EP-NOTITLE.md`（c081305e）。qa 用第 2 節的診斷 build，只送 6 個目錄請求，不播放。

| 片 | omniplay 的 `synopsis` | `regularSynopsis` | 網頁版 |
|---|---|---|---|
| A 81167119 | 16 集都是 `atom/empty` | 沒有這個鍵 | 集清單沒有簡介。GraphQL 的 `contextualSynopsis.text` 16 集都是空字串，集名也是「第 N 集」 |
| B 81205849 | 每集都有值 | 沒有這個鍵 | 沒有開 |
| C 81642096（對照組） | 每集都有值 | 沒有這個鍵 | 第 1～3 列的簡介字數和 omniplay 相同 |

- **結論：不是缺陷。** 第 2 節判讀表的第 3 列：服務的資料本來就沒有這部片的集簡介，網頁版也不顯示。集名「第 N 集」也是服務的資料（第 1 節）。
- omniplay 讀簡介的方式正確：B、C 有值，C 和網頁版的字數相同。
- `regularSynopsis` 在 3 部片都沒有，不能當備用欄位。
- 不用修改程式。建議 pm 結案。
- 診斷 build 只在 triage 的 scratchpad，沒有 commit，已刪除。

