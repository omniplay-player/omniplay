# qa 報告：LEASE-2WAY

- **Issue／PR：** issue #229，PR #230（合併 commit `1edd600`）
- **版本：** 主 tree 的 `tools/`。`nflease.py`、`test_nflease.py`、`patrol.py`、`test_patrol.py`、`hooks/display_guard.py`、`hooks/test_display_guard.py` 都和 `1edd600` 相同。只改工具，qa 沒有 build。
- **日期：** 2026-12-16
- **執行環境：** `python3 -I -B`。所有案例都用暫存的 `NF_LEASE_DIR`、假 herdr（`HERDR_BIN_PATH`）與假播放程式。`NF_LEASE_GAP=0`。qa 沒有發真的租約，沒有送真的通知。
- **結論：** PASS（issue #229 的驗收，模擬範圍）。真的 2 路並行，見 `docs/qa/NF-LEASE-TRIAL.md` 的「第 1 次實播」。

## 結果

| 驗收 | 案例 | 結果 |
|---|---|---|
| 第 7 項：工具測試 | `test_nflease.py`、`test_patrol.py`、`test_display_guard.py` | 32、23、32 個，都 OK（改前 26、22、31） |
| 第 1 項：主租約不是 `USER-` 任務 | 主租約發給 `QA-X`，`trial on`，發第 2 路 | 拒絕：`the trial slot needs the main Netflix lease held by a USER- task; main holder: QA-X` |
| 第 1 項：主租約是 `USER-DSN` | 主租約發給 `USER-DSN`，發第 2 路 | `granted QA-T to w1A:p8 (trial)` |
| 第 2 項：Disney+ 預設關閉 | 主租約 `USER-DSN`，發 Disney+ 第 2 路 | 拒絕：`Disney+ trial is off` |
| 第 2 項：Disney+ 開啟 | `trial on --service disney`，發第 2 路 | `granted QA-D to w1A:p8 (trial, disney)` |
| 第 2 項：最多 2 路 | 2 路都有持有者時，再發 Disney+ 主租約 | 拒絕：`lease already held by USER-DSN` |
| 第 4 項：Disney+ 釋放判定 | 假播放程式印 `[disney] license 120 bytes` 與 `license released` | 正常結束，`returned QA-D (trial)` |
| 第 3 項：Disney+ Quota | 假播放程式印 `PlayError::Quota` 的訊息（和 `src/disney_play.rs` 第 107 行相同） | 停止（exit -2），封鎖 `Quota`。假 herdr 收到 2 次通知：lead（`w1A:pAT`）與 coordinator（`w1A:p2`） |
| 第 3 項：10 分鐘 | 封鎖後立刻 `unblock` | 拒絕：`wait until 18:24:44 (10 min)` |
| 第 3 項：不重試 | 封鎖中再發 Disney+ 第 2 路 | 拒絕：`trial blocked by Quota` |
| 第 5 項：最長秒數 | `NF_TRIAL_MAX=3`，假播放程式睡 20 秒 | 3.1 秒停止，exit 130，印出 `license released` |
| 第 5 項：不對主租約送訊號 | 主租約播 15 秒，第 2 路播 20 秒，lead 在第 2 路開始 2 秒後 `revoke --slot trial` | 第 2 路在 +3.3 秒停止並印出 `license released`。主租約的播放沒有收到訊號，在 +15.1 秒正常結束（exit 0） |
| 第 6 項：`status` | `status`（不加參數） | 列出 Netflix 與 Disney+ 各自的主租約、第 2 路、封鎖狀態 |
| 狀態檔分開 | 暫存目錄的檔案 | Netflix：`lease.json`、`lease-trial.json`、`trial.json`、`account.lock` 等。Disney+：`lease-disney.json`、`lease-disney-trial.json`、`trial-disney.json`、`account-disney.lock` 等 |
| 正式狀態 | `~/.local/state/nfplay/` 的檔案清單與 JSON 的 md5，前後比對 | 相同 |

## 說明

- 第 1 次執行第 5 項時，qa 的假播放程式寫錯：`sh -c` 在背景執行 `sleep 20`，`sleep` 持有輸出管線。結果看起來像「沒有在 3 秒停止」和「未釋放」。這是 qa 腳本的問題，不是工具的問題。改用會處理 SIGINT 的 Python 假播放程式重做，結果如上表。
- 第 1 次執行留下的「未釋放」封鎖，在暫存目錄由 lead 的 pane 執行 `unblock --slot trial` 清除（`cleared trial block (unreleased)`）。這表示未釋放的封鎖由 lead 檢查後清除，沒有 10 分鐘的限制。

## 沒有驗證的項目

- 真的 Disney+ 同時播放數超過上限：沒有實播。只用假播放程式印出相同的訊息。
- patrol 與 hook 顯示 2 路：只用 `test_patrol.py`、`test_display_guard.py` 驗證，沒有在正式的 herdr 上看。

## 原始資料

- scratchpad 的 `lw.sh`、`lw2.sh`（qa 案例）與 `lw/`（暫存狀態、假 herdr 的紀錄）。
