# Y-ADS-REQ4（#874）驗收 5

- 日期：2026-12-26
- 執行檔：main `b340a2f6` 的 release build（#899 合併後）
- 設定：`OMNIPLAY_YT_ADS=1`。每部影片跑 2 種設定：
  - `none`：沒有設定 `OMNIPLAY_YT_ABR`。
  - `vf`：`OMNIPLAY_YT_ABR=viewport,f72`（決定 224）。
- 影片：`hSf_sSSortI`、`awUH8xkJlAw`、`LXb3EKWsInQ`、`ykSHce1y3xQ`、`xJZB4cPOQTw`
- 每部影片每種設定最多載入 10 次，出現廣告的 media header 就停。
- 有登入與未登入各做 1 輪，合計 200 次載入。
- 負載沒有逐次記錄。寫報告時 `uptime` 是 18.48、20.81、24.50。

## 結論

驗收 5 FAIL。

- 200 次載入都沒有廣告的 media header，也沒有廣告畫面。
- 有廣告的載入都以結束碼 1 結束，正片沒有開始。
- `none` 和 `vf` 的結果相同：廣告階段的每個回應都是 part 46（`reload_player_response`），`media 0 bytes`。

## 每次載入都相同的部分

下面是有廣告、沒有逾時的 188 次載入（登入 91 次、未登入 97 次）：

1. 預告：`ads forecast_only=0 real=2 unknown=<N>`。
2. 廣告的 `player` 請求只有 1 個：`ad1 player request: playabilityStatus=OK len=<35118～38631> audio itags=[140]`。沒有 `ad2` 的請求。
3. 廣告階段的請求：`phase ad1`，`selected audio (f16) n=1 itags [140]`，`no video (f17)`。
   - `none` 的 `abr fields=28,34,35,40`。
   - `vf` 的 `abr fields=18,19,28,34,35,40,72`。
   - 2 種設定都沒有欄位 38。
4. 回應 #1～#5 都有 `reload_player_response`，`media 0 bytes`，`headers 0`。
   - 回應 #1 的 parts：`context_update`、`next_request_policy`、`protection_status`、`reload_player_response`、`skipped`。
   - 之後的回應少了 `context_update`。
   - part 46 的內容：`fields=1,1.1`，大小是 `1:bytes:135,1.1:bytes:132`（455 行）或 `1:bytes:147,1.1:bytes:144`（485 行）。
5. 第 5 或第 6 個請求後：`request failed: the server sent no data the tracks need`。
6. 畫面訊息：「無法開始下載影片。」，後面接檢查網路的提示。結束碼 1。

## 各影片的結果

「part 46」欄：廣告階段的回應都是 part 46，最後 `request failed` 的次數。

「逾時」欄：`omniplay-ytbg error: timeout` 或 `load_failed`，沒有進到廣告的 SABR 請求。

