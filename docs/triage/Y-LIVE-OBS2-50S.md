# Y-LIVE-OBS2：anon 瀏覽器約 50 秒播放失敗的只讀診斷（triage）

- issue：#1224。
- 依據：`wt/lead-build/lead-obs2-50s.md` 第 2.2 節（lead 決定）、`docs/qa/Y-LIVE-OBS2.md` 第 2 輪第 3 步、`docs/qa/Y-LIVE-OBS.md`、`docs/qa/Y-COPY-LINK-OBS.md`、`docs/qa/YT-OBS.md`、`tools/cred_browser.py`。
- 日期：2026-12-31。
- 方法：只讀紀錄與程式碼。triage 沒有開瀏覽器、沒有播放、沒有申請租約、沒有送訊號給任何程序。
- 不改瀏覽器的身分或自動化訊號，不偽造 PO token（決定 56）。

## 結論摘要

1. 現有紀錄不足以判定根因。第 1 項（錯誤代碼與畫面文字）與第 3 項（`playabilityStatus`）紀錄沒有記錄。第 2 項（最後幾個 `videoplayback` 的 HTTP 狀態）只記了 heartbeat 的 200，沒有記 `videoplayback`。
2. 能確定的事實只有以下幾項。失敗時 `.ytp-error` 元素存在。`paused` 為 true。`readyState` 為 0。`currentTime` 為 0。錯誤出現在約 50 秒。發生前沒有 `ad-showing`。
3. 三個條件的比對，目前只有 1 組對照，而且不乾淨：
   - anon 條件（headless、暫時設定檔、未登入）：Y-LIVE-OBS、Y-COPY-LINK-OBS、Y-LIVE-OBS2 共 4 次以上，約 30 至 51 秒失敗。
   - 使用者桌面的已登入 Chrome（YT-OBS）：同一部直播 `UA2X9SfRVW0` 播了約 2 分鐘，沒有失敗。
   - 這組對照同時改了 3 個條件（headless、設定檔、登入狀態），所以不能分辨是哪一個造成失敗。另外 YT-OBS 的紀錄沒有說明是否有 `--headless`，且不是 `cred_browser.py` 開的瀏覽器。
4. 2.1 的 qa 重做最能分辨條件。qa 用已登入的 `cred_browser.py open youtube` 重做。如果已登入的瀏覽器能播過 50 秒，失敗與未登入有關。如果仍在約 50 秒失敗，失敗與登入無關，應查 headless 或設定檔。

## 逐項狀態

### 1. 錯誤代碼與畫面文字

- 紀錄：`.ytp-error` 元素存在。Y-COPY-LINK-OBS 記錄畫面顯示「Something went wrong」錯誤頁，2 次都在約 30 至 50 秒出現。
- 缺口：沒有記錄 `.ytp-error-content-wrap` 的文字、錯誤代碼（如 `player-error` 的 code 或 `ytp-error` 的子元素文字）。沒有記 Chrome 的 console 錯誤。
- 所需紀錄：失敗時讀 `.ytp-error` 與 `.ytp-error-content-wrap` 的文字，以及 `video.error.code`（`MediaError` 的代碼 1 至 4）。這些是讀 DOM，不改頁面。

### 2. 失敗前的 `videoplayback` HTTP 狀態

- 紀錄：`g-VhekwNE9I` 的 `videoplayback` 計數 20，heartbeat 計數 5，其他 273。`player/heartbeat` 在約 3.6、18.7、33.7、48.8 秒的 POST 都是 200。
- 缺口：沒有記 `videoplayback` 的 `status`，沒有記最後 5 個請求的時間點，沒有記 `Network.loadingFailed` 或 `blockedReason`。
- 觀察：heartbeat 在約 48.8 秒仍是 200，錯誤在約 50.4 秒。在 50 秒前後，`videoplayback` 是否開始失敗，紀錄不足以判定。
- 所需紀錄：CDP `Network.responseReceived` 與 `Network.loadingFailed`，只記主機、路徑（不記查詢字串）、狀態碼與時間。

### 3. `playabilityStatus`

- 紀錄：沒有記錄。Y-LIVE-OBS2 只讀了 `isLive`、`isLiveNow`、`adPlacements`，沒有讀 `playabilityStatus`。
- 所需紀錄：讀 `ytInitialPlayerResponse.playabilityStatus.status` 與 `reason`（值，不含 token）。如果是 `OK`，表示服務在頁面載入時允許播放，失敗發生在後續的串流階段。如果是 `LOGIN_REQUIRED` 或類似值，表示未登入條件直接擋下，但目前紀錄沒有這種跡象（影片仍有播放器）。

### 4. 三個條件的比對

| 條件 | 紀錄 | 結果 | 可分辨的程度 |
|---|---|---|---|
| headless（`--headless=new`） | anon 瀏覽器，全部 | 約 30 至 51 秒失敗 | 與其他條件同時變，不能單獨判定 |
| 暫時設定檔（`anon-<時間>/chrome`） | anon 瀏覽器，全部 | 同上 | 同上 |
| 未登入 | anon 瀏覽器，全部 | 同上 | 同上 |
| 已登入、桌面 Chrome、非 headless | YT-OBS，`UA2X9SfRVW0` | 約 2 分鐘，沒有失敗 | 直播不同（不是同一部的完整對照，只有同一部直播的 2 分鐘） |

