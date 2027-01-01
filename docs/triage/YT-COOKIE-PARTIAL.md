# YouTube 登入存到不完整的 cookie，首頁沒有影片（triage）

- 來源：lead 轉交 `wt/lead-build/triage-yt-cookie-partial.md`（lead 轉自使用者，回報者是 omarchy 上的 Claude Code）。
- 版本：回報者是 main CI `omniplay-arch-tar` 的 `3477d4e1`。triage 讀的程式是 main 的 `960c8a68`（`src/youtube_login.rs`、`src/browse_youtube.rs`、`src/youtube_catalog.rs`）。行號以 `960c8a68` 為準。
- 高風險：登入狀態（決定 259 第 2 項）。修正的技術段落由 lead 寫。
- 方法：只讀程式與交接單的名稱清單。沒有讀、沒有印 cookie 的值。沒有讀 `~/.config/omniplay/`。沒有開瀏覽器、沒有播放。

## 1. 檔案從哪裡來

cookie 檔有 14 個名稱，沒有任何 SID 類的 1P 名稱。

- 有：`LOGIN_INFO`、`PREF`、`ST-tladcw`、`VISITOR_INFO1_LIVE`、`VISITOR_PRIVACY_METADATA`、`YSC`、`__Secure-3PAPISID`、`__Secure-3PSID`、`__Secure-3PSIDCC`、`__Secure-3PSIDTS`、`__Secure-BUCKET`、`__Secure-ROLLOUT_TOKEN`、`__Secure-YNID`、`__Secure-1PSIDTS`。
- 沒有：`SID`、`HSID`、`SSID`、`APISID`、`SAPISID`、`SIDCC`、`__Secure-1PSID`、`__Secure-1PAPISID`、`__Secure-1PSIDCC`。

這組名稱像是第三方情境（例如嵌入在別的網站裡的 YouTube）送出的 cookie 子集。3P 名稱全部有，而 1P 名稱與 legacy 名稱全部沒有。

兩條寫檔路徑的差別如下。

| 路徑 | 程式 | 寫檔前 | 會不會得到這組名稱 |
|---|---|---|---|
| `--paste` | `paste_with`（第 133 至 138 行） | 沒有 `verify`，只看 `save()` 的條件（第 91 行，`SAPISID` 或 `__Secure-3PAPISID` 任 1 個） | 會。貼上的標頭只要含 `__Secure-3PAPISID` 就能寫入 |
| 專用瀏覽器 | `wait_inner`（第 248 至 284 行） | 先 `verify`（第 264 行），通過才 `save`（第 267 行） | 不太可能。`read_header` 用 `GET_COOKIES`（第 231 行）讀 `HOME_URL` 的全部 cookie，正常會含 1P 名稱 |

判斷：最可能是 `--paste`，與 lead 的推測相符。專用瀏覽器路徑也不是零可能：如果當時 profile 只有 3P 名稱而且 `verify` 通過，也會寫出這組。兩者要靠回報者的指令來分開（見第 6 節）。

## 2. `step=cookie ok=false` 的原因

- `step("cookie", false)` 只在逾時時寫入（第 279 行）。
- log 沒有 `step=verify`。`verify` 只在 `read_header` 回傳 `Some` 時才會執行（第 260 至 261 行）。`read_header` 只在 `SAPISID` 或 `__Secure-3PAPISID` 存在時回傳 `Some`（第 234 行）。
- 所以專用 profile 在 `HOME_URL` 時，`youtube.com` 沒有 `SAPISID`，也沒有 `__Secure-3PAPISID`。lead 第 2 節第 5 點成立。
- 兩行 `refresh start` 各自是獨立的程序。`refresh_once` 的共用 `Refresher` 只在同一程序內限制 1 次（第 374 至 377 行）。

## 3. 首頁現在顯示什麼

有 cookie 檔、`loggedOut=true`、背景更新失敗時，程式的設計如下。

1. 第一次 `loggedOut` 時啟動背景更新（`start_refresh`，`src/browse_youtube.rs` 第 1712 行）。
2. 更新失敗，結果經 `rrx` 送回，設 `login_notice = true`（第 1730 行）。
3. 繪製時，在內容上方畫一條「登入已失效，可以重新登入」與「重新登入」按鈕（第 3426 至 3433 行）。
4. 卡片仍照 `loggedOut` 的回應顯示（REQ-YT-094，第 207 行的註解）。