| 帳號 | 影片 | unknown | 設定 | 載入 | part 46 | 逾時 | 播放 | 廣告 header |
|---|---|---|---|---|---|---|---|---|
| 登入 | `hSf_sSSortI` | 8 | none | 10 | 10 | 0 | 0 | 0 |
| 登入 | `hSf_sSSortI` | 8 | vf | 10 | 10 | 0 | 0 | 0 |
| 登入 | `awUH8xkJlAw` | 4 | none | 10 | 9 | 1 | 0 | 0 |
| 登入 | `awUH8xkJlAw` | 4 | vf | 10 | 10 | 0 | 0 | 0 |
| 登入 | `LXb3EKWsInQ` | 1 | none | 10 | 10 | 0 | 0 | 0 |
| 登入 | `LXb3EKWsInQ` | 1 | vf | 10 | 6 | 4 | 0 | 0 |
| 登入 | `ykSHce1y3xQ` | 56 | none | 10 | 7 | 3 | 0 | 0 |
| 登入 | `ykSHce1y3xQ` | 56 | vf | 10 | 9 | 1 | 0 | 0 |
| 登入 | `xJZB4cPOQTw` | 7 | none | 10 | 10 | 0 | 0 | 0 |
| 登入 | `xJZB4cPOQTw` | 7 | vf | 10 | 10 | 0 | 0 | 0 |
| 未登入 | `hSf_sSSortI` | 8～9 | none | 10 | 10 | 0 | 0 | 0 |
| 未登入 | `hSf_sSSortI` | 8 | vf | 10 | 10 | 0 | 0 | 0 |
| 未登入 | `awUH8xkJlAw` | 4 | none | 10 | 10 | 0 | 0 | 0 |
| 未登入 | `awUH8xkJlAw` | 4 | vf | 10 | 8 | 2 | 0 | 0 |
| 未登入 | `LXb3EKWsInQ` | 1 | none | 10 | 10 | 0 | 0 | 0 |
| 未登入 | `LXb3EKWsInQ` | 1 | vf | 10 | 9 | 0 | 1 | 0 |
| 未登入 | `ykSHce1y3xQ` | 56 | none | 10 | 10 | 0 | 0 | 0 |
| 未登入 | `ykSHce1y3xQ` | 56 | vf | 10 | 10 | 0 | 0 | 0 |
| 未登入 | `xJZB4cPOQTw` | 7 | none | 10 | 10 | 0 | 0 | 0 |
| 未登入 | `xJZB4cPOQTw` | 7 | vf | 10 | 10 | 0 | 0 | 0 |

## 記錄項目

| 項目 | 結果 |
|---|---|
| 廣告的 `player` 請求數與狀態 | 每次 1 個（`ad1`），`playabilityStatus=OK`。預告是 `real=2`，沒有 `ad2` 的請求 |
| 廣告階段的 f16 項目數 | 1（itag 140） |
| 廣告影片 id 的 media header 與 itag | 200 次都沒有 |
| 有沒有廣告畫面 | 沒有 |
| 正片有沒有在廣告後開始 | 沒有 |
| 結束碼 | 199 次是 1，1 次是 0（沒有廣告的那次） |

## 決定 224 的比較

| 項目 | none | vf |
|---|---|---|
| `abr fields` | 28,34,35,40 | 18,19,28,34,35,40,72 |
| 欄位 38 | 沒有 | 沒有 |
| part 46 | 每個回應都有 | 每個回應都有 |
| 廣告分段的 bytes | 0 | 0 |

廣告階段沒有欄位 38，也每次都有 part 46。這和 #884 正片的結果不同：#884 只有請求有 f38 時才有 part 46。

## 例外的載入

1. `anon-LXb3EKWsInQ-vf-3`：這次的 log 沒有 `ads forecast_only` 行，沒有廣告的 `player` 請求。正片直接播放。
   - `media header: video main, itag 299` 與 `itag 140`。
   - `frames: shown=1133 dropped=2 (0.18%)`，`media 23386385 bytes`，結束碼 0。
2. 逾時 11 次（登入 9 次、未登入 2 次）：
   - 8 次在 ytbg 逾時後直接失敗。畫面訊息：「YouTube 元件失敗：omniplay-ytbg error: timeout」。
   - 3 次是廣告的 helper 失敗：`ads stop: helper for the ads: omniplay-ytbg error: timeout`（2 次）、`load_failed`（1 次）。之後的畫面訊息是「這部影片有廣告，播放器還不支援廣告」。
   - 這 11 次和負載有關，不算判定依據。

## 發現

1. 預告 `real=2`，但 omniplay 只送 1 個廣告的 `player` 請求（`ad1`），f16 只有 1 個項目。驗收 1、2 預期有 2 則廣告各 1 個請求，f16 有 2 個 140。
2. 廣告階段的回應都是 part 46，沒有媒體資料。2 種 ABR 設定都一樣。
3. 失敗時的畫面訊息是「無法開始下載影片。」，後面接檢查網路的提示。原因是廣告階段沒有資料，不是網路問題。
