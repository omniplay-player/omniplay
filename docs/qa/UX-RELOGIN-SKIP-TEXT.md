# UX-RELOGIN-SKIP-TEXT 驗收（#1117，qa-p）

**qa-p：** PASS

- 版本：`omniplay 0.24.0 (50fc4b59)`
- 日期：2026-12-27
- 結論：本次有做的檢查都通過。這些檢查是程式碼核對與 `browse --fake` 啟動。**失效列的 2 種文字沒有在合併後的執行檔上實測**，這個 PASS 不含畫面驗證。
- 未執行的條件：
  - 條件 1、2 的畫面實測。叫出失效列要用 `NFVIEW_FAKE_AUTH_EXPIRED`，這個變數不在 qa-p 的允許清單，指令被擋下。
  - 條件 4 的 `cargo test`。`cargo` 不在 qa-p 的指令清單。
  - 條件 5 的 CI 本次沒有自己查。`gh pr checks 1121` 被擋下。
  - 用真實帳號登出後看失效列：未執行（要互動的 qa）。

## 建議補做

由能設 `NFVIEW_FAKE_AUTH_EXPIRED=netflix` 的 qa 看 2 個畫面。登入檔目錄是暫時的 `$XDG_CONFIG_HOME/omniplay/fake/netflix/`（PR #1121 的「給 qa」一節）。

1. 目錄是空的。預期第 1 行是「Netflix 登入已失效。背景更新失敗。」。
2. 目錄只有空的 `cookies.json.lock`。預期第 1 行是「Netflix 已登出。」。

Apple TV 沒有假目錄（本次啟動的 log 是 `services netflix,disney`），`browse --fake` 看不到 Apple TV 的失效列。

## 啟動檢查

指令：

- `tools/headless.sh ./target/release/omniplay --version`
- `tools/headless.sh env NFVIEW_UI_SCRIPT='4:shot=<work>/a.png;6:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse`

觀察：

- 版本是 `omniplay 0.24.0 (50fc4b59)`。
- log 有 `[browse] services netflix,disney`、`shot saved ... 1280x720`、`quit via=Q`。
- 截圖是 Netflix 設定檔選單。這個畫面沒有失效列，不能用來判定條件 1、2。

被擋下的指令：同一個啟動指令加 `NFVIEW_FAKE_AUTH_EXPIRED=netflix`。訊息是「env 只能設清單裡的測試變數，每個 1 次」。

## 條件 1：登出後第 1 行是「<服務> 已登出。」

結果：程式碼核對通過。畫面未執行。

- `src/browse_relogin.rs:81-90`：登出時第 1 行是服務名稱加「已登出。」，不含「背景更新失敗」。第 2 行固定是「要再登入一次，才能看訂閱與推薦。」。
- `src/browse_relogin.rs:95-99`：登出的判斷是 Netflix 或 Apple TV、登入資料檔不在、`.lock` 檔在。只查檔案在不在。
- `src/browse.rs:10934-10959`：失效列用 `expired_lines` 的 2 行文字。按鈕是 `BAR_RELOGIN`（「重新登入」）與 `BAR_LATER`（「稍後」）。
- `src/browse_accounts.rs:282-293`：Netflix 與 Apple TV 登出時取得 lock，再刪除 `cookies.json`。lock 檔不刪。
- `src/netflix.rs:150-156`、`316-328`：登入資料檔不在時，Netflix 的背景更新跳過。
- `src/appletv_login.rs:104-118`、`284-286`：登入資料檔在更新中消失時，Apple TV 的背景更新跳過。`src/appletv_login.rs:276`：更新開始前檔案就不在時，回報 `no login data`，不印 `refresh skipped: logged out`。失效列的判斷只看檔案，文字不受這行 log 影響。

PR #1121 內文記錄作者用 debug build 看過 Netflix 的 2 張截圖。那是合併前的紀錄，本次沒有重做。

## 條件 2：背景更新真的失敗時文字照舊

結果：程式碼核對通過。畫面未執行。

- `src/browse_relogin.rs:88`：沒有登出時是「登入已失效。背景更新失敗。」。
- 登入資料檔還在時，`logged_out` 回傳 false（`src/browse_relogin.rs:98`）。

## 條件 3：範圍是 Netflix 與 Apple TV

結果：程式碼核對通過。

- `src/browse_relogin.rs:98`：只有 `Netflix` 與 `AppleTv` 會判斷為登出。Disney+ 的文字不變。
- `src/browse_relogin.rs:103-105`：`has_background_refresh` 不含 YouTube，YouTube 不用這一列。

## 條件 4：`cargo test`

結果：測試存在，本次未執行。

- `logged_out_bar_netflix`（`src/browse_relogin.rs:318`）：比對「Netflix 已登出。」與失敗文字的完整字串。
- `logged_out_bar_appletv`（`src/browse_relogin.rs:324`）：比對「Apple TV 已登出。」與失敗文字的完整字串。
- `logged_out_bar_not_disney`（`src/browse_relogin.rs:331`）：Disney+ 的文字不變。
- 背景更新失敗的情況：`failed_update_shows_the_expired_login`（`src/appletv_catalog/tests.rs:610`）比對「Apple TV 登入已失效。背景更新失敗。」。

## 條件 5：不用品牌配色，PR 的 CI 通過

結果：配色的程式碼核對通過。CI 引用 issue 留言。

- `src/theme.rs:250`、`252`：失效列的底色是 `Color32::from_gray(48)`，邊框是 `Color32::from_gray(96)`。
- PR #1121 狀態是 `MERGED`。
- #1117 的審查派工留言記錄：`arch pass 2m38s，linux pass 17m5s，regress-index pass 1m43s，windows pass 9m57s`。本次沒有自己查 CI。
