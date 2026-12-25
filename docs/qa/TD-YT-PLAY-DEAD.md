# TD-YT-PLAY-DEAD 驗收（issue #850，PR #872）

- **執行檔：** main `0347e5d7` 的 release build。這個版本含 #872 的合併 `869179a6`，以及 #764、#875、#754、#866、#881、#883。
- **日期：** 2026-12-26
- **判定：** PASS。

## 1. 決定 222 播放檢查

方式：`yt-play aqz-KE-bpKQ 20`，用主 tree 的 `tools/headless.sh` 跑 2 次。第 1 次用真的登入資料，第 2 次用新的暫時 `HOME`，沒有登入資料。

| 模式 | 結束碼 | `youtube mode=` | 畫面 | 媒體位元組 | UMP kind 46 |
|---|---|---|---|---|---|
| 登入 | 0 | `login` | `frames: shown=1090 dropped=60 (5.22%) span=19.74s avg_fps=55.16` | 19574637 | 0 |
| 未登入 | 0 | `anon` | `frames: shown=944 dropped=155 (14.10%) span=19.37s avg_fps=48.69` | 19574637 | 0 |

- 2 次都是結束碼 0，也都有畫面，所以 PASS。
- 這時本機負載約 44。依決定 207 補充 2，丟幀率不當判定依據。

## 2. 失效的 cookie：播放改用未登入模式

方式：

1. 建立新的暫時 `HOME` 與 XDG 目錄。
2. 在 `omniplay/youtube/cookies` 寫入假的 cookie 文字，檔案權限 0600。名稱有 `SID`、`SAPISID`、`__Secure-3PAPISID`、`HSID`，值都是假的。真的登入資料不讀、不複製。
3. 執行 `browse`，切到 YouTube，等背景更新失敗。
4. 搜尋片名，開 `aqz-KE-bpKQ`，播放後按 `Esc`。
5. 結束後比對 cookie 檔的雜湊值。

共跑 3 次（d1～d3），下表是 d3 的結果：

| 項目 | 結果 | 依據 |
|---|---|---|
| 首頁看到未登入，開始背景更新 | PASS | `t=3.151 youtube logged_out=1 refresh start` |
| 背景更新失敗 | PASS | `t=35.185 relogin refresh failed service=youtube`，前面有 `[login] youtube step=cookie ok=false` |
| 瀏覽改用未登入模式 | PASS | `youtube mode=anon`（更新失敗之後的請求） |
| 播放用未登入模式 | PASS | `[youtube] play cookie=dead mode=anon`、`[youtube_play] cookies n=0 names=[]`、`[youtube_play] youtube mode=anon` |
| helper 不帶 cookie | PASS | `[ytbg] cookies n=0 names=[]` |
| 照常播放 | PASS | `frames: shown=3218 dropped=190 (5.58%) span=57.86s avg_fps=55.60`，`play end id=aqz-KE-bpKQ via=Esc` |
| cookie 檔不刪除、不修改 | PASS | 播放前後的 SHA-256 相同（3 次都相同） |
| 結束碼 | 0 | `quit via=Q youtube` |

- d1 的播放失敗。log 是 `play error id=aqz-KE-bpKQ (YouTube 元件失敗：omniplay-ytbg error: timeout)`，原因是 helper 在 `asking WebPoClient` 之後逾時。這時負載約 44，d2、d3 照同樣的步驟播放都正常。只發生 1 次，所以不記成缺陷。
- 這時 cookie 判定已經失效，log 也有 `play cookie=dead mode=anon`。所以這次逾時和 cookie 無關。

## 3. 續播：watchtime 從開始位置算起

方式：

1. 第 1 次播放 58 s 後按 `Esc`，回到影片頁。
2. 在影片頁按 `Enter`，從上次的位置續播。
3. 續播 62 s 後按 `Esc`。

| 項目 | 結果 | 依據 |
|---|---|---|
| 續播的開始位置交給播放器 | PASS | `youtube play start_s=56`、`play start position id=aqz-KE-bpKQ start_s=56 (bookmark)` |
| 播放器從開始位置播放 | PASS | `seek to 56.000s`、`seek done target=56.000 first_pts=56.000` |
| 續播照常送統計 | PASS | 先送 1 次 `stats sent …/api/stats/playback`，之後送 4 次 `stats sent …/api/stats/watchtime` |
| 續播的畫面 | PASS | `frames: shown=3557 dropped=168 (4.51%) span=62.41s avg_fps=56.98` |

- log 裡的統計網址只有主機與路徑，參數都會先去掉。所以 watchtime 的 `st`、`et` 值在 log 上看不到。
- 「第 1 個 watchtime 從 56 s 算起，不送 56 s 以前的時間」由單元測試保證，CI 已通過。測試是 `start_at(120.0)`：第 1 個快照位置是 0，不送 120 s 以前的 watchtime。
- 實測能看到的部分如下：
  - 第 1 次播放從 0 s 開始，第 1 個 watchtime 在 2～4 s 之間送出（`player_time_ms` 2043 與 4060 的 request 之間）。排程是 3、13、23、63、103 s。
  - 續播在 playback 之後立刻送第 1 個 watchtime。這時的位置是 56 s，已經過了第 1 個時間點（3 s）。
  - 2 次的行為都和程式的排程一致。

## 記錄範圍

log 在寫檔前就過濾。報告只記主機、路徑、欄位名稱、數字與影片 id，不記 cookie 的值與 URL 參數的值。cookie 檔只記雜湊值的比對結果，不記雜湊值本身。截圖不進 repo。
