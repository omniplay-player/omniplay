# qa 報告：DEF-GENRE-CATEGORYID

- **Issue：** #546（PR #548）
- **合併 commit：** `6706b794`。測試報告 `docs/test-reports/DEF-GENRE-CATEGORYID.md`。
- **版本：** v0.18.0-rc.2（`b87c9daa`，`omniplay-rc`）
- **日期：** 2026-12-24
- **判定：** FAIL。節目性質的篩選 PASS。類型頁與節目性質頁仍然開不起來：`GetBrowsePage` 回 `BAD_REQUEST`。

## 方式

- 執行檔：`~/.local/bin/omniplay-rc`，`omniplay 0.1.0 (b87c9daa)`。
- 租約：RC0180-RC2（Netflix），執行 2 次 `tools/nflease.py run`，08:03 歸還。不播放。
- 從首頁「請繼續觀賞」開影集 81205849 的詳細頁，點右欄的類型與節目性質。詳細結果見 `docs/qa/UX-DETAIL-LINKS.md` 的「rc.2 重測」。

## 結果

| 驗收條件 | 結果 | 判定 |
|---|---|---|
| 1. `categoryId` 是 `genre-<genreId>`，不送 `GetGenreUnifiedEntityId` | log 不印 `categoryId` 與請求名稱。rc.1 的錯誤（`genre category: field categoryId`）沒有再出現 | 不能從 log 判定 |
| 1. 類型頁開得起來 | `kind=genre id=81427756`：`pinot errors: n=1 kinds=BAD_REQUEST paths=page`，`error page=genre (catalog: unexpected response: genre page: graphql error)`。留在詳細頁 | FAIL |
| 1. 節目性質頁開得起來 | `kind=mood id=81347806`：同一個錯誤，留在詳細頁 | FAIL |
| 2. `GetBrowsePage` 的變數 | 沒有補 `channelsCardV2Enabled`、`options`。伺服器拒絕這個請求（`BAD_REQUEST`，路徑 `page`）。原因是少了這 2 個變數，或 `categoryId` 的格式不對 [不確定] | FAIL |
| 3. 只顯示 `isMood` 是 true 的節目性質 | `detailmodal right cast=13 genres=4 moods=10 displayable=3`。右欄 3 個，「關於」3 個。NF-OBS-GENREID 記錄的網頁版個數也是 3 | PASS |
| 4. 單元測試 | platform 的測試報告：5 個相關測試都是 `ok` | 不是 qa 的項目 |
| 5. 假資料沒有退步 | 假資料不經 `catalog.rs`（測試報告第 7 步）。這次沒有重跑 | 不適用 |

## 建議

- 先補上網頁版 `GetBrowsePage` 的 2 個變數再實測。NF-OBS-GENREID 記錄了鍵名，沒有記錄值的型別：要補時，qa 可以再做 1 次網頁觀察。
- GraphQL 錯誤時，log 印錯誤的種類、`extensions` 的鍵名（不印值），下次可以直接看出原因。