- 目前的對照不能分辨 3 個條件。
- 要分辨，需要 2 組實驗，每次只改 1 個條件：
  - A：`cred_browser.py open youtube`（已登入、headless、暫時設定檔）。如果 A 能過 50 秒，未登入是主要差異。
  - B：同一個 anon 條件，但不加 headless。這需要改 `cred_browser.py` 的參數，屬於高風險第 6 項，lead 寫技術段落前不做。
- 注意：2.1 的 qa 重做只能分辨「登入」一項。如果 A 也失敗，headless 與暫時設定檔仍未排除。

## 程式碼的現況（只讀）

- `tools/cred_browser.py` 的 `launch()`（約 341 至 342 行）：`open` 的參數是 `--headless=new`、`--mute-audio`、`--user-data-dir=<暫時設定檔>`、`--remote-debugging-address=127.0.0.1`，設定檔在 close 時刪除。
- 這些參數沒有改 User-Agent，也沒有隱藏 `navigator.webdriver`。因此「headless」本身就是能服務能看見的訊號（例如 Chrome 的 headless UA 字樣），這一點需要 lead 判斷，triage 不處理。
- `omniplay` 本體用 WebKitGTK，不是這個 Chrome。Chrome 的失敗不一定重現在 omniplay。

## 無法判定的部分

- 根因未找到。現有紀錄不能指出是服務偵測自動化、串流階段的錯誤，或是 headless 的媒體解碼問題。
- 不做的事：不猜根因，不建議改 UA、不建議加隱藏自動化的參數、不建議偽造 PO token。如果服務在偵測自動化，本次只記錄結論，不嘗試繞過（決定 56）。

## 建議（交 qa 與 lead）

1. qa 做 2.1 的重做時，順便記錄第 1 至 3 項：`.ytp-error` 文字、`video.error.code`、`playabilityStatus.status` 與 `reason`、最後 5 個 `videoplayback` 的狀態碼與時間。只讀 DOM 與 CDP 網路事件，不改任何參數。
2. 如果 2.1 仍在約 50 秒失敗：下一步是 B（不加 headless）。這一步改 `tools/cred_browser.py`，屬於高風險第 6 項，lead 寫技術段落。
3. 如果 2.1 能過 50 秒：失敗與未登入有關。Y-LIVE-OBS2 的 anon 結論只能用在未登入條件，不能推到已登入的使用者。

## 交付

- 結論交 pm。issue #1224 留言。
- 本文件不含片名、帳號、token、cookie、設定檔 id 與網址。

## 增補：omniplay yt-play 未登入播 120 秒（2027-01-01）

依據：`wt/lead-build/lead-obs2-50s.md` 第 4 節第 4 點。

### 做法

- 版本：main 的 `e1bd3ed3`，用 `git archive` 展開到 `/var/tmp/omniplay-build/triage/src`，release 建置到 `/var/tmp/omniplay-build/triage/target`。main tree 的舊執行檔（12-28 建置）沒有用。
- 指令：`tools/headless.sh <建置的 omniplay> yt-play aqz-KE-bpKQ 120`。
- 環境：HOME、XDG_CONFIG_HOME、XDG_DATA_HOME 指向暫時目錄，沒有讀取 `~/.config/omniplay/`。cookie 數量 0，模式 `anon`。
- 第 1 次執行結束碼 1，原因是 `omniplay-ytbg` 沒有建置（`YouTube 元件沒有安裝`）。補上 `--features ytbg` 建置後重跑，結果如下。

### 結果

- 結束碼 0。`[yt-play] 120 s deadline: stop`，`[yt-play] engine finished via=exit`。
- 約 50 秒（log 的 `sync t=50.0s` 與 `t=55.0s`）沒有錯誤。`[youtube_play] service=youtube logged_out=1 status=OK`。
- 播放統計：`frames: shown=7155 dropped=1 (0.01%) span=119.80s avg_fps=59.72`。`cdm: nonmono=0 decode_errors=0`。
- `[youtube_media]` 的 SABR 回應有 `media` 與 `media_end` 部分，沒有錯誤碼。
- 廣告：log 沒有 `ad stage error`，也沒有 `ad_break` 的行。

### 注意

- log 中 SABR 回應都標示 `live true`。omniplay 把這部影片當作直播處理，不是一般 VOD。lead 指定「一般公開影片」，但 `aqz-KE-bpKQ` 是 qa 用的 yt-play 測試影片，這點需要 lead 確認。
- 在 `live` 的串流上，未登入 120 秒沒有失敗。這和 anon Chrome 在約 50 秒失敗的結果不一致。兩者的差異可能來自 Chrome 瀏覽器（headless、暫時設定檔、CDP），也可能來自影片本身，這次紀錄無法分開。
- 按 lead 的規則，第 4 點沒有在約 50 秒失敗，所以不另開交接單。

### 結論

- omniplay 未登入、headless 的 yt-play 在 120 秒內正常播放，沒有約 50 秒的失敗。
- 這次不能判定 Y-LIVE-OBS2 的 anon 失敗是否也會在 omniplay 的其他串流上出現。如果要判定，lead 需要指定一部一般 VOD（非 `live true`）與一部 Y-LIVE-OBS2 的直播，各播 120 秒以上。
