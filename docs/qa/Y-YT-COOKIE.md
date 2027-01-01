# Y-YT-COOKIE：登入已失效的提示要看得到（REQ-YT-250）

- issue：#1229。PR：#1230，merge a50f52c6。需求：`docs/requirements/multi-service.md` REQ-YT-250。
- 日期：2027-01-02。
- build：main a50f52c6，`tools/headless.sh` 的 `omniplay browse`（沒有 `--fake`，真實的 YouTube 首頁）。輸出在 `/var/tmp/omniplay-build/qa/main-a50f52c6/`。
- 環境：暫時的 HOME、XDG_CONFIG_HOME、XDG_DATA_HOME、XDG_CACHE_HOME。假的 cookie 檔 `omniplay/youtube/cookies`（權限 0600，內容只有假的名稱與假的值，`SAPISID` 與 `SID`）。真實的登入資料不碰。
- 顯示：私有的 headless 顯示 `qa1229`，用完已停止（`--stop`）。截圖只放在 scratchpad，不進 repo。
- 不起 qa-p（API 額度不足）。不用租約（YouTube 不需要）。

## 結果

| 案例 | 首頁卡片 | 提示（最上方，文字與按鈕） | log 的關鍵行 | 判定 |
|---|---|---|---|---|
| (b) 0 張 | 0 張 | 有，「登入已失效，可以重新登入」與「重新登入」 | `youtube logged_out=1`，`relogin refresh failed`，`youtube mode=anon`，`reply page=home cards=0` | 通過 |
| (a) 有卡片 | 未重現 | — | — | 由 cargo test 覆蓋，見下 |

### (b) 0 張

- 步驟：
  1. 開 browse。
  2. 點 YouTube 分頁（bar 的 `YouTube`，座標 630,40）。
  3. 等背景更新。
- 首頁第 1 次回覆：`loggedOut`，0 張（約 3.2 秒）。背景更新啟動 1 次。
- 背景更新在約 34.5 秒失敗（`relogin refresh failed`），標為失效，模式改為 `anon`。
- 首頁重新要目前分區（約 35.3 秒，REQ-YT-250 (g)），回覆 0 張。
- 截圖（約 50 秒）：最上方一條提示，「登入已失效，可以重新登入」與右側「重新登入」按鈕。導覽與搜尋欄都沒有蓋住提示（REQ-YT-250 (c)）。

### (a) 有卡片：由 cargo test 覆蓋（lead 2027-01-02，#1229）

- 這個案例不再用 qa 實測。lead 決定改由測試與程式的畫法覆蓋。
- 狀態：`src/browse_youtube.rs` 的 `logged_out_refresh_failed_shows_notice_with_cards`（約第 4931 行）檢查「首頁有卡片」與 `login_notice` 同時成立，背景更新只做 1 次。這個測試在 main 的 CI 已通過。
- 畫法：畫提示的分支只看 `login_notice`，不看卡片數。提示畫在內容區最上方，高度 `NOTICE_H`（40，約第 56 行），卡片畫在提示下方。所以有卡片與 0 張走同一段畫法，(b) 的截圖已確認這段畫法畫得出來。
- 未在產品程式加測試用的開關（例如用環境變數強制 `login_notice`）。
- 之後遇到真實的登入失效且首頁有卡片時，順便截 1 張圖寫進本文件。這張圖不擋 Done。

## 其他觀察

- 背景更新會開 1 個臨時瀏覽器（`[login] youtube step=open ok=true`），在暫時的 HOME 下、headless 顯示上。它等待登入約 30 秒後失敗。沒有碰真實的設定檔。
- log 中沒有 cookie 的值，只有名稱與數量。
- 未做：REQ-YT-250 (d)（文字與配色）與 (e)、(f)（按「重新登入」的流程）。(f) 沒有按，以免啟動真實的登入流程。

## 限制

- 只跑 1 次每個案例 (b)。案例 (a) 由 cargo test 覆蓋，未做實測。
- (d)、(e)、(f) 沒有實測，由 pm 判斷是否另外驗收。
- 假的 cookie 送到真實的 YouTube，YouTube 回 `loggedOut`。這是 REQ-YT-250 的測試前提。
