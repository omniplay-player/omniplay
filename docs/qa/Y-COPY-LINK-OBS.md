# Y-COPY-LINK-OBS：網頁版複製連結的輸出格式（qa，只有觀察）

- issue：#1220。需求：REQ-YT-240～243（commit `705e4175`）。
- 日期：2026-12-31。
- 環境：網頁版 YouTube。未登入。
- 瀏覽器：一時瀏覽器（`cred_browser.py open anon`，9338），用完已 close。
- 影片：`aqz-KE-bpKQ`（公開，長度 634.6 s）。直播：`BklbwvfmsvI`（公開直播，沒有廣告）。
- 只記格式與參數名稱，不記 cookie、token、登入資料。

## 結論：部分完成

- 影片網址格式、時間點網址的參數格式、位置 0 秒的選單：完成。
- 播到約 65 s 的觀察：未完成。一時瀏覽器內的播放在約 30～50 s 出現「Something went wrong」錯誤頁（2 次，每次都是）。與影片本身無關的可能性較大，但這一輪沒有找到原因。
- 直播的選單：完成（項目名稱）。

## 1. 影片網址（受 Acceptance 1、2）

- 選單項目：`Copy video URL`。
- 格式：`youtu.be/<影片 id>`。主機 `youtu.be`，路徑只有 1 段。
- 參數：沒有。沒有 `si=` 等追蹤參數。

## 2. 時間點網址

- 選單項目：`Copy video URL at current time`。
- 格式：`youtu.be/<影片 id>?t=<整數>`。
- 參數名稱：`t`。值的形式：整數（觀察於 t 約 8 s 與 t 約 0 s）。
- 小數的形式：未觀察（播放器在這一輪都是整數）。

## 3. 位置 0 秒（REQ-YT-240 (c)）

- 位置 0 秒時，選單仍有 `Copy video URL at current time`。
- 複製的結果是 `youtu.be/<影片 id>?t=<整數>`，值是整數（觀察於 t = 0.00）。

## 4. 直播（Acceptance 3）

- 直播 `BklbwvfmsvI`，位置 0 秒的右鍵選單項目（依序）：
  `Loop`、`Miniplayer`、`Copy video URL`、`Copy video URL at current time`、`Copy embed code`、`Copy debug info`、`Troubleshoot playback issue`、`Stats for nerds`。
- 與影片的選單相同，沒有另外的項目。
- 直播時間點網址的格式：未觀察。

## 5. 未完成的項目

- 播到約 65 s 後的 `Copy video URL at current time`：未做。原因是一時瀏覽器內的播放在約 30～50 s 出錯。
- 小數時間的格式：未觀察。

## 6. 注意

- 選單是英文（一時瀏覽器的顯示語言）。中文介面的項目名稱未確認。
- 網址格式只看到 `youtu.be`。網頁版按「複製」時是否用 `www.youtube.com/watch?v=` 格式，這一輪沒有觀察到。
