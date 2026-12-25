# qa 報告：Y-ADS-OBS6（片中廣告的觀察）

- **Issue：** #759（lead 決定 216，`y-ads-obs6.md`）
- **瀏覽器：** lead 開的 CDP 9337（測試用的已登入設定檔），用完已歸還。
- **日期：** 2026-12-25
- **結果：** 5 部都沒有播出片中廣告。依任務的規則，記錄試過的影片後結束。
- **方法：**
  - 和 OBS5 第 1 輪相同，少宣告 `video/webm`、`vp9`、`vp09`、`opus`（決定 214）。每次都確認少宣告有生效。
  - 先讀 `player` 回應的 `adPlacements`，找有不在位置 0 的項目的影片。
  - 播到片中廣告的位置 T 之前 30 s。4 部用跳轉到 T − 30 s，1 部從頭播到 T。
  - 記錄 `ad_break` 請求、SABR 請求與回應的 media header。
- **記錄規則：** 決定 204。只記路徑、renderer 名稱與數量、影片 id、itag、時間。不記 cookie、token、網址的參數值。
- **補充：** 這個測試視窗的分頁是隱藏狀態（`visibilityState=hidden`），影片不會載入。後來改用 CDP 的 `Emulation.setFocusEmulationEnabled` 才能播放。

## 試過的影片

| 影片 | 長度 | 片中廣告的位置（`adPlacements`） | T | 方式 | 片頭廣告 | 片中廣告 |
|---|---|---|---|---|---|---|
| `hSf_sSSortI` | 2583 s | 7 個，第 1 個 172.867 s | 172.867 s | 跳轉 | 沒有 | 沒有 |
| `awUH8xkJlAw` | 828 s | 3 個，第 1 個 236.499 s | 236.499 s | 跳轉 | `ol9qfnDPXkI` | 沒有 |
| `0Cno-4DSZY8` | 3146 s | 第 1 個 75.694 s | 75.694 s | 跳轉 | 沒有 | 沒有 |
| `ykSHce1y3xQ` | 8254 s | 第 1 個 113.566 s | 113.566 s | 從頭播 | `dJ1PRBfQWYo` | 沒有 |
| `xJZB4cPOQTw` | 5632 s | 第 1 個 845.300 s | 845.300 s | 跳轉 | `tULTq0t-JR0` | 沒有 |

- `hSf_sSSortI`、`0Cno-4DSZY8`、`ykSHce1y3xQ`、`xJZB4cPOQTw` 的 `adPlacements` 也有位置 0（`AD_PLACEMENT_KIND_START`）。`awUH8xkJlAw` 沒有位置 0 的項目，可是這次有片頭廣告。

## `ad_break` 請求

5 部都只有 1 次，都在 T 前 10 s 左右送出：

| 影片 | 送出時的播放位置 | 狀態碼 | 回應的 renderer |
|---|---|---|---|
| `hSf_sSSortI` | 163.3 s | 200 | `adPlacementRenderer` 1、`clientForecastingAdRenderer` 1 |
| `awUH8xkJlAw` | 226.5 s | 200 | 同上 |
| `0Cno-4DSZY8` | 65.7 s | 200 | 同上 |
| `ykSHce1y3xQ` | 103.6 s | 200 | 同上 |
| `xJZB4cPOQTw` | 835.3 s | 200 | 同上 |

- 回應只有上面 2 種 renderer，沒有其他 renderer。
- 之後播到 T + 60 s，播放器都沒有進入廣告（`ad-showing` 沒有出現）。

## SABR 請求

- 5 部的 SABR 請求都送到同 1 個路徑：`<edge>.googlevideo.com/videoplayback`。
- 回應的 media header 只有正片與片頭廣告的影片 id。片中廣告的時段沒有其他影片 id。
- 回應的 part 種類：
  - 5 部都有：`FORMAT_INITIALIZATION_METADATA`、`MEDIA`、`MEDIA_HEADER`、`MEDIA_END`、`NEXT_REQUEST_POLICY`、`STREAM_PROTECTION_STATUS`，與未命名的 47、52、53。
  - 有片頭廣告的 3 部另有未命名的 57、67。
  - `ykSHce1y3xQ` 另有 `SABR_REDIRECT`。
  - 5 部都沒有 `SABR_SEEK`。
- 廣告時段沒有新的 `player` 請求，也沒有新的 SABR 網址。
- 其他請求：`/api/stats/ads` 在有片頭廣告的 3 部各 1 次。

## 第 2～6 項

任務的第 2～6 項要在片中廣告播出時記錄。這次 5 部都沒有播出，所以沒有資料。

## 給 lead 的重點

- 5 部的 `ad_break` 回應都只有預測（`clientForecastingAdRenderer`），沒有實際的廣告。
- 原因不明。可能是帳號、這次的廣告頻率、少宣告的格式，或是跳轉。從頭播的 `ykSHce1y3xQ` 也一樣。
