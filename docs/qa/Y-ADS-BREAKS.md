# Y-ADS-BREAKS 驗收（#932，PR #933）

- 版本：main 97f2c83a（release build，由 git archive 建置）。
- 日期：2026-12-26。
- 結論：驗收 4（決定 222 檢查）PASS。驗收 3 FAIL：16 次載入只有 2 次播完片頭廣告。

## 驗收 4：決定 222 播放檢查

指令：`yt-play aqz-KE-bpKQ 20`，不設 `OMNIPLAY_YT_ADS`。

| 狀態 | 結束碼 | 畫面 | part 46 |
|---|---|---|---|
| 已登入 | 0 | shown=1157 | 0 |
| 未登入（暫時 HOME） | 0 | shown=1157 | 0 |

## 驗收 3：廣告時段表

指令：`OMNIPLAY_YT_ADS=1`，`yt-play <影片> 60`。4 部影片輪流播放。已登入 12 次，未登入 4 次。

| 執行 | 影片 | forecast_only | real | breaks | ad_break pos= | 片頭廣告 | 正片 | 結束碼 |
|---|---|---|---|---|---|---|---|---|
| login-1 | awUH | 0 | 2 | 4 | 無 | 格式不支援 | 否 | 1 |
| login-2 | xJZB | 0 | 2 | 7 | 無 | 格式不支援 | 否 | 1 |
| login-3 | hSf_ | 0 | 2 | 8 | 無 | 格式不支援 | 否 | 1 |
| login-4 | ykSH | 0 | 2 | 56 | 無 | 格式不支援 | 否 | 1 |
| login-5 | awUH | 0 | 2 | 4 | 無 | 格式不支援 | 否 | 1 |
| login-6 | xJZB | 0 | 2 | 7 | 無 | 播完，shown=144 | 是 | 0 |
| login-7 | hSf_ | 1 | 0 | 8 | pos=0 HTTP 500，verdict=stop | 無 | 否 | 1 |
| login-8 | ykSH | 1 | 0 | 56 | pos=0 HTTP 500，verdict=stop | 無 | 否 | 1 |
| login-9 | awUH | 1 | 0 | 4 | pos=0 HTTP 500，verdict=stop | 無 | 否 | 1 |
| login-10 | xJZB | 1 | 0 | 7 | pos=0 HTTP 500，verdict=stop | 無 | 否 | 1 |
| login-11 | hSf_ | 1 | 0 | 8 | pos=0 HTTP 500，verdict=stop | 無 | 否 | 1 |
| login-12 | ykSH | 1 | 0 | 56 | pos=0 HTTP 500，verdict=stop | 無 | 否 | 1 |
| anon | awUH | 0 | 2 | 4 | 無 | 播完，shown=144 | 是 | 0 |
| anon | xJZB | 0 | 2 | 7 | 無 | 格式不支援 | 否 | 1 |
| anon | hSf_ | 0 | 2 | 8 | 無 | 格式不支援 | 否 | 1 |
| anon | ykSH | 0 | 2 | 56 | 無 | 格式不支援 | 否 | 1 |

- 每次載入都是 `unknown=0`。
- 同一部影片的 `breaks=` 每次相同：awUH 4、xJZB 7、hSf_ 8、ykSH 56。
- 16 次都沒有 `reload n=`，所以沒有重取前後的 `breaks=` 可比較。
- 只看到 `ad_break pos=0`。片中與片尾的 `ad_break pos=` 都沒有出現。成功的 2 次播到 60 s 結束。片尾那行可能因 3 s 結束等待而缺少（platform-merge 說明），不代表沒送。
- 有真實廣告的 10 次都有 `ad2 not listed`：`slotType=SLOT_TYPE_IN_PLAYER`、`triggerEvent=SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED`，原因是項目沒有影片 id。

### 成功的 2 次

- 廣告用 itag 140 加 160。媒體 106246 B 與 104696 B。
- `ad stage over via=ended`，廣告畫面 shown=144 dropped=0。
- 之後正片接著播，結束碼 0。

