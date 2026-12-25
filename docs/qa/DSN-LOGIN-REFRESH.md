# qa 報告：DSN-LOGIN-REFRESH

- **Issue：** #828（PR #842，head `c5c65579`）
- **合併 commit：** `00617be5`
- **執行檔：** base `196af9d1`（合併前的 main）與 new `00617be5`，用 `git archive` 取出後 release build。
- **日期：** 2026-12-25
- **判定：** PASS。背景更新失敗後，Disney+ 的失效列改成 2 行文字，加「重新登入」「稍後」2 個按鈕，和 Netflix 相同。「稍後」只關掉 Disney+ 的列。

## 方式

- 照 lead 的審查重點（r842）的 qa 實測：只用 `browse --fake tests/fixtures/browse` 與假的登入狀態（`NFVIEW_FAKE_AUTH_EXPIRED`）。不用真的 Disney+ 帳號，不在真實帳號上製造失效。
- 每次執行用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
- 視窗用主 tree 的 `tools/headless.sh`，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。
- 截圖只在本機檢查，沒有放進 repo。
- 假資料模式的 Disney+ 不經過 `DisneyLazy`，所以不會啟動背景更新與無視窗的瀏覽器。畫面上的列是「背景更新失敗後」的狀態。背景更新本身（驗收 1～4）由 CI 的單元測試確認。

## 結果

| 項目 | 步驟 | base `196af9d1` | new `00617be5` |
|---|---|---|---|
| Disney+ 的失效列 | `NFVIEW_FAKE_AUTH_EXPIRED=netflix,disney`，第 3 秒截圖 | 1 行「登入已失效　請重新登入 Disney+」，按鈕「重新登入（L）」（寬 144） | 2 行：「Disney+ 登入已失效。背景更新失敗。」「要再登入一次，才能看訂閱與推薦。」按鈕「重新登入」（寬 100）與「稍後」 |
| Netflix 的失效列 | 同上 | 2 行加 2 個按鈕 | 和 base 相同 |
| 版面 log | 同上 | `disney@48,220,1184,44,btn=1072,226,144,32` | `disney@48,220,1184,44,btn=1024,226,100,32`，和 Netflix 的按鈕位置相同 |
| 「稍後」 | 第 3 秒點 Disney+ 的「稍後」（1176,242） | － | PASS。Disney+ 的列消失，Netflix 的列還在。log 的 `layout expired` 只剩 `netflix@…`。之後到結束都沒有再出現 Disney+ 的列 |
| 「稍後」之後按 `L` | 第 6 秒按 `L` | － | 開 Netflix 的重新登入畫面（`relogin open service=netflix`），是剩下的第 1 個失效服務。`Esc` 後 `relogin cancel` |
| 「重新登入」 | 第 3 秒點 Disney+ 的「重新登入」（1074,242） | － | PASS。34 ms 內 `relogin open service=disney id=- from=Home`。`Esc` 後 `relogin cancel service=disney` |
| 配色 | 截圖 | 底色 `303030`、框線 `606060` | 相同，只用灰階 |
| 結束 | `Q` | 結束碼 0 | 6 次執行，結束碼都是 0，log 沒有 `panic` |

## 單元測試（CI）

PR #842 的 CI：arch、linux、windows、regress-index 都 pass（run 51784398757）。本任務新增的測試：

- `disney_login_browser.rs`：
  - `refresh_with_code_updates_the_tokens`：拿到 code 時換新 token。對應驗收 1。
  - `refresh_without_code_fails`：沒有 code 時失敗，顯示失效列。對應驗收 2。
  - `refresh_runs_once_until_reset`：同一次執行只試 1 次，重設後可以再試。對應驗收 2、3。
- `commands/browse.rs`：`expired_request_goes_out_again`：catalog 建好後才失效時，重建 catalog，再送 1 次原本的請求（r842 第 2 點）。
- `browse_relogin.rs`：Disney+ 的列文字是 `expired_lines(Disney)`（r842 第 1 點）。
- log 只有 `step=code`、`step=token` 與 `ok`。測試確認沒有 code 與 token（驗收 4）。

## 其他觀察（不屬於本任務）

- 只有 Disney+ 失效、Netflix 正常時，選設定檔後 Netflix 的列排在前面，第 1 個畫面看不到 Disney+ 的列。版面 log 在 t=0.03 秒有 `disney@48,318,…`。這和 `docs/qa/UX-RELOGIN-VISIBLE.md` 記錄的問題相同，本任務沒有改變它。
