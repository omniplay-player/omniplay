# qa 報告：DEF-DSN-PROGRESS

- **Issue／PR：** issue #227，PR #231（合併 commit `bbe4daf`）
- **版本：** qa 用 `git archive 62ad90a` 自己 build 的 `omniplay`（含 `bbe4daf`）。sha256 開頭 `776cd3c23a4a6967`。`bbe4daf` 之後只多 DEF-DSN-MULTIMOOF，不改進度回報。
- **日期：** 2026-12-16（18:54～19:12）
- **判定：** PASS（不用帳號的範圍）。真實帳號的進度回報還沒做，等 DSN-ACCT-1 的播放。

## 測試條件

- 只用 `--fake` 與假的 HTTP 回應（`cargo test`）。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令都加主 tree 的 `tools/headless.sh`。

## 結果

| 驗收 | 操作 | 結果 |
|---|---|---|
| 3：`cargo test` | `cargo test --release --locked` | exit 0。lib 564 passed、4 ignored、0 failed。`omniplay` 執行檔 19 passed |
| 1：進度回報的測試 | 同上 | `progress_url_condition_is_fresh`、`progress_url_without_condition_unchanged`、`progress_http_errors_log_only`、`progress_network_error_kind_only`、`progress_repeated_failures_thinned`、`progress_failures_do_not_stop_reports`、`progress_start_pause_heartbeat_end_same_id`、`progress_without_start_sends_nothing` 都是 ok |
| `--fake` 的 Disney+ 播放 | 選片畫面選 Disney+ 的片子播放，再按 `Esc`，base（`c77e354`）與新版 | 2 版都 exit 0，`license released` 1 次，「已停止播放」0 行。新版和 base 只差 M6 的 1 行、DEF-DSN-MULTIMOOF 的 4 行 `moofs=` 與數字 |
| 2：REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋 2 個 log | 0 筆 |

## 說明

- `--fake` 不送進度回報，log 沒有 `[disney] progress` 的行。log 中的 `progress` 是選片畫面「繼續觀看」的進度條，和本任務無關。HTTP 400、401、503 與網路錯誤的處理，只能用 `cargo test` 驗證。

## 沒有驗證的項目

- 真實帳號的進度回報：伺服器仍可能回 400。要確認 log 寫 `not sent (HTTP 400); playback continues`，播放不停止，沒有「已停止播放」。lead 決定併進 DSN-ACCT-1 的 REQ-MSV-021（Disney+ 播 5 分鐘）與 DSN-SYNC-1 第 2、3 次，結果補進本報告。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-DSN-PROGRESS.md`）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍），帳號實測待 qa
- **日期：** 2026-12-17 00:37～00:38
- **執行環境：** 暫時的 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。`services.json` 預先選好設定檔（和 qa 相同）。開視窗的指令加主 tree 的 `tools/headless.sh`。fixture 取自 `526e24b`。load 29.87。沒有送 Netflix 或 Disney+ 的請求。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 進度回報的測試、3 `cargo test` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| `--fake` 的 Disney+ 播放，再按 `Esc` | PASS | 結束碼 0。160 行（qa 的 `62ad90a` 也是 160 行）。`license released` 1 次，「已停止播放」0 行，`[disney] progress` 0 行。去掉數字後和 qa 的 log 比較：只差 fixture 的路徑 1 行 |
| 2 REQ-MSV-061 | PASS | 本次的 log 搜尋 `eyJ`、`Bearer <字>`、`hmac=`、`psid=`、`aid=`、`did=`：0 個檔 |
| clippy、regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |

### 沒有重測的項目

- 真實帳號的進度回報（HTTP 400 時播放不停止）：要 Disney+ 帳號與租約。

### 帳號實測

**[待 qa 帳號實測]**