所以設計上，提示已經存在。回報者說「看不出要重新登入」，這表示下列之一：

- 提示條沒有畫出來。
- 提示條畫出來了，但 `cards=0` 時，畫面沒有人注意到。

triage 讀程式無法確定是哪一個。另外，`cards=0` 也要查：`youtube_catalog.rs` 第 502 行的條件會在有 cookie、`loggedOut` 時走 `nudge` 分支，`nudge` 的卡片也是 0 張。這一點 triage 沒有查出原因。

REQ 的文字：

- REQ-YT-094（`docs/requirements/multi-service.md` 第 320 行）：播放器不當機，也不擋播放。沒有要求首頁要提示重新登入。
- REQ-MSV-040（第 133 行）：登入失效時，分區最上方要有「登入已失效」這一列，帶「重新登入」按鈕。這一條已經涵蓋 丙 的要求。

## 4. lead 的三個方向（triage 的評估）

### 甲：`save()` 要求兩個名稱都有，貼上的登入先 `verify`

- 能擋住這組 3P 子集。檔內沒有 `SAPISID`，所以不會寫入。
- 缺口 1：`paste_with` 目前沒有 `verify` 參數。要加注入，測試也要一起改（lead 寫）。`verify` 要打一次網路，貼上時會多等一次。
- 缺口 2：不能保證所有有效登入都有 `SAPISID`。如果有，甲會把正常登入也擋掉。要確認：回報者複製過來、能用的檔裡，有沒有 `SAPISID` 與 `__Secure-3PAPISID`。只問名稱，不問值。
- 甲不能修復已經存在的壞檔。壞檔還在時，要靠 乙 判斷。

### 乙：`logged_in()` 用同樣的條件

- `logged_in()`（第 333 行）只用在判斷登入模式。目前任 1 個名稱就算已登入。
- 改成兩個名稱都要，壞檔就會被當成未登入。
- 注意：`Refresher::refresh`（第 349 行）只看檔案存不存在，不看 `logged_in()`。所以壞檔仍會觸發背景更新，然後進入 丙 的提示。lead 要確認這樣是不是要的流程。

### 丙：有 cookie 檔、`loggedOut` 時顯示重新登入提示

- 提示條與文字已經存在（第 3426 至 3433 行），REQ-MSV-040 也已要求。
- 所以 丙 不是新增功能，是確認提示條真的畫出來。要確認這一點需要畫面觀察（回報者或 qa），triage 沒有做。
- 如果要改，改的是提示條的顯示條件，不是新增文字。REQ-YT-094 的文字沒有提到提示，sa 要確認要不要寫進 REQ。

## 5. 建議的交接（交 pm，標「需 lead」）

1. 高風險第 2 項。技術段落由 lead 寫。
2. 甲 與 乙 一起做，分開做會留下缺口。甲 擋住新的壞檔，乙 處理已經存在的壞檔。
3. 丙 先確認提示條是否畫出來。如果沒有，修正在 `browse_youtube.rs` 的繪製條件。
4. 測試用假 cookie，名稱照交接單。不要用真實的值。

## 6. 需要回報者回答的問題（只問指令，不問值）

1. 檔案是用哪個指令寫的：`omniplay login youtube`（專用瀏覽器），還是 `omniplay login youtube --paste`。這一題能分開第 1 節的兩條路徑。
2. 交接單第 6 節說 cachy 複製來的檔可以用。如果 lead 需要確認甲的風險，要問它有沒有 `SAPISID` 與 `__Secure-3PAPISID`。這是名稱的問題，但交接單寫「不要再要更多內容」，所以由 lead 決定要不要問。
3. 首頁有沒有出現「登入已失效，可以重新登入」那一條。這一題是畫面，不是 cookie。

## 7. 限制

- 沒有重現。triage 沒有跑測試，也沒有用假 cookie 驗證 `save()` 接受 3P 子集。由 `save()` 的程式（第 91 行）推論，`__Secure-3PAPISID` 就足以通過。
- 版本不同：交接單的 `3477d4e1` 與 triage 讀的 `960c8a68` 不一樣。如果 `3477d4e1` 到 `960c8a68` 之間改過 `youtube_login.rs`，上面的行號要重新對。
- 沒有讀 cookie 的值，也沒有讀 `~/.config/omniplay/youtube/`。
