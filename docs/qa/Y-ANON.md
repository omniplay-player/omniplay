# qa 報告：Y-ANON（YouTube 未登入模式）

- **Issue：** #803（PR #844）
- **執行檔：** main `b09481f3`（含 #844），用 `git archive` 取出後 release build（`omniplay` 與 `omniplay-ytbg`）。
- **日期：** 2026-12-25
- **判定：** FAIL。搜尋、播放、訂閱與播放清單的「登入後可用」都 PASS。2 項沒有過：
  - 首頁沒有卡片：服務只回提示，熱門頁的請求回 400。
  - 沒有 cookie 時，程式仍然在背景啟動 1 次登入更新，開了無視窗的瀏覽器。

## 方式

- 暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。目錄裡沒有任何服務的登入資料。
- 暫時目錄的 `services.json` 把 Netflix 與 Disney+ 設成移除。原因：沒有 Netflix 的登入資料時，browse 一啟動就結束（`read …/netflix/cookies.json`，結束碼 1）。
- 視窗用主 tree 的 `tools/headless.sh`。log 寫檔前先過濾查詢字串與長字串。
- YouTube 不需要租約。共跑 8 次 browse，每次都切到 YouTube 分頁。

## 結果

| 項目 | 結果 | 依據 |
|---|---|---|
| 未登入模式 | PASS | log `youtube mode=anon`。播放時 `[youtube_play] cookies n=0`、`youtube mode=anon` |
| 首頁有卡片 | FAIL | 6 次都一樣，見「首頁」 |
| 首頁的提示 | PASS | 畫面「推薦影片」下有「這裡沒有推薦，可以先搜尋」。焦點自動移到搜尋欄位，`Esc` 回到首頁看到提示 |
| 搜尋 1 個詞有結果 | PASS | `big buck bunny`：`/youtubei/v1/search` 200，`cards=14`。其他 3 個詞是 13～20 張 |
| 播 1 部沒有廣告的影片 15 s | PASS | `aqz-KE-bpKQ`，見「播放」 |
| 訂閱 | PASS | 「登入後可用」「首頁、搜尋與播放不用登入」與「登入」按鈕。`failed=not-logged-in`，6 ms 內回覆，沒有送請求 |
| 播放清單 | PASS | 同上，`failed=not-logged-in`，11 ms 內回覆 |
| log 沒有 cookie 與 `visitorData` 的值 | PASS | 8 個 log 用 `rg` 查 `visitorData`、`SAPISID`、`Cookie:`，0 行 |
| 有廣告的影片 | 照規則停止 | 搜尋的第 1 個結果有 2 次是有廣告的影片。`ads forecast_only=0 real=2`，訊息「這部影片有廣告，播放器還不支援廣告」，browse 沒有結束 |

## 首頁

- `/youtubei/v1/browse` 回 200。回應只有 `feedNudgeRenderer`，`loggedOut=true`，沒有影片。
- 接著送熱門頁的請求，回 400。
- log：`youtube home fallback=nudge trending_cards=0`、`youtube reply page=home cards=0`。
- 6 次執行都相同。
- 這和 YT-FILL-OBS 第 3 節的觀察不同。那次是網頁版未登入的視窗，首頁有影片。

## 背景登入更新

- 首頁的回應有 `loggedOut=true`，程式就印 `youtube logged_out=1 refresh start`，接著 `[login] youtube step=open ok=true`。
- 約 31 s 後：`[login] youtube step=cookie ok=false`、`relogin refresh failed service=youtube`。
- 暫時目錄裡多了 `omniplay/youtube/browser/` 與 `google-chrome/` 目錄。
- 6 次執行都相同。
- 沒有 cookie 檔時沒有登入可以更新。決定 209 第 1 點的未登入模式，不需要這次更新。每次啟動都會開 1 個無視窗的瀏覽器約 30 s。

## 播放

- 影片：`aqz-KE-bpKQ`。從搜尋結果按 `Enter` 開觀看頁，再按 `Enter` 播放。
- `player` 回應 `loggedOut=true`、`status=OK`。
- 選到的格式：影片 299（avc1，1080p），音訊 258（mp4a）。沒有加密訊號，影片走 libav。
- 播 27.29 s 後按 `Esc`：
  - `frames: shown=1594 dropped=10 (0.62%)`，avg_fps 58.38。
  - sync p95 11.3 ms。
  - `play end … via=Esc`，browse 結束碼 0。

## 給 lead 的重點

- 首頁：服務對沒有 cookie 的請求只回提示，熱門頁回 400。首頁有卡片要怎麼做，要 lead 決定。
- 背景更新：沒有 cookie 檔時，要不要跳過 REQ-YT-094 的背景更新，要 lead 決定。

## Redo 驗收（PR #858）

- **執行檔：** main `742d6add`（含 #858 與 #857），用 `git archive` 取出後 release build。
- **日期：** 2026-12-25
- **判定：** FAIL。首頁的背景更新已經跳過，可是播放時仍然啟動 1 次背景更新，開了無視窗的瀏覽器。其他項目 PASS。
- **方式：** 暫時的 `HOME` 與 XDG 目錄，沒有任何登入資料，沒有 `services.json`。執行 1 次 browse，切到 YouTube 分頁，搜尋後播 `aqz-KE-bpKQ`，再按 `Esc` 回到首頁。

