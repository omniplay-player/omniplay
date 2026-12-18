# qa 報告：TD-MSV-LAZY

- **Issue：** #256
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（有登入資料時加回 Netflix 的第 1 次連線是帳號實測，另記）
- **日期：** 2026-12-17（單元測試），2026-12-18 00:10（驗收 2）
- **執行環境：** 驗收 1、4 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）。驗收 2 照 `docs/test-reports/TD-MSV-LAZY.md` 檢查程序第 4 項執行 rc 執行檔：
  - 每次新的暫時 `HOME` 與 4 個 `XDG_*`，裡面沒有登入資料，所以不會送服務的請求。
  - `services.json` 是 `{"netflix":{"enabled":false},"disney":{"enabled":false}}`。
  - 主 tree 的 `tools/headless.sh` 加 `strace -f -e trace=connect`，計算 `AF_INET` 的 connect。`OMNIPLAY_NO_AUDIO=1`。
- **帳號實測，qa 另做：** 有登入資料時，加回 Netflix 後的第 1 次連線。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1：停用時不呼叫 `connect`，加回後呼叫 1 次 | PASS | 引用 rc 的 `cargo test`：`commands::browse::tests::netflix_removed_no_connect_until_used ... ok`、`commands::browse::tests::netflix_first_use_network_failure_retries ... ok`、`commands::browse::tests::netflix_enabled_connects_at_start ... ok` |
| 4：`cargo test` 全過 | PASS | 同一個 log：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `test result: ok. 24 passed; 0 failed` |
| 2：Netflix 停用 | PASS | `3:key=q`：結束碼 0。`service=netflix removed: not started`，`services enabled=- removed=netflix`。`AF_INET` connect 0 次（只有 7 次 `AF_UNIX`）。`panic` 0 行 |
| 2：加回 Netflix | PASS | `2:key=a;3:key=enter;6:key=escape;7:key=q`：結束碼 0。`t=2.009 services add open count=1`，`service=netflix first use: start`，`reload failed not_logged_in=true`，`t=3.084 relogin open service=netflix`。`AF_INET` connect 0 次。`services.json` 的 netflix 變成 `"enabled": true`。`panic` 0 行 |

### 帳號實測的結果（2026-12-18）

- 有登入資料時，加回 Netflix 後的第 1 次連線：**未驗證**。
  - 原因：要在真實的 `services.json` 先停用 Netflix 再加回，會改使用者的設定。
  - 依據：lead 同意 qa 的提案（2026-12-18），不改真實設定。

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
