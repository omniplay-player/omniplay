# qa 報告：DEF-DSN-LOGIN

- **Issue／PR：** issue #156。第 1 段合併 commit `ad1fee5`，第 2 段（DEF-DSN-LOGIN2，PR #165）合併 commit `1cec9b8`
- **版本：** `1cec9b8`（含 2 段）。用 `git archive` 取出，在 scratchpad build 與 `cargo test`，之後刪除 target 與執行檔。不是 rc。
- **日期：** 2026-12-15，build 完成 17:14:05，檢查結束 17:14:32
- **執行環境：** 暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。qa 只跑在送請求前就停止的路徑（email 格式檢查、沒有服務名稱），沒有對 Disney+ 送請求。
- **結論：** 程式的驗收條件 PASS（triage 報告第 5 節 1、2，第 7.5 節驗收 1、2，lead 對 PR #165 的第 2～6 點）。真實帳號的密碼登入（第 5 節 3、pm 加的 D1-LOGIN 驗收 2）沒有驗證，缺陷是否解決還不能判定。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| `cargo test` | PASS | `377 passed; 0 failed; 2 ignored`（platform 記錄合併前 374）。`disney_auth` 24 個 ok，1 個 ignored（`live_register_device`，要連線）。`disney_play` 11 個 ok |
| 5-1 `check` 的新 token 用在 `login` | PASS | `check_token_replaces_the_current_token` ok |
| 5-1 `exchangeDeviceGrantForAccessToken` | PASS | `device_token_exchanges_the_grant`、`device_token_by_exchange` ok |
| 5-1 密碼前後的空白照原樣送出 | PASS | `password_sent_as_typed` ok |
| 5-1 `X-Request-ID`、`X-Request-Yp-Id` | PASS | `request_id_headers` ok |
| 5-1 `X-Disney-Identity-Operation: refreshToken` | PASS | `endpoints_from_config` 斷言 refresh 的 header 有這一項。`refresh_on_401`、`refresh_when_expired` ok |
| 5-1 診斷輸出沒有秘密值 | PASS | `debug_output_has_no_secret`、`secret_hidden_in_debug` ok |
| 5-2 現有的 D1-LOGIN 測試 | PASS | `password_login`、`code_login`、`captcha_needs_web`、`wrong_password_and_no_account`、`missing_file_is_login_expired`、`no_refresh_when_valid`、`refresh_error_is_login_expired` ok |
| 7.5 驗收 1 `operations=` | PASS | `debug_output_has_no_secret` 斷言 `check` 行的結尾是 `operations=Login,OTP`。不在允許字元內的名稱印成 `?`，沒有操作時印 `-` |
| 7.5 驗收 2、派工驗收 1 隱藏輸入 | PASS | `hidden_input_editing`：`abc123` 加 Enter，Backspace、Ctrl-U 的編輯。`hidden_input_rejects_special_keys`：`ESC [ 9 7 ; 2 u`、`中`、Tab 都拒絕，拒絕後讀掉同一行剩下的輸入。`rejected_password_sends_nothing`：3 種輸入都沒有送 `login`，輸出不含輸入內容 |
| 輸入法提示 | PASS | 程式中的字串：`輸入密碼前，請先關閉輸入法（切到英文）。`。拒絕時的訊息不含按鍵內容 |
| 錯誤的 email | PASS | `OMNIPLAY_DISNEY_DEBUG=1`，輸入 `not-an-email`：`Disney+: enter an email address`，結束碼 1。沒有診斷行，表示沒有送請求。暫時 `HOME` 中沒有登入資料檔，見下方說明 |
| 沒有服務名稱 | PASS | `omniplay login`：`usage: omniplay login <service>; services: netflix, disney`，結束碼 2 |
| 機密 | PASS | qa 的 log：`rg 'eyJ\|Bearer [A-Za-z0-9]'` 0 個檔案 |

說明：錯誤 email 那次，暫時 `HOME` 中有 4 個檔案：`mesa_shader_cache/index`、`mesa_shader_cache/marker`、`radv_builtin_shaders/index`、`radv_builtin_shaders/marker`，都在 `XDG_CACHE_HOME`。這是 TD-PSS-VULKAN 加的啟動時 Vulkan 檢查寫的 Mesa 快取。qa 用 v0.3.1-rc.1 的 `nfview nosuchcmd` 重現，得到同樣的 4 個檔案。不是登入資料，也不在 `omniplay/disney/`。D1-LOGIN（TD-PSS-VULKAN 之前）的同一個檢查是 0 個檔案。

## 沒有驗證的項目

- **真實帳號的密碼登入**（triage 第 5 節 3、7.5 驗收 3、D1-LOGIN 驗收 2）。
  - 第 1 段（`ad1fee5`）：lead 安排的實測 3 次都回 `idp.error.identity.bad-credentials`（issue #156）。
  - 第 2 段（`1cec9b8`）：lead 留言要安排使用者實測 1 次。qa 寫報告時，issue 與 backlog 都還沒有結果。
  - 決定 81：真實帳號已經可以用 `--from-browser` 登入。密碼登入仍等實測。
- 終端機的 raw mode 與還原：以 `cargo test`（假的輸入來源）與 review 為準。qa 沒有在真的終端機輸入密碼。

## 原始資料

- 記錄：scratchpad 的 `dsn.log`、`dsn/test.log`、`dsn/build.log`、`dsn/e1.err`、`dsn/e2.err`。
- 腳本：scratchpad 的 `dsn.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）。帳號實測的判定見本節末的「帳號實測」
- **日期：** 2026-12-17 00:32～00:33
- **執行環境：** 每次都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。設 `OMNIPLAY_NO_AUDIO=1`。`login` 一律在 `unshare -rn`（沒有網路）內執行。只跑送出請求前就停止的路徑。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| `cargo test`（5-1、5-2、7.5 驗收 1、2 的測試） | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 輸入法提示 | PASS | `git grep -F 526e24b -- src`：`輸入密碼前，請先關閉輸入法（切到英文）。` 1 個檔案。`已取消，沒有送出。` 1 個檔案 |
| 錯誤的 email | PASS | `OMNIPLAY_DISNEY_DEBUG=1`，輸入 `not-an-email`：`Disney+: enter an email address`，結束碼 1。`[disney debug]` 0 行，表示沒有送請求。暫時 `HOME` 有 4 個檔案，都是 `XDG_CACHE_HOME` 的 Mesa 快取，和原報告的說明相同 |
| 沒有服務名稱 | PASS | `omniplay login`：結束碼 2，`usage: omniplay login <service>; services: netflix, disney`。下一行多了 `--from-browser` 的用法（D1-LOGIN-BROWSER） |
| 機密 | PASS | 本次所有 stdout、stderr：`rg 'eyJ\|Bearer [A-Za-z0-9]'` 0 個檔案 |
| clippy、regress | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準。qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |

### 沒有重測的項目

- 真實帳號的密碼登入：要用帳號，見下節。
- 終端機的 raw mode 與還原：本次沒有終端機，以 `cargo test` 為準。

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** 未驗證

| 項目 | 判定 | 證據 |
|---|---|---|
| 真實密碼登入 | 未驗證（決定 103。`handoff/RC-v0.4.0-pm.md` 第 2 節：promote 不等） | 帳密只由使用者輸入 |
| 登入失效後重新讀取 | PASS | 見 `docs/qa/M5.md` 的帳號實測（`login reload`、`relogin ok`） |