| 項目 | 結果 | 依據 |
|---|---|---|
| (1) 首頁不做背景更新 | PASS | `youtube logged_out=1 refresh skip=no-cookie` |
| (1) 沒有開瀏覽器 | FAIL | 播放開始時有 `[login] youtube step=open ok=true`，約 31 s 後 `step=cookie ok=false` |
| (1) 沒有新增 `youtube/browser/` | FAIL | 結束後有 `omniplay/youtube/browser/`（設定與快取各 1 個）與 `google-chrome/` |
| (2) 不送熱門頁的請求 | PASS | `/youtubei/v1/browse` 只有 2 次，都是首頁，都回 200 |
| (3) 首頁是提示 | PASS | `youtube home fallback=nudge`，`cards=0` |
| (3) 搜尋 | PASS | `cards=19` |
| (3) 播 30 s | PASS | `frames: shown=1878 dropped=0 (0.00%) span=31.84s`，`play end … via=Esc` |
| (3) 回首頁重新載入 | PASS | `youtube home reload after=play` |
| (3) 重新載入後的卡片數 | 0 張（只記錄） | 第 2 次首頁也是 `fallback=nudge`，`cards=0` |
| 結束碼 | 0 | 沒有 `panic` |

- 播放時的背景更新來自 `src/youtube_play.rs` 的 `parse_player_ads`：
  - `player` 回應 `status=OK` 而且 `loggedOut=true` 時，另開 1 個執行緒呼叫 `youtube_login::refresh_once()`。
  - 這裡不看有沒有 cookie 檔。
  - log 的順序：`[youtube_play] service=youtube logged_out=1 status=OK` 之後出現 `[login] youtube step=open ok=true`。

## 第 2 次 Redo 驗收（PR #867）

- **執行檔：** main `84426f65`（含 #867 7e81a36a），用 `git archive` 取出後 release build。
- **日期：** 2026-12-25 23:20
- **判定：** 背景更新的 3 項 PASS。播放 FAIL，原因不在 #867：main 從 #855（530a630b）起，YouTube 播放全部收不到分段。
- **方式：** 和上一次相同。每次用新的暫時 `HOME` 與 XDG 目錄，沒有任何登入資料。執行 1 次 browse，切到 YouTube 分頁，搜尋後播第 1 個結果，再按 `Esc`。共 2 次：
  - 第 1 次搜尋 `aqz-KE-bpKQ`，第 1 個結果是別的影片。這部有片頭廣告，畫面顯示「這部影片有廣告，播放器還不支援廣告」。
  - 第 2 次搜尋片名，開的是 `aqz-KE-bpKQ`。

| 項目 | 結果 | 依據（第 2 次） |
|---|---|---|
| (1) 首頁不做背景更新 | PASS | `youtube logged_out=1 refresh skip=no-cookie` |
| (1) 播放時不做背景更新 | PASS | `player` 回應 `logged_out=1 status=OK` 之後是 `[login] youtube refresh skip=no-cookie`。2 次都沒有 `step=open` |
| (1) 沒有新增 `youtube/browser/` | PASS | 暫時目錄只有 `omniplay/youtube/` 的 2 個 js 快取與 `posters/`。沒有 `youtube/browser/`，沒有 `google-chrome/` |
| (2) 不送熱門頁的請求 | PASS | `/youtubei/v1/browse` 只有 1 次，是首頁，回 200 |
| (3) 首頁是提示 | PASS | `youtube home fallback=nudge`，`cards=0` |
| (3) 搜尋 | PASS | `cards=20` |
| (3) 播 30 s | FAIL | `phase content`，5 個 response 都是 media 0 bytes，`the server sent no data the tracks need`，畫面顯示「無法開始下載影片。請檢查網路後重新播放。」 |
| (3) 回首頁重新載入 | 沒有驗 | 播放失敗，沒有回到首頁的重新載入 |
| 結束碼 | 0 | 按 `q` 結束，沒有 `panic` |

- 播放失敗和登入狀態無關：
  - 同一部影片用真實 cookie 跑 `yt-play aqz-KE-bpKQ 20`，main `84426f65` 也是結束碼 1，media 0 bytes。
  - #855 之前的 `f7d43ea6` 是結束碼 0，`frames: shown=1148`。
  - 已報 lead。
- #867 要驗的背景更新已經改好。播放要等 #855 的問題修好後再驗 1 次。

## 播放補驗（revert #882 之後）

- **執行檔：** main `54045310`（含 #867 與 revert #882）的 release build。
- **日期：** 2026-12-26 00:15
- **判定：** PASS。第 2 次 Redo 留下的 2 項（播 30 s、回首頁重新載入）都通過。
- **方式：** 新的暫時 `HOME` 與 XDG 目錄，沒有任何登入資料。搜尋片名，開 `aqz-KE-bpKQ`，按 `Enter` 播放，80 s 按 `Esc`。

| 項目 | 結果 | 依據 |
|---|---|---|
| 首頁不做背景更新 | PASS | `youtube logged_out=1 refresh skip=no-cookie` |
| 播放時不做背景更新 | PASS | `[login] youtube refresh skip=no-cookie`，沒有 `step=open` |
| 播 30 s | PASS | `frames: shown=2218 dropped=4 (0.18%) span=37.54s avg_fps=59.05` |
| 回首頁重新載入 | PASS | `play end id=aqz-KE-bpKQ via=Esc` 之後是 `youtube home reload after=play`，首頁 `cards=0`（提示） |
| 沒有新增 `youtube/browser/` 與 `google-chrome/` | PASS | 暫時目錄沒有這 2 個目錄 |
| 結束碼 | 0 | `quit via=Q youtube` |

- 前 1 次（`Esc` 在 58 s）的 `span=16.64s` 不到 30 s。播放前的準備花了約 18 s，所以把 `Esc` 改到 80 s 再跑 1 次。上表是第 2 次的結果。
