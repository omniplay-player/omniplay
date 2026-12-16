# qa 報告：D1-PROFILE（Disney+ 設定檔的列出與切換）

- **Issue／PR：** #203（PR #206，合併 commit `b27f7df`）
- **版本：** qa 用 `git archive b27f7df` 自己 build 的 `omniplay`。`browse --fake` 的 base 是 P1（`d5800d5`）的 qa 結果。regress 的 base 是 M2（`7b69c96`）的 qa 結果。
- **日期：** 2026-12-16（執行時間 18:09:51～19:00:14）
- **判定：** PASS（`--fake` 與 `cargo test` 範圍）

## 測試條件

- 只用 `browse --fake tests/fixtures/browse`、Sintel 與 Axinom 的公開測試內容。沒有送 Netflix 或 Disney+ 的請求。沒有碰真實的 `~/.config/omniplay/`。
- 每組測試用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_CACHE_HOME`、`XDG_DATA_HOME`，並設 `OMNIPLAY_NO_AUDIO=1`。
- 視窗都經主 tree 的 `tools/headless.sh` 開啟。操作只用 `NFVIEW_UI_SCRIPT` 的按鍵。按鍵腳本和 P1 的 qa 相同。
- regress 經 `tools/lowload.sh --max 99 --hold 1` 執行。這次 `load_start=13.12`，`load_end=12.47`，`load_max=13.12`。依決定 79 採用。
- 截圖留在 qa 的 scratchpad，不進 repo。

## 結果

| 項目 | 操作 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0 |
| `cargo test` | `cargo test --release --locked` | exit 0。lib 472 passed、2 ignored、0 failed（M2 是 461）。`omniplay` 執行檔 17 passed |
| 條件 1：清單欄位 | `cargo test` | `profiles_list_fields`、`profiles_list_errors` 通過 |
| 條件 1：切換與 token | `cargo test` | `switch_saves_tokens_and_catalog_uses_them`、`switch_to_active_profile_sends_nothing`、`switch_without_token_fails_and_clears` 通過 |
| 條件 1：快取清除 | `cargo test` | `switch_clears_cache` 通過 |
| 條件 1：PIN 錯誤、401、`entryPin` | `cargo test` | `wrong_pin_keeps_login_and_cache`、`switch_401_refreshes_once`、`switch_with_pin_sends_entry_pin` 通過 |
| 條件 2：REQ-PRF-016、REQ-MSV-061 | `cargo test --lib -- --nocapture --test-threads 1`，再用 `rg -F` 搜尋 | exit 0。stdout 480 行，stderr 223 行。2 個假 PIN、5 種假 token 與 API key、假設定檔 id 字首，在測試輸出與所有 log 都是 0 筆。`no_pin_id_or_token_in_logs_or_errors`、`token_not_in_errors_or_logs` 通過 |
| 條件 3：PIN 的程式碼 | `disney_catalog.rs` 測試以外的部分，含 `pin` 的行再搜尋 `clone`、`to_string`、`format!`、`{:?}` | 1 行：`format!("[disney] profile {n}: wrong PIN")`。`n` 是清單中的順序，沒有 PIN。PIN 以 `Option<Secret>` 傳遞，不需要時 `drop(pin)` |
| 條件 3：`DisneyLazy` | `commands/browse.rs` | `profiles()` 與 `switch_profile(id, pin)` 都轉送給 `catalog()`，`pin` 用 move |
| 決定 2：寫入登入資料檔 | `disney_auth.rs` 的 `save_tokens` | 暫存檔用 `create_new` 與 `mode(0o600)` 開啟，再 `rename`。註解寫目錄 0700 |
| 條件 4：`browse --fake` | 按鍵腳本，和 P1 比較 | exit 0。行數 275 對 275。Netflix `frames: shown=462 dropped=0`，Disney+ `shown=533 dropped=0`。`license released` 2 次。排序後只差時間、排序位置，與 M2 加的 `fail=[]` |
| 條件 4：regress | `tools/regress.sh --base <M2 的結果>` | `summary pass=16 diff=0`，exit 0 |
| REQ-MSV-061 搜尋 | REQ-MSV-061 的 2 個搜尋（token 字首、CDN 簽章參數），所有 log | 都是 0 個檔案 |

## 說明

- `browse --fake` 的 base 是 P1，不是 M2。差異中有 `fake catalog service=disney rows=3 fail=[]`。`fail=[]` 是 M2 加的欄位（N5），不是本任務的改動。
- `browse --fake` 只確認現有行為沒有改變。設定檔的功能以 `cargo test` 判定。
- 本任務沒有改畫面。設定檔選單在 P2。

## 沒有驗證的項目

- clippy：qa 沒有重跑。以 platform 的結果為準：exit 0（`docs/test-reports/D1-PROFILE.md`）。
- REQ-PRF-020：真實 Disney+ 帳號的設定檔清單、切換、2 個服務各自的選單。這需要 Disney+ 帳號與租約，本任務規定只用假的 HTTP 回應。
- REQ-PRF-012、015、016、017 對 Disney+ 重做：需要 P2 的選單與真實帳號，沒有做。
- 決定 9 標 **[不確定]** 的 GraphQL 欄位名稱：需要真實帳號確認，沒有做。
- REQ-MSV-060：以 review 為準。
- PIN 與 JSON 暫存內容送出後清除記憶體：以 `cargo test` 與 review 為準。qa 沒有檢查記憶體內容。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）。帳號實測的判定見本節末的「帳號實測」
- **日期：** 2026-12-17 00:42～00:44
- **執行環境：** 暫時的 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。fixture 取自 `526e24b`。load 18.33～19.79。沒有送 Netflix 或 Disney+ 的請求。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 條件 1、2 的 `cargo test`（清單、切換、快取、PIN、401、log 不含 PIN 與 token） | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 條件 3：PIN 的程式碼 | PASS | `526e24b` 的 `disney_catalog.rs` 測試以外的部分，含 `pin` 的行再搜尋 `clone`、`to_string`、`format!`、`{:?}`：1 行，`format!("[disney] profile {n}: wrong PIN")`，和 qa 的結果相同 |
| 決定 2：寫入登入資料檔 | PASS | `526e24b` 的 `disney_auth.rs`：`create_new(true).mode(0o600)`，再 `rename`。註解寫目錄 0700 |
| 條件 4：`browse --fake` | PASS | 和 qa 相同的按鍵腳本。`services.json` 預先選好設定檔，略過 P2 的開始選單。結束碼 0。Netflix `frames: shown=461 dropped=0`，Disney+ `shown=536 dropped=0`，2 個都是 `decode_errors=0`。`license released` 2 次。行數 275 對 290。排序後多的行只有之後加的功能：設定檔記憶（P2）、`services enabled=`（M6）、`catalog_cache`、HLS 的 `map 1/1` 與 `moofs=1`（DEF-DSN-MULTIMAP、DEF-DSN-MULTIMOOF）、`[video] path=cdm` 的 `segment=` 欄位 |
| 條件 4：regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| REQ-MSV-061 | PASS | 本次所有 log 搜尋 `eyJ`、`Bearer <字>`、`hmac=`、`psid=`、`aid=`、`did=`：0 個檔 |

- 從 `b27f7df` 到 `526e24b` 的 diff：`src/disney_catalog.rs` 734 行，`src/disney_auth.rs` 197 行，`commands/browse.rs` 450 行（P2 等後續任務）。條件 3 與決定 2 的檢查在 `526e24b` 重做。

### 沒有重測的項目

- REQ-PRF-020、REQ-PRF-012、015、016、017 的 Disney+ 部分、決定 9 的 GraphQL 欄位名稱：要 Disney+ 帳號。
- clippy：見 qa-2 的 rc build。

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** PASS（清單與記住設定檔）。切換與 PIN 記未驗證。

| 項目 | 判定 | 證據 |
|---|---|---|
| Disney+ 設定檔清單 | PASS | `profile service=disney list count=3` |
| 記住設定檔 | PASS | `remembered #2`、`#2 in use`、`[disney] profile #2: already current, no request` |
| REQ-PRF-017 | PASS | log 不含設定檔名稱與 id（只有序號 `#2`） |
| REQ-PRF-020、012 的 Disney+ 選單 | 未驗證 | 使用者的 omniplay 程序執行中，不刪除 services.json（lead，`qa-rc040-seg2-prf.md`） |
| REQ-PRF-015、016 Disney+ PIN | 未驗證（決定 103。`handoff/RC-v0.4.0-pm.md` 第 2 節：promote 不等） | |
| 決定 9 的 GraphQL 欄位名稱 | 未驗證 | 沒有切換，就沒有送切換的請求 |
