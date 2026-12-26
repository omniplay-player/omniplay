# Y-ADS-AD-FORMAT 驗收（#936，PR #937）

- 版本：main d94d6eb6（release build，由 git archive 建置）。
- 日期：2026-12-26。
- 結論：驗收 4 PASS，驗收 3 PASS。有片頭廣告的 5 次載入都選 H.264，沒有 `unsupported format`，廣告播完後正片接著播。

## 驗收 4：決定 222 播放檢查

指令：`yt-play aqz-KE-bpKQ 20`，不設 `OMNIPLAY_YT_ADS`。量測時負載約 41。

| 狀態 | 結束碼 | 畫面 | part 46 |
|---|---|---|---|
| 已登入 | 0 | shown=1130 dropped=14（1.22%） | 0 |
| 未登入（暫時 HOME） | 0 | shown=1107 dropped=32（2.81%） | 0 |

## 驗收 3：廣告的格式

指令：`OMNIPLAY_YT_ADS=1`，`yt-play <影片> 60`。已登入 12 次，4 部影片輪流。另外補未登入 4 次，增加有片頭廣告的樣本。

### 有片頭廣告的載入

| 執行 | 影片 | 廣告請求 f17 | 廣告請求 f16 | 廣告 media header 的 itag | `unsupported format` | 廣告播完 | 正片 | 結束碼 |
|---|---|---|---|---|---|---|---|---|
| login-1 | awUH | 137 | 140 | 137、140 | 無 | 是，shown=144 | 是，shown=3475 | 0 |
| anon | awUH | 137 | 140 | 137、140 | 無 | 是，shown=144 | 是，shown=3476 | 0 |
| anon | xJZB | 137 | 140 | 137、140 | 無 | 是，shown=144 | 是，shown=3457 | 0 |
| anon | hSf_ | 137 | 140 | 137、140 | 無 | 是，shown=360 | 是，shown=3510 | 0 |
| anon | ykSH | 137 | 140 | 137、140 | 無 | 是，shown=144 | 是，shown=1413 | 0 |

- 廣告的 2 個請求都有 f16 與 f17，各 12 B。
- 廣告都是 `ad stage over via=ended`。
- ykSH 的正片 shown=1413，span 59.71 s，dropped 3（0.21%）。
- 16 次載入都沒有 `unsupported format` 與 `unplayable`。#932 的 8 次 VP9 278 失敗這次沒有出現。

### 只有預測的載入

- 已登入的第 2～12 次，共 11 次，都是 `forecast_only=1 real=0`。
- 11 次都是 `ad_break pos=0` 回 HTTP 500，結束碼 1。這是 lead 寫明的已知限制，不列入驗收 3。

## 記錄規則

- log 寫檔前已過濾。只記欄位名稱、itag、長度、數量、狀態碼、影片 id 字首。
- 沒有記 cookie、token、`visitorData` 與 URL 參數值。