## 發現

1. 只有預告（forecast_only=1）時，`ad_break pos=0` 的請求每次回 HTTP 500。已登入 6 次都一樣。之後 `verdict=stop`、`ads stop: preroll is empty`，顯示廣告訊息，結束碼 1。
2. 有真實廣告的 10 次中有 8 次失敗。廣告的格式清單有 VP9（itag 278，`video/webm; codecs="vp09.00.11.08"`）。log 有 `unsupported format itag=278`，接著 `ad stage error: 服務送來的格式不支援，已停止播放。`，結束碼 1。itag 140 的音訊已收到 init segment。
3. 成功的 2 次，廣告的影片是 itag 160。

## 記錄規則

- log 寫檔前已過濾。只記主機、欄位名稱、itag、長度、數量、狀態碼、影片 id 字首。
- 沒有記 cookie、token、`visitorData` 與 URL 參數值。

## 重驗：驗收 3（main 9972c0d6，#938 合併後）

- 日期：2026-12-26。指令同上：`OMNIPLAY_YT_ADS=1`，`yt-play <影片> 60`。已登入 12 次，未登入 4 次。
- 結論：PASS。16 次結束碼都是 0，正片都有播放。沒有 HTTP 500，沒有 `unsupported format`。

| 執行 | 影片 | forecast_only | real | breaks | 片頭廣告 | 正片畫面 | 結束碼 |
|---|---|---|---|---|---|---|---|
| login-1 | awUH | 0 | 2 | 4 | 播完，shown=144 | 3342 | 0 |
| login-2 | xJZB | 1 | 0 | 7 | 無 | 3472 | 0 |
| login-3 | hSf_ | 1 | 0 | 8 | 無 | 3526 | 0 |
| login-4 | ykSH | 0 | 2 | 56 | 播完，shown=144 | 1424 | 0 |
| login-5 | awUH | 1 | 0 | 4 | 無 | 3526 | 0 |
| login-6 | xJZB | 1 | 0 | 7 | 無 | 3543 | 0 |
| login-7 | hSf_ | 0 | 2 | 8 | 播完，shown=300 | 3534 | 0 |
| login-8 | ykSH | 1 | 0 | 56 | 無 | 1420 | 0 |
| login-9 | awUH | 1 | 0 | 4 | 無 | 3517 | 0 |
| login-10 | xJZB | 0 | 2 | 7 | 播完，shown=144 | 3444 | 0 |
| login-11 | hSf_ | 1 | 0 | 8 | 無 | 3473 | 0 |
| login-12 | ykSH | 1 | 0 | 56 | 無 | 1409 | 0 |
| anon | awUH | 0 | 2 | 4 | 播完，shown=144 | 3508 | 0 |
| anon | hSf_ | 0 | 2 | 8 | 播完，shown=480 | 3398 | 0 |
| anon | xJZB | 0 | 2 | 7 | 播完，shown=144 | 3459 | 0 |
| anon | ykSH | 0 | 2 | 56 | 播完，shown=144 | 1424 | 0 |

- 只有預測的 8 次不再送 `ad_break pos=0`，正片照常播放。上一輪是 6 次 HTTP 500、結束碼 1。
- 有片頭廣告的 8 次都播完（`via=ended`），正片接著播。上一輪的 VP9 itag 278 失敗沒有出現。
- 60 s 內沒有片中位置，所以這輪沒有片中的 `ad_break`。片中的請求看 `docs/qa/Y-ADS-BREAK-PARAMS.md`：7 個都有回應，沒有 HTTP 500。
- 每次都是 `unknown=0`，`breaks=` 和上一輪相同。
- 沒有 `reload n=`。
- `ad2 not listed` 有 8 次，都是 `slotType=SLOT_TYPE_IN_PLAYER`、`triggerEvent=SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED`。
- ykSH 的正片畫面約 1420，60 s 內的影格數比其他影片少，和上一輪相同。
