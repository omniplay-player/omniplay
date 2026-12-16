# qa 報告：D1-LOGIN

- **Issue／PR：** issue #139，PR #152（合併 commit `9be20de`）
- **版本：** `9be20de`，用 `git archive` 取出，在 scratchpad build（11:06）與 `cargo test`，之後刪除 target。不是 rc。
- **日期：** 2026-12-15 10:40～12:13
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。沒有執行真實帳號的 `omniplay login disney`。qa 沒有對 Disney+ 送任何請求。
- **結論：** PASS（issue #139 的驗收 1、3～5，REQ-DSN-030、031、REQ-MSV-060、061、064 的 `cargo test` 與程式碼檢查部分）。真實帳號的登入沒有驗證：DEF-DSN-LOGIN（issue #156）修正後另做。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| REQ-DSN-030 密碼與驗證碼流程 | PASS | `cargo test`：`password_login`、`code_login` ok。2 個測試都檢查登入資料檔 0600、目錄 0700 |
| REQ-DSN-030 權限的空窗 | PASS | 程式碼：`save_tokens` 用 `OpenOptions::mode(0o600)` 與 `create_new` 建立暫存檔，寫入後再 `rename`。目錄用 `DirBuilder::mode(0o700)` 建立 |
| REQ-DSN-030 密碼不從參數或環境變數讀 | PASS | `disney_auth.rs` 與 `login.rs` 沒有 `env::var`。命令列參數只用來選服務。密碼與驗證碼經 `rpassword` 讀取 |
| REQ-DSN-031 token 更新 | PASS | `refresh_when_expired`、`no_refresh_when_valid`、`refresh_on_401`、`refresh_error_is_login_expired`、`missing_file_is_login_expired` ok |
| CAPTCHA（lead 決定 5） | PASS | `captcha_needs_web` ok：錯誤訊息是 1 行「需要在網頁版登入」，不寫登入資料檔 |
| REQ-MSV-064 身分 | PASS | `requests_declare_linux_chrome`、`config_url_is_linux_chrome` ok。`rg -n -i 'android|shield|com.disney.disneyplus' src`：Disney+ 的程式中只有 3 行，都是這個測試的註解與斷言。另 1 行在 `src/msl.rs`（Netflix）|
| 驗收 1、REQ-MSV-061 機密 | PASS | `secret_hidden_in_debug` ok（`Debug` 與 `Display` 印 `<redacted>`）。qa 的所有 log、stdout、stderr：`rg 'eyJ\|Bearer [A-Za-z0-9]'` 0 筆 |
| 驗收 3 用法 | PASS | `omniplay login`：結束碼 2，stderr `usage: omniplay login <service>; services: netflix, disney`。`omniplay login bogus`：結束碼 2，多 1 行 `unknown service: bogus` |
| email 不正確 | PASS | `login disney` 輸入 `not-an-email`，或 stdin 是空的：結束碼 1，stderr `Disney+: enter an email address`。暫時 `HOME` 內沒有檔案。程式先檢查 email，再送請求 |
| 驗收 4 `cargo test` | PASS | `334 passed; 0 failed; 2 ignored`（合併前 319 passed）。`disney_auth` 15 個 ok，`live_register_device` ignored。clippy 依 platform 的結果：exit 0 |
| 驗收 5 寫死的金鑰 | PASS | `disney_auth.rs` 中 40 字元以上的英數字串只有分隔線與 1 個路徑。32 字元以上的十六進位字串 0 筆。API 金鑰在執行時從網頁讀取（`parse_web_client`） |
| 相依套件 | PASS | `Cargo.toml` 與 `Cargo.lock` 沒有改動 |
| `docs/usage.md` | PASS | `sttc_lint.mjs`：`0 finding(s)`。有 `login disney` 的步驟、檔案位置與錯誤訊息表 |

## 沒有驗證的項目

- 真實帳號的登入（REQ-DSN-030 選做）。使用者用 `9be20de` 登入 3 次，都回 `wrong email or password`，lead 登錄 DEF-DSN-LOGIN（issue #156）。修正後由 lead 安排，qa 接著播放 1 部片。
- 驗收 2 匿名 `registerDevice`：swe 的 PR 有結果。qa 沒有送。

