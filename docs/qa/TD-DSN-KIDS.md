# qa 報告：TD-DSN-KIDS

- **Issue／PR：** issue #207，PR #216（合併 commit `c451297`）
- **版本：** `c451297`，用 `git archive` 取出再 build。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** 暫時的 `HOME` 與 `XDG_*`。只用假的 HTTP 回應，沒有送 Disney+ 或 Netflix 的請求。
- **結論：** PASS（issue #207 的驗收條件，假回應範圍）。PR #216 標「[不確定]」的 3 項沒有驗證，見下方。

## 結果

| 驗收 | 結果 | 證據 |
|---|---|---|
| 連線時是兒童設定檔，網址有 `kidsModeEnabled=true` | PASS | `kids_profile_at_connect` ok |
| 一般 → 兒童 → 一般，網址的值跟著改變 | PASS | `values_follow_switches` ok |
| 回應有分級時用回應的值，沒有時用 1850 並記 1 行 | PASS | `missing_values_are_defaults_with_a_log_line` ok。測試資料：一般設定檔 1450、`false`，兒童設定檔 1050、`true` |
| 切換成功、更新失敗時，不用舊設定檔的值 | PASS | `failed_lookup_after_switch_uses_defaults` ok。測試輸出有 `[disney] session lookup: ...` 1 行，`service=disney session default: kidsModeEnabled`、`... impliedMaturityRating` 各 1 行 |
| log 與錯誤沒有設定檔 id、名稱、token | PASS | 測試輸出搜尋 `eyJ\|Bearer [A-Za-z0-9]\|FAKEPRF-\|Fake Kid\|Fake Adult\|Fake Locked`：0 筆 |
| `cargo test` | PASS | `cargo test --release --locked disney_catalog`：32 passed，0 failed |
| regress | PASS | 用 platform 的結果：`summary pass=16 diff=0`，`load_max=31.63`（依決定 79 採用） |

## 沒有驗證的項目

PR #216 的「[不確定]」要用真實帳號確認。lead 決定這次不做（`qa-kids2.md`）：

1. 加了 `activeSession.preferredMaturityRating.impliedMaturityRating` 後，設定檔清單可以列出。
2. log 沒有 `service=disney session default: impliedMaturityRating`。
3. 切到兒童設定檔後，服務接受 `kidsModeEnabled=true`。

原因：
- Disney+ 的設定檔清單只有 `browse` 會查。真實的 `browse` 同時送 Netflix 的請求，會影響使用者正在用的 Netflix session（USER-BROWSE）。
- 第 3 項還要等使用者回答帳號有沒有兒童設定檔、同不同意切換。

之後的做法（lead 安排，先到先做）：
- 使用者下次開 `browse` 時，lead 從過濾後的 log 檢查第 1、2 項，貼到 issue #207。
- USER-BROWSE 結束後，lead 發租約給 qa，qa 做第 1～3 項。

## 原始資料

- scratchpad 的 `kids.sh`、`kids.log`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）。帳號實測的判定見本節末的「帳號實測」
- **日期：** 2026-12-17 00:40
- **執行環境：** 本任務的驗收都是假 HTTP 回應的 `cargo test`。本次沒有執行 `omniplay-rc`，只檢查 `526e24b` 的 fixture 與程式碼。沒有送 Disney+ 或 Netflix 的請求。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| `kids_profile_at_connect`、`values_follow_switches`、`missing_values_are_defaults_with_a_log_line`、`failed_lookup_after_switch_uses_defaults` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| log 與錯誤沒有設定檔 id、名稱、token | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 測試資料 | PASS | `git diff c451297 526e24b -- tests/fixtures/disney`：0 行。`profile_me_adult.json` 的 `impliedMaturityRating` 1450，`profile_me_kids.json` 1050，和 qa 的結果相同 |
| regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |

- `src/disney_catalog.rs` 從 `c451297` 到 `526e24b` 有 335 行 diff（226 行新增，15 行刪除），是後續任務的改動。

### 沒有重測的項目

- PR #216 標「[不確定]」的 3 項（設定檔清單、`impliedMaturityRating` 的預設值 log、兒童設定檔的 `kidsModeEnabled=true`）：要 Disney+ 帳號。

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** PASS（第 1、2 項）。第 3 項記未驗證。

| 項目 | 判定 | 證據 |
|---|---|---|
| 1 設定檔清單 | PASS | `profile service=disney list count=3` |
| 2 `impliedMaturityRating` 的預設值 log | PASS | session 查詢與預設值的 log 行：0 行 |
| 3 兒童設定檔的 `kidsModeEnabled=true` | 未驗證（決定 103。`handoff/RC-v0.4.0-pm.md` 第 2 節：promote 不等） | 要切換設定檔 |
