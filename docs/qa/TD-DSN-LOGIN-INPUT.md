# qa 報告：TD-DSN-LOGIN-INPUT

- **Issue：** #248
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:37（只讀檢查，沒有執行 omniplay）
- **執行環境：** 沒有執行 omniplay，沒有輸入任何帳密或 token。只讀 rc 的 `cargo test` log 與 `git show 0121c5a4:src/disney_auth.rs`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 拒絕的輸入不送請求，接受的輸入送 `abc.DEF_1-2` | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`disney_auth::tests::clean_refresh_token_quotes_and_chars ... ok`。測試的輸入：`''`、`' '`、`"''"`、`'abc def'`、`abc"def`、`{x}`、`x{y}`、含 Tab、含中文、含 ESC，每個都檢查假 `Http` 的 `http.seen` 是空的 |
| 2 錯誤訊息不含輸入的字元 | PASS | 同 1 個測試：訊息不含 `'`、`"`、`{`、`}`、Tab、`測`、`試`、ESC、`abc`、`def` |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

- 沒有用執行檔重做：BRIEF 規則 4 不准執行 `omniplay login`。輸入在讀到 token 後才檢查，用 EOF 也測不到檢查本身，所以只引用單元測試。

### 帳號實測，qa 另做

- 真的 refresh token 的字元集（PR #251 寫明是推定）：要 Disney+ 帳號，在網頁版取得 refresh token，執行 `omniplay login disney --from-browser`，確認程式接受貼上的 token。要向 lead 申請登入。

### 帳號實測的結果（2026-12-18）

- 真的 refresh token 的字元集（`login disney --from-browser`）：**未驗證**。
  - 原因：要用使用者的瀏覽器登入。使用者有空時另外安排。
  - 依據：lead 的決定與 pm 的判定（2026-12-18）。不擋 promote。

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
