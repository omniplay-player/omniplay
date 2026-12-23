# qa 報告：TD-ROLES-FILE-HARDEN

- **Issue：** #516（PR #519）
- **合併 commit：** `51e5a2ff`（0.17.0）。測試報告 `docs/test-reports/TD-ROLES-FILE-HARDEN.md`。
- **版本：** v0.17.0-rc.1（`381227e2`）
- **日期：** 2026-12-24
- **判定：** PASS（Linux）。

## 方式

- 用 `git archive release/v0.17.0 tools` 把 `release/v0.17.0`（`381227e2`）的 `tools` 取出到暫時的目錄。測試在這個目錄執行。
- CI：GitHub Actions run 51451574732（`381227e2`，push），結果 success。
- 壞的 roles 檔是暫時的檔案，用 `NF_ROLES_FILE` 指定。沒有改 `tools/hooks/roles.json`。`nflease.py` 用暫時的 `NF_LEASE_DIR`，沒有碰真的租約狀態。

## 結果

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| 相關的 Python 測試 | `test_issue.py`：Ran 23 tests，OK。`test_nflease.py`：Ran 53 tests，OK（skipped=2）。`hooks/test_hooks_io.py`：Ran 23 tests，OK | PASS |
| `issue.py`：壞的 roles 檔 | 檔案內容：`lead` 是 75 字元的值，`pm` 是 `not a pane`，`platform` 是數字 42，`qa` 是正確的 `w1A:p8`，沒有 `sa`。載入 `issue.py` 後讀各角色：stderr 有 4 行警告，例如 `WARN NF_ROLES_FILE: lead: 值超過 64 字元，改用預設 pane`、`pm: 值不是 pane 格式`、`platform: 值不是字串`、`sa: 缺少這個角色`。各角色是預設 pane（`w1A:pAT`、`w1A:p9`、`w1A:pC`）。`qa` 用檔案的值。結束碼 0 | PASS |
| `nflease.py`：壞的 roles 檔 | 檔案的 `lead` 是 75 字元的值，`coordinator` 是 `x y`。`nflease.py run -- true`（沒有租約）：stderr 有 `WARN NF_ROLES_FILE: lead: 值超過 64 字元，改用預設 pane`，接著 `LEASE FAIL no lease; ask lead: herdr agent prompt w1A:pAT ...`。提示中的 pane 是預設值。結束碼 1 是沒有租約的拒絕，不是 roles 檔的錯誤。`nflease.py status` 的結束碼是 0 | PASS |
| 不是 JSON 的檔案 | 內容 `{not json`：`WARN NF_ROLES_FILE: lead: 檔案不存在、讀不到或不是 JSON 物件，改用預設 pane`，`lead` 是 `w1A:pAT`，結束碼 0 | PASS |
| 每個角色只警告 1 次 | `lead` 的值是 `bad value`。同一次執行讀 `lead` 3 次（2 次 `[]`、1 次 `get`）：警告只有 1 行，3 次都是 `w1A:pAT` | PASS |

## 其他

- 警告不含檔案的值與路徑。
- 執行檔沒有改動，本任務不需要播放。
