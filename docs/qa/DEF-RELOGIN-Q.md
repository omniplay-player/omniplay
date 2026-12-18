# qa 報告：DEF-RELOGIN-Q

- **Issue／PR：** issue #274，PR #275（合併 commit `a58946d`）
- **版本：** qa 用 `git archive a58946d` 自己 build 的 `omniplay`，sha256 開頭 `6ed25b4b92ddfb70`，30721736 bytes（和 platform 的新執行檔大小相同）。
- **日期：** 2026-12-17 04:10
- **判定：** PASS

## 測試條件

- 只用 `browse --fake`，假資料是 `a58946d` 的 `tests/fixtures/browse`。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。視窗經主 tree 的 `tools/headless.sh`。
- `NFVIEW_FAKE_AUTH_EXPIRED` 讓 1 個服務的登入過期，`L` 開重新登入畫面。
- 結束時間：stderr 每行加上收到的時間。從 `quit via=Q` 那行到程序結束的秒數。
- load（1 分鐘值）10.5。

## 結果

| 驗收 | 腳本 | 結果 |
|---|---|---|
| 1 Netflix，按 `Q` | `2:key=l;3:key=q` | `t=2.000 relogin open service=netflix`，`t=3.000 quit via=Q relogin=netflix`。結束碼 0。`quit` 行到結束 0.035 秒 |
| 1 Disney+，按 `Q` | `1:key=enter;2:key=l;3:key=q` | `t=2.000 relogin open service=disney`，`t=3.000 quit via=Q relogin=disney`。結束碼 0。`quit` 行到結束 0.030 秒 |
| 2 Netflix，`Esc` | `2:key=l;3:key=escape;5:key=q` | `t=3.000 relogin cancel service=netflix`。程式沒有結束。`t=5.000 quit via=Q`，結束碼 0 |
| 2 Disney+，`Esc` | `1:key=enter;2:key=l;3:key=escape;5:key=q` | `t=3.012 relogin cancel service=disney`。程式沒有結束。`t=5.000 quit via=Q`，結束碼 0 |
| 2 Netflix，「取消」按鈕 | `2:key=l;3:tap=618,466;5:key=q` | `t=3.040 relogin cancel service=netflix`。程式沒有結束。`t=5.000 quit via=Q`，結束碼 0 |
| 3 輸入框 | 第 2.5 秒截圖（scratchpad） | 畫面只有說明文字、指令 `omniplay login netflix` 與 2 個按鈕「重新檢查（Enter）」「取消（Esc）」。沒有會接收文字的輸入框 |
| 決定 104 第 3 項 | `Q` 的 2 個 log | `quit` 之後沒有其他行。`relogin check` 與 `login file changed` 0 行 |
| 6 `docs/usage.md` | `git diff a58946d^1 a58946d` | 加 1 段：`Q` 結束程式、沒有文字輸入欄位、停止檢查登入資料檔、log 的格式。和實測相符。`sttc_lint.mjs` 0 finding(s) |
| log | 5 個 log | `panic` 與 `error` 0 行 |

- Disney+ 的腳本先按 `Enter`：Netflix 的設定檔選單在 t=0.5 開啟（`menu first count=4`），選單開著時 `L` 不開重新登入畫面。和 platform 的說明相同。
- 驗收 4、5（單元測試、clippy、regress）：以 platform 的結果為準（`docs/test-reports/DEF-RELOGIN-Q.md`：lib 710 passed，`summary pass=16 diff=0`）。qa 沒有重跑。

## 沒有驗證的項目

- 真實服務的登入過期：要用帳號。本任務的驗收只要求 `--fake`。

## 原始資料

- qa scratchpad 的 `relogq/run.sh`、`relogq/*.log`（本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-18 00:06
- **執行環境：** `browse --fake tests/fixtures/browse`（取自 `0121c5a4`），主 tree 的 `tools/headless.sh`。每次新的暫時 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_FAKE_AUTH_EXPIRED` 讓 1 個服務的登入過期。`L` 開重新登入畫面。stderr 每行加上收到的時間（從啟動算的秒數），量 `quit via=Q` 那行到程序結束的時間。負載 load average 12～47（16 核）。
- **帳號實測，qa 另做：** 真實服務的登入過期。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 Netflix，按 `Q` | PASS | `2:key=l;3:key=q`：`t=2.000 relogin open service=netflix`，`t=3.000 quit via=Q relogin=netflix`。結束碼 0。`quit` 行（3.250）到結束（3.273）0.023 秒 |
| 1 Disney+，按 `Q` | PASS | `1:key=enter;2:key=l;3:key=q`：`t=2.000 relogin open service=disney`，`t=3.010 quit via=Q relogin=disney`。結束碼 0。`quit` 行（3.258）到結束（3.280）0.022 秒 |
| 2 Netflix，`Esc` | PASS | `2:key=l;3:key=escape;5:key=q`：`t=3.000 relogin cancel service=netflix`。程式沒有結束。`t=5.002 quit via=Q`，結束碼 0 |
| 2 Disney+，`Esc` | PASS | `1:key=enter;2:key=l;3:key=escape;5:key=q`：`t=3.016 relogin cancel service=disney`。程式沒有結束。`t=5.000 quit via=Q`，結束碼 0 |
| 2 Netflix，「取消」按鈕 | PASS | `2:key=l;3:tap=618,466;5:key=q`：`t=3.046 relogin cancel service=netflix`。程式沒有結束。`t=5.000 quit via=Q`，結束碼 0 |
| 3 輸入框 | PASS | 第 2.5 秒截圖：畫面只有「請重新登入 Netflix」、說明文字、指令 `omniplay login netflix` 與 2 個按鈕「重新檢查（Enter）」「取消（Esc）」。沒有會接收文字的輸入框 |
| 決定 104 第 3 項 | PASS | `Q` 的 2 個 log：`quit` 之後只有結束碼。5 個 log 的 `relogin check` 與 `login file changed` 都是 0 行 |
| 4 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`browse::tests::relogin_q_quits`、`browse::tests::relogin_esc_closes_screen_not_program`、`browse::tests::relogin_other_keys_stay`，都是 ok |
| 6 `docs/usage.md` | PASS | `0121c5a4` 的 4.10 節有「按 `Q` 結束程式……log 是 `[browse] t=<秒> quit via=Q relogin=<服務>`。」 |
| log | PASS | 5 次執行，結束碼都是 0。`panic` 與 `error` 0 行 |

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
