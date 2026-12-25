# UX-ACCOUNT-HUB：帳號中心

需求：REQ-MSV-086、087（`docs/requirements/multi-service.md` 第 14 節）。決定：lead 決定 208。示意稿：`docs/design/UX-MOCKUP-LOGIN.html` 方式 5。程式：`src/browse_accounts.rs`，入口在 `src/browse_settings.rs`。

## 1. 範圍

- 設定畫面加「帳號中心」按鈕（鍵 `A`）。按下後開帳號中心全螢幕畫面。
- 帳號中心每個服務 1 列：Netflix、Disney+、YouTube。Windows 版沒有 YouTube 那 1 列。
- 登入與重新登入接現有的登入入口（重新登入畫面）。NF-LOGIN-BROWSER、Y-LOGIN-BROWSER、DSN-LOGIN-PROFILE 合併後入口不變。
- 登出：確認畫面，刪除這個服務的登入資料與 `browser/` 目錄。
- 設定畫面原有的「只有 1 個服務，沒有可設定的項目。」那行刪除。帳號中心按鈕永遠在，設定畫面不會空。

## 2. 狀態

| 狀態 | 條件 | 狀態文字 | 按鈕 |
|---|---|---|---|
| 未登入 | 服務的登入資料檔不存在 | 未登入 | 登入 |
| 已登入 | 登入資料檔存在，瀏覽視窗沒有標示失效 | 已登入 | 登出 |
| 登入已失效 | 登入資料檔存在，瀏覽視窗標示這個服務的登入失效 | 登入已失效 | 重新登入 |

- 登入資料檔：Netflix `cookies.json`，Disney+ `login.json`，YouTube `cookies`。只讀 `metadata`，不開檔、不印內容。
- 上次確認：登入資料檔的修改時間，格式 `YYYY-MM-DD HH:MM`（本機時區）。沒有檔時顯示「—」。
- 到期：知道時顯示日期，已過顯示「已過」，不知道顯示「到期時間不明」。目前 3 個服務都不知道（登入任務之後填 `rows_with`）。

## 3. 版面（全螢幕，背景 `theme::services::BG`，只用中性灰階）

| 元素 | 位置與尺寸 |
|---|---|
| 標題「帳號中心」 | 視窗高度 16% 處，字級 30 |
| 欄標題 | 標題下 64 點，字級 16，灰字：服務、狀態、上次確認、到期 |
| 列 | 寬 820，高 64，列距 8，置中，底色灰 30 |
| 列內欄位 | 服務名稱 x+16（字級 18）、狀態 x+186（18）、上次確認 x+346（16）、到期 x+556（16） |
| 按鈕 | 130 x 40，列右緣內縮 16 |
| 「返回（Esc）」 | 最後一列下 16 點，160 x 44 |
| 按鍵提示 | 返回按鈕下 36 點，字級 16 |

「登入已失效」用琥珀色 `(232, 184, 96)`，其他狀態用白或灰。這是狀態色，不是服務色。服務名稱只用純文字。

截圖：`docs/design/UX-ACCOUNT-HUB/states-in-out.png`（已登入、未登入）、`states-expired.png`（已登入、登入已失效、未登入）。

## 4. 登出確認畫面

- 標題「登出 <服務>」（字級 30）。
- 內文 2 行：「會刪除這個服務的登入狀態與專用設定檔目錄。」「刪除後要重新登入才能播放。」（字級 18）。
- 2 個按鈕，各 240 x 48，間距 16，並排置中：「登出並刪除設定檔」「取消」。焦點預設在「取消」。
- 按「登出並刪除設定檔」：畫面顯示「登出中⋯⋯」，登出在另一條執行緒跑。
- 成功：回到列表，列重新讀檔，狀態是「未登入」。
- 失敗：標題「登出 <服務> 失敗」，下面 1 行原因，按鈕「返回（Esc）」。

截圖：`confirm.png`、`failed.png`。

## 5. 登出的規則（REQ-MSV-087）

1. 只刪這個服務的登入資料檔與 `browser/` 目錄。其他服務的檔不動。
2. 先看 `browser/` 的鎖檔（Linux `SingletonLock`，Windows `lockfile`，`login_browser::is_locked`）。
3. 有鎖檔：對鎖檔寫的 pid 送 SIGTERM。送出前要符合 2 個條件：鎖檔的主機名是本機，`/proc/<pid>/cmdline` 有且只有 1 個參數等於 `--user-data-dir=<這個設定檔的絕對路徑>`。不符合或讀不到就不送（鎖檔可能是當掉的瀏覽器留下的，pid 已被別的程式用）。每 50 ms 查 1 次鎖檔。
4. 5 s 內鎖檔沒有消失：登出失敗，不刪任何檔，畫面寫原因。Windows 版目前不送關閉訊號，會在 5 s 後失敗並顯示原因。
5. 沒有鎖檔：不關任何程序。
6. 登入資料檔或 `browser/` 不是絕對路徑（`XDG_CONFIG_HOME` 是相對路徑）時，登出失敗，不刪任何檔。
7. 登出成功後呼叫這個服務的 `reload`（Netflix、Disney+），讓選片畫面丟掉記憶體中的登入。YouTube 每次請求都讀 cookie 檔，沒有檔就是未登入。
8. 刪除失敗時顯示原因，不寫路徑與內容。

log（不含路徑與內容）：`[accounts] login service=<id>`、`[accounts] logout start service=<id>`、`[accounts] logout end service=<id> ok=<true|false>`。

## 6. 鍵盤與滑鼠

| 畫面 | 鍵 |
|---|---|
| 列表 | `↑` `↓` 移焦點，`Enter` 按焦點列的按鈕，`Esc` 回設定畫面，`Q` 結束 |
| 確認 | `←` `→` 移焦點，`Enter` 確定，`Esc` 取消（回列表） |
| 登出中 | 不收鍵（`Q` 除外） |
| 失敗 | `Enter` 或 `Esc` 回列表 |

滑鼠：點按鈕等於移焦點後按 `Enter`。

## 7. 測試

- `cargo test --lib browse_accounts`：暫時目錄，3 種假的登入狀態；登出只刪 Netflix；鎖檔存在時登出失敗；按鍵流程。
- 無頭畫面：暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`，`NFVIEW_FAKE_AUTH_EXPIRED=disney` 讓 Disney+ 顯示失效。
  `tools/headless.sh ./target/debug/omniplay browse --fake tests/fixtures/browse`，腳本 `NFVIEW_UI_SCRIPT="5:key=P;7:key=S;9:key=A;11:shot=<檔>.png"`。