## 發現

- `omniplay --help` 的 `login` 行仍寫 `login <service>  log in (services: netflix)`（`src/bin/omniplay/commands/mod.rs:23`）。和 platform 的發現相同。lead 已併進 D1-PLAY 的 Scope。

## 原始資料

- 記錄：scratchpad 的 `dl.log`、`dl/test-login.log`、`dl/l*.err`、`dl/l*.out`。
- 程式碼：scratchpad 的 `dl/disney_auth.rs`、`dl/login.rs`、`dl/usage.md`（`git show 9be20de:<路徑>`）。
- 腳本：scratchpad 的 `dl.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:32～00:33
- **執行環境：** 每次都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。設 `OMNIPLAY_NO_AUDIO=1`。`login` 一律在 `unshare -rn`（沒有網路）內執行，所以沒有請求送到服務。程式碼檢查用 `git grep 526e24b`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-DSN-030、031、CAPTCHA、REQ-MSV-064、061 的單元測試 | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| REQ-DSN-030 權限 | PASS | `src/disney_auth.rs` 有 `0o600` 或 `0o700` 的行 9 行 |
| REQ-DSN-030 密碼不從參數或環境變數讀 | PASS | `disney_auth.rs` 與 `login.rs` 的 `env::var` 只有 1 行（`disney_auth.rs:452`），讀的是 `OMNIPLAY_DISNEY_DEBUG`（DEF-DSN-LOGIN 加的診斷開關），不是密碼。`Cargo.toml` 有 `rpassword` |
| REQ-MSV-064 身分 | PASS | `rg -i 'android\|shield\|com.disney.disneyplus'`：Disney+ 的程式中 5 行，都是測試的註解與斷言。另 1 行在 `src/msl.rs`（Netflix） |
| 驗收 3 用法 | PASS | `omniplay login`：結束碼 2，stderr `usage: omniplay login <service>; services: netflix, disney`，下一行是 `--from-browser` 的用法。`omniplay login bogus`：結束碼 2，多 1 行 `unknown service: bogus` |
| email 不正確 | PASS | 輸入 `not-an-email`，或 stdin 是空的：結束碼 1，stderr `Disney+: enter an email address`。暫時 `HOME` 只有 `XDG_CACHE_HOME` 的 4 個 Mesa 快取檔，和 DEF-DSN-LOGIN 報告說明的相同。沒有登入資料檔 |
| 驗收 5 寫死的金鑰 | PASS | `disney_auth.rs` 中 32 字元以上的十六進位字串 0 筆 |
| `docs/usage.md` | PASS | `526e24b` 的 `sttc_lint.mjs`：`0 finding(s)`。和 `9be20de` 比，整個檔差 718 行，2.1 節差 78 行。差異是之後的任務（DEF-DSN-LOGIN、D1-LOGIN-BROWSER、D1-LOGIN-IDENTITY 等）加的段落 |
| 機密 | PASS | 本次所有 stdout、stderr：`rg 'eyJ\|Bearer [A-Za-z0-9]'` 0 個檔案 |

### 沒有重測的項目

- 真實帳號的登入（REQ-DSN-030 選做）：要用帳號。原報告也沒有驗證。本任務不在 qa 的帳號清單，由 qa-2 轉給 qa 判斷。
- 驗收 2 匿名 `registerDevice`：要對服務送請求。原報告也沒有送。

### 原始資料

- 記錄：qa-2 scratchpad 的 `B1/login.txt`、`B1/login/l*.err`、`B1/docs.txt`。
- 腳本：`B1/login.sh`、`B1/docs.sh`。

### 帳號實測（qa）

- Disney+ 真實登入：未驗證（決定 103，`handoff/RC-v0.4.0-pm.md` 第 2 節，promote 不等）。帳密只由使用者輸入。
- 現有的登入狀態：第 2 段的 Disney+ 播放 5 次都取得 license。
