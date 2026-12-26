# qa 報告：Y-ANON-OBS（網頁版全新未登入訪客的首頁）

- **Issue：** #803（lead `y-anon-redo.md` 第 2 節）
- **瀏覽器：** lead 開的 CDP 9338，全新的空設定檔，未登入。用完已歸還。
- **日期：** 2026-12-25
- **方法：** CDP 只讀。記錄 `/youtubei/v1/` 請求的路徑、狀態碼與 `browseId`。`browse` 回應與頁面的 `ytInitialData` 只在記憶體裡數 renderer 的數量，不存內容。
- **記錄規則：** 決定 204。不記 cookie、`visitorData`、header 的值。沒有截圖。

## 結果

| 步驟 | 時間 | 首頁的內容 |
|---|---|---|
| 1. 第 1 次開首頁 | 8.3 s | 只有提示：`feedNudgeRenderer` 1 個、`richSectionRenderer` 1 個，影片 0 部。畫面上的影片卡片 0 張。`loggedOut=true` |
| 2. 搜尋 `big buck bunny` | 14.3 s | 搜尋結果 19 部 |
| 2. 播第 1 個結果 `aqz-KE-bpKQ` | 14.9～45.0 s | 沒有廣告，正片播到 30 s |
| 3. 回到首頁 | 53.1 s | 有影片：`richItemRenderer` 43 個（`lockupViewModel` 22、`shortsLockupViewModel` 18）。畫面上的卡片 34 張。沒有提示。`loggedOut=true` |
| 3. 重新載入首頁 | 61.3 s | 有影片：`richItemRenderer` 44 個（`lockupViewModel` 23、`shortsLockupViewModel` 18）。畫面上的卡片 34 張 |

## 首頁的請求

- 3 次開首頁，都沒有 `/youtubei/v1/browse` 請求。整段觀察的 `browse` 請求是 0 個。
- 首頁的內容在頁面本身的 `ytInitialData` 裡，不是另外的請求帶回來的。
- 整段觀察的 `/youtubei/v1/` 請求：

| 路徑 | 次數 |
|---|---|
| `log_event` | 11 |
| `guide` | 4 |
| `att/log` | 4 |
| `feedback` | 1 |
| `get_watch` | 1 |
| `player` | 1 |
| `next` | 1 |

- `player` 與 `next` 在回到首頁的那段送出，回應 200。用途沒有確認。
- 所有請求的狀態碼都是 200。

## 給 lead 的重點

- 全新的未登入訪客，第 1 次開首頁也只有提示。這和 omniplay 現在的畫面相同。
- 同一個訪客播過 1 部影片 30 s 後，首頁有 40 部左右的影片，重新載入也一樣。
- 網頁版首頁的內容在頁面的 `ytInitialData`。這次沒有看到 `FEwhat_to_watch` 的 `browse` 請求。
- 這次只播 1 部、只觀察 1 個訪客。播放時間少於 30 s 時首頁會不會有影片，沒有測。
