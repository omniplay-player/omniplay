# DEF-DETAIL-RIGHTCOL-NF：Netflix 詳細頁右欄沒有資料、總分鐘數差 1

- 日期：2026-12-21
- 交接單：`wt/lead-build/rightcol-nf-triage.md`（含 DEF-DETAIL-MINUTES）
- 範圍：讀程式（main `629ac9c3`）、觀察紀錄、使用者 omniplay-dev 的 log（只讀，過濾 token 類字串）。沒有送 Netflix 請求，沒有改 main，不用租約。

## 1. 結論

- **右欄：Netflix 的演員、類型、節目性質沒有任何程式去讀。** `DetailsExtra` 的 `cast`、`genres`、`traits` 只有假資料會填。Netflix 的 `details()` 一律留空，因為寫這段時還沒有送 `DetailModal`。決定 138 之後每次開詳細頁都送 `DetailModal`，回應中也有這 3 種資料，但沒有接到右欄。
- **總分鐘數：omniplay 四捨五入，網頁版的結果符合無條件捨去。** 這部影集每集約 1422 秒（23.7 分鐘）。四捨五入是 24，捨去是 23。**[推論]** 網頁版也可能用另一個長度欄位，但目前的資料用「捨去」就能完全解釋。

## 2. 右欄

### 2.1 依據

| 項目 | 內容 | 來源 |
|---|---|---|
| 右欄讀的欄位 | `right_lines` 讀 `Details.extra` 的 `cast`、`genres`、`traits`。空的行不畫 | `src/browse_details.rs` 359～363 行 |
| Netflix 填的值 | `details()` 只填 `kind_text`、`quality`、`maturity_reason`，其他用預設值（空）。註解寫「`DetailModal` is not sent」 | `src/catalog.rs` 1200～1205 行 |
| 欄位的說明 | `cast`、`genres`、`traits` 標 **[待觀察]**，寫「Netflix（`DetailModal`，a request omniplay does not send）：empty」 | `src/catalog.rs` 215～220 行 |
| `DetailModal` 已經送出 | `Catalog::detail_more` 每次開詳細頁送 1 次。結果放在 `DetailsState.modal`，整個 entity 存在 `DetailModal::entity` | `src/catalog.rs` 1457～1478 行、`src/trailer.rs` 459 行 |
| 回應中有這 3 種資料 | 使用者的 log 有 4 次 `[catalog] detailmodal keys=`，鍵名有 `cast`、`genreTags`、`moodTags`（另有 `directors`、`creators`、`writers`） | omniplay-dev 的 log |
| 欄位結構 | 演員 `cast.edges[].node`：`personId`、`name`。類型 `genreTags.edges[].node`：`genreId`、`name`。氣氛標籤 `moodTags[]`：`id`、`displayName`、`isMood`、`isDisplayable` | `docs/qa/R-UXDATA-obs.md` 58～61 行 |
| 演員的個數 | `cast.edges` 和網頁版「關於」區塊的演員數相同（13 位，`cast.pageInfo.hasNextPage` 是 false） | `docs/qa/NF-OBS-1219.md` 82 行 |

### 2.2 不是原因的項目

- 欄位名稱、path 和解析都沒有錯，因為根本沒有對應的程式。
- 版面沒有錯：假資料驗收時右欄正常（`docs/qa/UX-DETAIL-FILL.md` d2、d5）。
- Falcor 的詳細頁請求沒有請求演員或類型。也不用加：`DetailModal` 已經有，不用新的請求種類（決定 74）。

### 2.3 還不確定的事

- 網頁版右欄的個數：使用者的截圖是演員前 3 位加「更多」、類型 3 個、節目性質 1 個。演員的 3 位是 REQ-UX-080 的規則。`genreTags` 與 `moodTags` 實際有幾個、網頁版是否只取前幾個，沒有紀錄。
- 節目性質用哪些 `moodTags`：建議只用 `isDisplayable` 是 true 的項目。`isMood` 的用途沒有紀錄。
- 修正時加 1 行個數的 log。qa 實測時和網頁版的截圖比較，不用先另外申請租約。

## 3. 總分鐘數（DEF-DETAIL-MINUTES）

### 3.1 依據

| 項目 | 內容 | 來源 |
|---|---|---|
| 算法 | `minutes_text`：`(秒 + 30) / 60`，四捨五入到分鐘。已看與總長都這樣算 | `src/browse_home.rs` 1255～1259 行 |
| 使用的地方 | 首頁卡片（REQ-UX-006）與詳細頁的進度（REQ-UX-077）共用 | `src/browse.rs` 6183 行、`src/browse_details.rs` 310 行 |
| 影集的總長 | 目前這一集的 Falcor `runtime` | `src/browse_details.rs` 404～405 行、`src/catalog.rs` 2282 行 |
| 這部影集一集的長度 | 使用者的 log 有這部影集 5 集的 manifest：`duration` 是 1421503～1422046 ms（約 23.7 分鐘） | omniplay-dev 的 log（`manifest ok`、`[engine] ... duration` 行） |
| 結果 | 1422 秒：四捨五入是 24，捨去是 23。網頁版是 23 | 使用者的截圖（lead 轉述） |

- 已看的分鐘數雙方都是 8。這部影集的 bookmark 不知道，所以不能用它分辨 2 種算法。
- **[推論]** 這部影集是 log 中 `page=details open id=81642096` 的那部。它的集的 id 是 8164210x，和上面 5 集的 manifest 相同。
- **[推論]** Falcor 的 `runtime` 和 manifest 的 `duration` 很接近（同一集）。修正後 qa 實測時確認顯示 23。

### 3.2 建議

- `minutes_text` 改成捨去：`秒 / 60`。已看與總長都用捨去，首頁卡片也一起改，2 處的格式保持相同（REQ-UX-006、REQ-UX-077）。
- 電影的長度（REQ-UX-078 的「1 小時 41 分鐘」，`length_text`）不在這次的範圍，沒有網頁版的比較資料。

## 4. 修正交接單

`wt/lead-build/rightcol-nf-fix.md`
