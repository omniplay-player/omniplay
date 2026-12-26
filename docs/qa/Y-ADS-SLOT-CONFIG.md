# Y-ADS-SLOT-CONFIG（#930）驗收

- 日期：2026-12-26
- 執行檔：main `6f16d97a` 的 release build（#931 合併後）
- 驗收 1、2 由 CI 與審查確認。qa 做驗收 3、4。

## 驗收 4：決定 222 播放檢查 PASS

沒有設定 `OMNIPLAY_YT_ADS`，`yt-play aqz-KE-bpKQ 20`：

| 帳號 | 結束碼 | frames | media bytes | part 46 |
|---|---|---|---|---|
| 登入 | 0 | `shown=1155 dropped=1 (0.09%)` | 19574637 | 0 |
| 未登入 | 0 | `shown=1157 dropped=0 (0.00%)` | 19574637 | 0 |

## 驗收 3：實測

- 設定：已登入，`OMNIPLAY_YT_ADS=1`，沒有設定 `OMNIPLAY_YT_ABR`，`yt-play <id> 60`。
- 影片：`awUH8xkJlAw`、`xJZB4cPOQTw`、`hSf_sSSortI`、`ykSHce1y3xQ` 輪流，20 次（上限）。
- 有片頭廣告的載入：1 次（第 1 次，`awUH8xkJlAw`）。沒有到 3 次。

### 有廣告的 1 次（第 1 次）

1. 預告：`ads forecast_only=0 real=2 unknown=4`。
2. `ad2 not listed: the item has no video id`，第 2 則廣告沒有列入。項目的 renderer 和 #925 相同。
3. 沒有送廣告的 `player` 請求（`player request` 0 次）。
4. `stream=` 的順序：

| 請求 | `stream=` | `fields=` | `streamer_context=` | 回應 |
|---|---|---|---|---|
| #1 | `main` | 1:15、5:1407、16:26、17:12、19:137 | 1:39、2:94 | `context_update`、`next_request_policy`，沒有媒體，`backoff_ms Some(4800)` |
| #2 | `ad1` | 1:15、5:1156、16:12、19:137 | 1:39、2:94 | 廣告的媒體 106246 bytes |
| #3 | `ad1` | 1:20、2:12/12、5:1156、16:12、19:294 | 1:39、2:94、3:68、5:85 | 廣告的媒體 104696 bytes |
| #4 以後 | `main` | 1:22、5:1407、16:26、17:12、19:227 起 | 1:39、2:94、3:0 或 82、5:86 | 正片的媒體 |

- #1 與 #4 以後的 config 前 8 碼都是 `bbad943f`，網址都是 `992f70d6`。
- #2、#3 的 config 是 `169435d1`，網址是 `fb187dff`。

5. 廣告的 media header：`video ad1`，itag 140（`track ad1 audio`，2 次）與 itag 160（`track ad1 video`，2 次）。廣告合計 210942 bytes。
6. 廣告播放：
   - `stage ad 1/1 engine started`。
   - `ad stage over via=ended`，`frames: shown=144 dropped=0 (0.00%) span=6.49s`。
   - `ad ping` 有 `impressionPings`（2 次）、`progressPings`、`completePings`。
7. 廣告播完後正片開始：
   - `stage video engine started in 103 ms`。
   - `frames: shown=3539 dropped=9 (0.25%) span=59.73s`。
8. 結束碼 0。

`has no player_response`：20 次都沒有出現。

### 沒有廣告的 19 次（第 2～20 次）

19 次的結果都相同：

- `ads forecast_only=1 real=0 unknown=<N>`。
- `ads stop: preroll is empty`。
- 畫面訊息是 `ADS_MSG`（「這部影片有廣告，播放器還不支援廣告」），結束碼 1。正片沒有播放。

各影片的次數：`awUH8xkJlAw` 4 次、`xJZB4cPOQTw` 5 次、`hSf_sSSortI` 5 次、`ykSHce1y3xQ` 5 次。

## 第 2 個 `stream=ad1` 請求（platform-merge 的第 2 點）

| 項目 | omniplay #3（第 2 個 `ad1`） | 網頁的第 2 個以後的廣告請求（OBS8、OBS9） |
|---|---|---|
| 最上層欄位 | 1、2、5、16、19 | 1、2、3、5、16、19（3 不是每次都有） |
| `streamer_context` 子欄位 | 1:39、2:94、3:68、5:85 | 1:35、2:85、3:84～132、5:86（或 86/85） |
| cookie（子欄位 3） | 有（68） | 有 |
| `sabr_contexts`（子欄位 5） | 有（85） | 有 |

- cookie 與 context 都有，沒有固定缺少。所以不另外通知 lead 開任務。
- 第 1 個 `ad1` 請求（#2）沒有 cookie 與 `sabr_contexts`，和驗收 1 的規格相同。網頁的第 1 個廣告請求也只有子欄位 1、2。
- PO token（子欄位 2）的長度：omniplay 每個請求都是 94。網頁的第 1、2 個請求是 10，之後是 85。

## 發現

1. 20 次只有 1 次有片頭廣告。其他 19 次的 `player` 回應只有預告（`forecast_only=1 real=0`）。這時 omniplay 停止並顯示 `ADS_MSG`，結束碼 1，正片沒有播放。網頁在沒有片頭廣告時直接播正片（OBS9 第 1、2 輪）。
2. 第 2 則廣告仍然是 `ad2 not listed: the item has no video id`。
