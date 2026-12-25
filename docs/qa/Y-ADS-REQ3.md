# Y-ADS-REQ3 驗收（qa，issue #854，含 #846）

- 日期：2026-12-25 22:40～23:00（台北）。
- 執行檔：main c7bbd12c 的 release build（含 #855 530a630b、#862）。從 commit 用 `git archive` 建置。
- 指令：主 tree 的 `tools/headless.sh`，加 `OMNIPLAY_YT_ADS=1`，`yt-play <id> 60`。真實的 YouTube cookie，mode=login，loggedOut=false。
- 每部片最多載入 10 次，出現廣告的 media header 就停。log 在寫檔前過濾，只留主機、路徑、欄位、itag、數字。

## 判定：FAIL

3 部片各載入 10 次，共 30 次，都沒有廣告的分段，也都沒有正片的畫面。30 次的結束碼都是 1。

## 每部片的結果

| 影片 | 載入次數 | ads forecast | 廣告的 media header | 服務送的影片格式 | 選的影片格式 | 請求數 | 結束碼 |
|---|---|---|---|---|---|---|---|
| hSf_sSSortI | 10 | real=2 unknown=8 | 0 | 298 avc1.4D4020（dropped: unknown-format） | 299 avc1.64002A 1080 | 6 | 1（10 次） |
| awUH8xkJlAw | 10 | real=2 unknown=4 | 0 | 298 avc1.4D4020（dropped: unknown-format） | 299 avc1.64002A 1080 | 7 | 1（10 次） |
| LXb3EKWsInQ | 10 | real=2 unknown=1 | 0 | 298 avc1.4D4020（dropped: unknown-format） | 299 avc1.64002A 1080 | 7 | 1（10 次） |

- 30 次的結果都相同。每次的 media header 都只有 3 種，每種 6 個：
  - `video main, itag 140, track audio`
  - `video main, itag 140, buffered-ahead`
  - `video main, itag 298, dropped: unknown-format`
- 錯誤行：`request failed: the server sent no data the tracks need`，畫面上顯示「無法開始下載影片。請檢查網路後重新播放。」。

## 逐項

1. **廣告 id 的 media header 與格式**：沒有。30 次都是 0 個。每次都停在 `phase ad1`，`player_time_ms` 一直是 0。
2. **正片的格式**：已經不是 278（VP9）。服務改送 298（avc1.4D4020，`format 298 init: video/mp4; codecs="avc1.4D4020"`）。omniplay 選的是 299，298 不在選的軌裡，omniplay 丟掉它（`dropped: unknown-format`）。298 是 avc1，omniplay 能解。
3. **結束碼**：30 次都是 1。
4. **畫面**：廣告與正片都沒有畫面。第 1 行 log 之後 1～3 s，程式就結束，排定在 6 s、50 s 的截圖都沒有產生。
5. **abr caps**：每次都是 `abr caps video=2,8 audio=1 max_height=1080`，和這台機器相符（AV1 能解，上限 1080）。符合。
6. **abr fields（#846）**：第 1 個請求起就有 18、19：
   - `request #1`：`abr fields=18,19,28,34,35,40,38,72`
   - `request #2` 起：`abr fields=18,19,23,28,34,35,40,38,72`
   - 符合。

## 第 1 次載入的請求順序（LXb3EKWsInQ，第 1 次）

- `request #1`：phase ad1，buffered 都是空的。`response #1`：只有 context_update、next_request_policy，media 0 bytes，backoff_ms 4800。
- `request #2`～`#7`：buffered 只有 audio 1..3，phase ad1。
- 每個 response 都一樣：format_init 2（140、298）、media_header 8、media 6540126 bytes。
- response 的 new 只在 `#2` 是 1，之後是 0。
- 服務每次重送相同的 298 與 140 分段。omniplay 丟掉 298，buffered 沒有變，請求就一直相同，直到放棄。
- 每個 response 行都有 `live true`。照原樣記錄，3 部片都不是直播。

## 和 Y-ADS-REQ2（e0e1d10e）比較

- REQ2：服務送 278、330（VP9），dropped: unknown-format，結束碼 1。
- REQ3：服務改送 298（avc1 720p60），仍然 dropped: unknown-format，結束碼 1。
- 宣告 f38 之後，服務不再送 VP9，但送的是 omniplay 沒有選的 avc1 格式。
- 廣告的分段仍然沒有出現。lead 依 y-ads-req3.md 的「之後」第 2 點判斷下一步。
