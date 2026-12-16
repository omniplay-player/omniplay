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
