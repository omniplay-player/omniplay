# Y-ADS-BREAK-PARAMS 驗收（#938，PR #940）

- 版本：main 9972c0d6（release build，由 git archive 建置）。
- 日期：2026-12-26。
- 結論：驗收 4 PASS，驗收 3 PASS。9 次載入都沒有 HTTP 500。只有預測的片頭不再送 `ad_break`，正片照常播放。片中的 `ad_break` 都有回應，verdict 是 `play_on` 或 `stop`。

## 驗收 4：決定 222 播放檢查

指令：`yt-play aqz-KE-bpKQ 20`，不設 `OMNIPLAY_YT_ADS`。

| 狀態 | 結束碼 | 畫面 | part 46 |
|---|---|---|---|
| 已登入 | 0 | shown=1135 dropped=15（1.30%） | 0 |
| 未登入（暫時 HOME） | 0 | shown=1128 dropped=16（1.40%） | 0 |

## 驗收 3：`ad_break` 請求

指令：`OMNIPLAY_YT_ADS=1`。ykSH 與 hSf_ 播 200 s，awUH 與 xJZB 播 60 s。已登入 8 次，未登入 1 次。

| 執行 | 影片 | ads | 片頭廣告 | `ad_break`（pos、index、送出時的位置、verdict） | 播過片中位置時 | 正片畫面 | 結束碼 |
|---|---|---|---|---|---|---|---|
| login-1 | ykSH | real=2 breaks=56 | 播完 | 113566、1、107833、`play_on`；204500、2、197375、`stop` | 113566 播過；204500 前停止，顯示片中廣告訊息 | 4745，198.34 s | 1 |
| login-2 | hSf_ | real=2 breaks=8 | 播完 | 172867、1、167767、`play_on` | 播過 | 11882，199.77 s | 0 |
| login-3 | awUH | real=2 breaks=4 | 播完 | 無（60 s 內沒有片中位置） | - | 3537，59.76 s | 0 |
| login-4 | xJZB | forecast_only=1 breaks=7 | 無，不送 `ad_break` | 無 | - | 3457，59.44 s | 0 |
| login-5 | ykSH | forecast_only=1 breaks=56 | 無，不送 `ad_break` | 113566、1、107834、`stop` | 108.83 s 停止，沒有播過位置，顯示片中廣告訊息 | 2598，108.83 s | 1 |
| login-6 | hSf_ | real=2 breaks=8 | 播完 | 172867、1、167784、`play_on` | 播過 | 11730，199.44 s | 0 |
| login-7 | awUH | real=2 breaks=4 | 播完 | 無 | - | 3532，59.76 s | 0 |
| login-8 | xJZB | forecast_only=1 breaks=7 | 無，不送 `ad_break` | 無 | - | 3498，59.42 s | 0 |
| anon | ykSH | real=2 breaks=56 | 播完 | 113566、1、107834、`play_on`；204500、2、197417、`play_on` | 2 個位置都播過 | 4778，199.79 s | 0 |

- 9 次的 log 都沒有 `HTTP 500` 與 `請求失敗`。log 沒有記狀態碼。verdict 是從回應讀出的，所以 7 個 `ad_break` 都有收到 JSON 回應。
- `ad_break` 在位置前約 5.7 s 送出。每個位置只送 1 次。
- `stop` 的 2 次都在位置前停止，顯示「這部影片有片中廣告，播放器還不支援」，結束碼 1。這是 #932 驗收 3 第 3 點規定的行為（有實際廣告時停止）。
- 同一個位置的結果會變：ykSH 的 113566 有 2 次 `play_on`、1 次 `stop`。204500 已登入是 `stop`，未登入是 `play_on`。
- log 的 `params_len=311`。OBS11 網頁的 `params` 是 354。網頁與 omniplay 拿到的 player 回應不同，長度不同不一定是錯誤，這次沒有比對值。

## 記錄規則

- log 寫檔前已過濾。只記欄位名稱、位置、index、長度、verdict、影片 id 字首。
- 沒有記 cookie、token、`params` 的值與 URL 參數值。
