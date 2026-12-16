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
