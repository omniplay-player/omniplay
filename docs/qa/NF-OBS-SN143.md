# qa 觀察紀錄：季名（NF-OBS 第 64 項，lead 決定 143 補充）

- **目的：** 確認網頁版的季選單文字從哪個鍵來。給 UX-DETAIL-WEBTEXT-NF（REQ-UX-013）用。
- **日期：** 2026-12-22 21:04
- **租約：** `RC-v0.7.0`（lead 發，到 21:39）。qa 在 21:05 歸還。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。先選第 2 個設定檔。用 `Page.navigate` 開 `/title/<id>`，詳細視窗直接開啟，不點海報，不播放。
- **記錄規則：** 只記鍵名、型別、數目與畫面的短字串。不記 cookie、token、URL 參數值。不截圖。`Runtime.evaluate` 只讀。
- **結束：** 9336 轉到 `about:blank`。

## 結果

| 項目 | 81642096 | 70136117 |
|---|---|---|
| 季選單的文字 | 「第 1 季」 | 「第 1 季」 |
| 片長位置的文字 | 「共 2 季」 | 「共 8 季」 |
| `PreviewModalEpisodeSelector` 的季數 | 2 | 8 |
| 季的路徑 | `data.videos[].seasons.edges[].node` | 相同 |

季的 node 的鍵（2 部片相同）：

| 鍵 | 型別 |
|---|---|
| `__typename` | string |
| `episodes` | object |
| `hiddenEpisodeNumbers` | boolean |
| `title` | string |
| `videoId` | number |
| `contentAdvisory` | object |

- 腳本找回應中值等於畫面文字「第 1 季」的路徑。結果是空的（`labelMatchPaths: []`）。回應中沒有任何鍵的值是「第 1 季」。
- [推論] 季選單的文字由網頁版自己組成，或從 `title` 轉換。`title` 的值 qa 沒有記錄。
- 2 部片都只有 1 個季名格式的文字，沒有看到自訂的季名。

## 另外記錄的 12e（還沒上線的集）

- 這 2 部片都沒有還沒上線的集。`episodeAvailKeys` 與 `availVariants` 都是空的。12e 沒有結果，下次換片再做。

## 第 64b 項：季的 node 的 `title` 值與 `shortName`

- **日期：** 2026-12-23 12:22～12:25
- **租約：** NF-OBS-64B（lead 發，到 12:41）。qa 在 12:25 歸還。開始前使用者的 log 是首頁的進度行，沒有在播放。
- **網頁版：** 9336（無頭）。選第 2 個設定檔，用 `Page.navigate` 開 `/title/<id>`。不點海報，不播放。結束時轉到 `about:blank`。
- **單季的片：** 網頁版搜尋頁的結果格子讀不到 id，所以改用 `omniplay-rc catalog search 我獨自升級` 找 id。結果是 81749761。另外加 1 部單季的片 81948358（魔王軍最強的魔術師是人類）。
- **omniplay 的值：** 用 `omniplay-rc catalog seasons <id>` 讀取。這個指令印出 `src/catalog.rs` 讀到的 `shortName`，它是摘要中的欄位。

### 結果

| 片 | 網頁回應的季 node `title`（前 3 季） | 畫面上的季名 | 網頁回應的 `shortName` | omniplay 的 `shortName` |
|---|---|---|---|---|
| 81642096（2 季） | 「第 1 季」、「第 2 季」 | 季選單「第 2 季」（開在第 2 季）。片長位置「共 2 季」 | 沒有 | 「第 1 季」、「第 2 季」 |
| 70136117（8 季） | 「第 1 季」、「第 2 季」、「第 3 季」 | 季選單「第 1 季」。片長位置「共 8 季」 | 沒有 | 「第 1 季」、「第 2 季」、「第 3 季」 |
| 81749761（1 季） | 「我獨自升級」 | 沒有季選單。集清單標題「集數」的右邊是「我獨自升級」。片長位置「共 25 集」 | 沒有 | 空字串 |
| 81948358（1 季） | 「魔王軍最強的魔術師是人類」 | 沒有季選單。「集數」的右邊是「魔王軍最強的魔術師是人類」。片長位置「共 12 集」 | 沒有 | 沒有讀 |

- 季 node 的位置：
  - `PreviewModalEpisodeSelector` 是 `data.videos[].seasons.edges[].node`。鍵和第 64 項相同。
  - `PreviewModalEpisodeSelectorSeasonEpisodes` 是 `data.videos[]`（`__typename` 為 `Season`），鍵是 `__typename`、`videoId`、`episodes`、`hideEpisodeNumbers`、`number`、`parentShow`、`title`。
  - 2 個回應的 `title` 值相同。
- 網頁的 2 個回應中，沒有任何名稱含 `shortName` 的鍵。
- omniplay 的單季片印出空字串。程式用 `unwrap_or_default`，所以從輸出分不出是沒有這個欄位，還是值為空。
- 畫面上的季名和 `title` 的值逐字相同，多季與單季都一樣。

### 和第 64 項的差異

- 第 64 項寫「回應中沒有任何鍵的值是『第 1 季』」。這次 81642096 與 70136117 的 `title` 都是「第 1 季」，和第 64 項的結論不符。
- qa 沒有重跑第 64 項的比對，原因不確定。第 64 項的這一點以本節為準。
