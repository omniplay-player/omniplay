# qa 報告：D1-LOGIN-BROWSER（`omniplay login disney --from-browser`）

- **Issue／PR：** #166（PR #171，合併 commit `34f23e6`）
- **版本：** qa 用 `git archive 34f23e6` 自己 build 的 `omniplay`。
- **日期：** 2026-12-16（執行時間 14:37:17～14:58:22）
- **判定：** PASS（不用帳號的範圍）。真實帳號的換新沒有驗證。

## 測試條件

- 沒有貼上任何 token。沒有開瀏覽器。沒有碰真實的 `~/.config/omniplay/`。
- 每組測試用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_CACHE_HOME`、`XDG_DATA_HOME`。
- 輸入經 stdin 傳入，用 `setsid` 執行，沒有控制終端機。
- 計畫只跑送出請求前就停止的輸入。第 5 組（`''`）例外，見「說明」。

## 結果

| 項目 | 操作 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0 |
| `cargo test` | `cargo test --release --locked` | exit 0。lib 401 passed、2 ignored、0 failed。`omniplay` 執行檔 12 passed。和 platform 的數字相同 |
| 空白輸入 | 輸入空字串 | exit 1。提示 `Refresh token:`。訊息「沒有輸入 refresh token，沒有送出。」 |
| 只有空白 | 輸入 3 個空白 | exit 1。訊息和空白輸入相同 |
| `{` 開頭 | 輸入 1 段 JSON | exit 1。訊息「只貼 refreshToken 的值，不要貼整個 JSON。沒有送出。」 |
| 成對的 `"` | 輸入 `""` | exit 1。去掉引號後是空的，訊息「沒有輸入 refresh token，沒有送出。」 |
| 單引號 | 輸入 `''` | exit 1。程式把它當成 token 送出換新。訊息「換新 token 失敗，登入資料沒有改變」，原因 `graph.local.parsing-error` |
| 登入資料檔 | 每組結束後數暫時 `HOME` 的檔案 | 5 組都是 4 個檔案，第 5 組沒有多出登入資料檔 |
| stdout | 5 組的 `.out` | 都是 0 bytes。token 的提示與訊息都在 stderr |
| 不明選項 | `login disney --bogus` | exit 2。`unknown option: --bogus`，再印用法 |
| `login --help` | `omniplay login --help` | exit 0。列出 `omniplay login disney --from-browser  paste the web refreshToken value` |
| `--help` | `omniplay --help` | `login <service> [--from-browser]` 這 1 行有 `--from-browser` |
| REQ-DSN-033 | `rg -c -- --from-browser docs/usage.md`（`34f23e6`） | 6 行。sttc lint `0 finding(s)` |
| REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式（token 格式、CDN 簽章參數）搜尋本次所有輸出 | 2 個搜尋都是 0 筆 |

`cargo test` 中和本任務有關的測試都通過：

- `disney_auth`：`from_browser_saves_the_account_token`、`from_browser_refresh_error_keeps_the_file`、`from_browser_device_token_is_not_saved`、`from_browser_input_cleaning`、`no_echo_control_reads_nothing`、`cancel_is_an_error_not_an_exit`。
- `commands::login`：`cancel_exits_130`、`usage_lists_from_browser`。
- D1-LOGIN 與 DEF-DSN-LOGIN 的既有測試（`password_login`、`rejected_password_sends_nothing`、`wrong_password_and_no_account` 等）都是 `ok`。`live_register_device` 是 ignored。

## 說明

- 第 5 組的 `''` 不是成對的 `"`。決定 3 只去掉 `"`，所以程式照規則送出換新請求。本程式沒有 `graph.local.parsing-error` 這個字串，所以這是服務的回應。這次對 Disney+ 送了 1 個 refresh 請求，值是 2 個單引號，不含帳號資料。這不是 qa 原本的計畫。
- 第 5 組也確認了失敗的路徑：結束碼不是 0，訊息寫出原因，沒有寫登入資料檔，符合 REQ-DSN-032。
- 沒有控制終端機時，程式改讀 stdin。這和 platform 的報告相同（`src/disney_auth.rs` 的設計）。

## 沒有驗證的項目

- 真實帳號的 `--from-browser`（換新成功、`Account` token、存檔權限 0600 與 0700）：要用真實帳號，lead 在合併後安排。成功與 `Device` 的情況以 `cargo test` 為準。
- 隱藏輸入（不顯示字元）、`tcgetattr` 失敗、取消的結束碼 130：本次沒有終端機，以 `cargo test` 與 review 為準。
- 不從命令列參數或環境變數接受 token、refresh 請求的 header 與 UA、不送 cookie：屬於程式碼檢查，以 review 為準。
- REQ-DSN-033 文件的內容（鍵名、Console 指令、6 件事）：以 review 為準。qa 只確認有 `--from-browser` 的說明與 lint 結果。
- clippy、regress：qa 沒有執行。以 platform 的結果為準：clippy exit 0，regress `summary pass=16 diff=0`（`docs/test-reports/D1-LOGIN-BROWSER.md`）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）。帳號實測的判定見本節末的「帳號實測」
- **日期：** 2026-12-17 00:32～00:33
- **執行環境：** 每組用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。設 `OMNIPLAY_NO_AUDIO=1`。輸入經 stdin，用 `setsid` 執行，沒有控制終端機。`login` 一律在 `unshare -rn`（沒有網路）內執行。沒有貼上 token，沒有開瀏覽器。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| `cargo test` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 空白輸入 | PASS | exit 1。提示 `Refresh token:`。訊息 `Disney+: 沒有輸入 refresh token，沒有送出。` |
| 只有空白 | PASS | exit 1。訊息和空白輸入相同 |
| `{` 開頭 | PASS | exit 1。訊息 `Disney+: 只貼 refreshToken 的值，不要貼整個 JSON。沒有送出。` |
| 成對的 `"` | PASS | exit 1。訊息 `Disney+: 沒有輸入 refresh token，沒有送出。` |
| 登入資料檔 | PASS | 4 組都只有 `XDG_CACHE_HOME` 的 4 個 Mesa 快取檔。沒有登入資料檔 |
| stdout | PASS | 4 組的 `.out` 都是 0 bytes |
| 不明選項 | PASS | `login disney --bogus`：exit 2。`unknown option: --bogus`，再印用法 |
| `login --help` | PASS | exit 0。列出 `omniplay login disney --from-browser  paste the web refreshToken value` |
| `--help` | PASS | exit 0。`login <service> [--from-browser]` 這 1 行有 `--from-browser` |
| REQ-DSN-033 | PASS | `526e24b` 的 `docs/usage.md`：`--from-browser` 6 行，sttc lint `0 finding(s)`。和 `34f23e6` 比，2.1 節差 45 行（D1-LOGIN-IDENTITY 改了複製位置） |
| REQ-MSV-061 | PASS | 本次所有輸出：`rg 'eyJ\|Bearer [A-Za-z0-9]'` 0 個檔案 |
| clippy、regress | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準。qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |

### 沒有重測的項目

- 原報告的第 5 組（`''`）：這組會對 Disney+ 送出 1 個 refresh 請求。本次只跑送出前就停止的輸入。
- 真實帳號的 `--from-browser`：要用帳號，見下節。

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** 未驗證

| 項目 | 判定 | 證據 |
|---|---|---|
| 真實帳號的 `--from-browser` 登入 | 未驗證（決定 103。`handoff/RC-v0.4.0-pm.md` 第 2 節：promote 不等） | 帳密只由使用者輸入。qa 不登入、不登出 |
| 現有的登入狀態 | PASS | 2 個服務 `logged in`。Disney+ 播放 5 次都取得 license |
