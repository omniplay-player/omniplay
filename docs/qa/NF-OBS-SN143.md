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
