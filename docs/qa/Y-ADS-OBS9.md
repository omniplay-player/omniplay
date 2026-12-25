# Y-ADS-OBS9：網頁廣告的 config 從哪裡來（#925，決定 228）

- 日期：2026-12-26
- 瀏覽器：lead 開的 9337（已登入）。用完已歸還 lead（06:51）。
- 少宣告與分頁焦點照 OBS8。
- 影片：`awUH8xkJlAw`，載入 8 次（上限）。

## 結論

8 次載入都沒有片頭廣告，問題 1～3 不能回答。

- OBS8 在 06:37～06:44 看到 2 次片頭廣告。這次 06:49～06:51 的 8 次都沒有。
- 沒有廣告時，S1 就用正片的 config，回應直接有正片的媒體（part 20 有 9 個）。沒有 part 57 與 part 67。
- 比對的做法已確認可用：正片的 config 和頁面資料的 1 個路徑相同（見第 2 節）。有廣告的載入可以用同一個腳本重做。

## 第 1 節：S1、S2 的 config 與網址

8 次都相同：

| 請求 | 時間 ms | 最上層欄位與長度 | 回應的 part（種類：個數） |
|---|---|---|---|
| S1 | 793～1115 | 1:170、5:1371～1373、19:51 | 20:9、21:43、22:9、35:1、42:2、47:1、52:1、53:1、58:1 |
| S2 | 6582～8810 | 1:171～172、2:28/14、3:42/28、5:1371～1373、19:212（1 次 220） | 20:3～4、21:4～5、22:3～4、35:1、47:1、52:1、53:1、58:1 |
| S3 | 6747～8963 | 和 S2 相同 | 35:1、47:1、52:1、53:1、58:1 |

- 同一次載入的 S1～S3，config 的前 8 碼都相同。每次載入的 config 都不同（例如第 1 次是 `7d74f602`，第 2 次是 `3e9e4db7`）。
- 每個請求的網址前 8 碼都不同。去掉查詢字串後的前 8 碼，8 次載入都是 `e9fc8a14`。

## 第 2 節：頁面資料的比對

在 S1 送出前取 `ytInitialPlayerResponse` 與 `ytInitialData`。長度 ≥ 500 的字串與 googlevideo 的網址共 9 個：

| JSON 路徑 | 長度 | 和 S1 比對 |
|---|---|---|
| `ytInitialPlayerResponse.playerConfig.mediaCommonConfig.mediaUstreamerRequestConfig.videoPlaybackUstreamerConfig` | 1828 | base64 解碼後的前 8 碼和 S1 的 config 相同（第 1 次 `7d74f602`） |
| `ytInitialPlayerResponse.streamingData.serverAbrStreamingUrl` | 984 | 去掉查詢字串後和 S1 的網址相同（`e9fc8a14`） |
| `ytInitialPlayerResponse.streamingData.formats[].url` | 1217 | 去掉查詢字串後和 S1 的網址相同（`e9fc8a14`） |
| `ytInitialPlayerResponse.adPlacements[].adPlacementRenderer.renderer.adBreakServiceRenderer.getAdBreakUrl`（4 個） | 771～776 | 不同（去掉查詢字串後是 `4fa8f0f1`） |
| `ytInitialPlayerResponse.videoDetails.shortDescription` | 3904 | 不同 |
| `ytInitialPlayerResponse.microformat.playerMicroformatRenderer.description.simpleText` | 3904 | 不同 |

`ytInitialData` 沒有長度 ≥ 500 的字串符合條件。

廣告的 config 沒有觀察到，所以不能比對 S2。`getAdBreakUrl` 是頁面裡唯一和廣告有關的網址。網頁在廣告時有沒有用它取得廣告的 config，這次不能確認。

## 第 3 節：S1 回應的 part 57 與 part 67

8 次的 S1 回應都沒有 part 57 與 part 67。不能記錄欄位結構。

## 第 4 節：PO token

| 請求 | 子欄位 2 的長度 | 前 8 碼 |
|---|---|---|
| S1 | 10（8 次都是） | 每次載入都不同（例如 `d43ce291`、`81a47f57`） |
| S2 以後 | 85（7 次）、93（1 次） | 每次載入都不同。同一次載入的 S2 以後都相同 |

長度 10 的值每次載入都不同，在頁面資料的長字串裡沒有找到。它的來源這次不能確認。

## 建議

廣告的出現可能和帳號最近看過的廣告次數有關。重做時：

- 隔一段時間再做。
- 或增加載入次數上限。

腳本可以直接重跑，不用修改。

## 記錄規則

依決定 204：

- 只記欄位號碼、長度、SHA-256 前 8 碼、JSON 路徑與 part 種類。
- 不記 config、token、網址參數的值。
- 沒有截圖，沒有存影音資料。
