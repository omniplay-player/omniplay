# qa 報告：TD-LOGIN-LASTOK 與 TD-LOGIN-LASTOK-YT

- **Issue：** #835（PR #845）、#843（PR #852）
- **執行檔：** main `05d1d8e9`（含 2 個 PR），用 `git archive` 取出後 release build。
- **日期：** 2026-12-25
- **判定：** PASS。帳號中心的「上次確認」是記錄檔的時間，不是登入資料檔的修改時間。沒有紀錄的服務顯示「—」。

## 方式

- `browse --fake tests/fixtures/browse`，暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，`TZ=Asia/Taipei`。
- 假的登入資料檔：在暫時目錄的 `omniplay/fake/` 下建 Netflix、Disney+、YouTube 各 1 個檔，修改時間設成 2026-12-20 12:00。
- 假的記錄檔 `omniplay/fake/login_lastok.json`：Netflix `1798099200`，YouTube `1798012800`，沒有 Disney+。
- 帳號中心的開法：選設定檔後按 `P`、`S`、`A`。
- 視窗用主 tree 的 `tools/headless.sh`。截圖只在本機檢查，沒有放進 repo。

## 結果

| 情況 | Netflix | Disney+ | YouTube |
|---|---|---|---|
| 沒有記錄檔 | 已登入，「—」 | 已登入，「—」 | 已登入，「—」 |
| 有記錄檔 | 2026-12-24 16:00 | 「—」 | 2026-12-23 16:00 |
| 有記錄檔，執行中把 3 個登入資料檔的修改時間改成 21:40，再開 1 次帳號中心 | 2026-12-24 16:00（不變） | 「—」 | 2026-12-23 16:00（不變） |

- 記錄檔的時間換算：`1798099200` 是台北時間 2026-12-24 16:00，`1798012800` 是 2026-12-23 16:00。畫面相同。
- 假資料模式的請求不寫記錄檔：
  - 沒有記錄檔的那次，結束後也沒有記錄檔。
  - 有記錄檔的那 3 次，結束後內容不變。
  - 檔案內容只有 `version` 與服務 id 加時間。
- 登出後刪除紀錄：在帳號中心按 2 次 `Enter`，沒有登出，記錄檔不變。實測沒有完成，由單元測試確認。

## 單元測試（CI）

PR #845 與 #852 的 CI：arch、linux、windows、regress-index 都 pass。和驗收有關的測試：

| 測試 | 驗收 |
|---|---|
| `record_writes_only_ids_and_times` | #835 第 1、4 點，#843 第 3 點 |
| `checked_is_the_last_good_request_not_the_file_time` | #835 第 2、3 點 |
| `bad_file_is_no_record_and_is_replaced`、`write_failure_does_not_panic` | 格式不符與寫入失敗 |
| `logged_in_answer_records_last_ok_and_logged_out_or_anon_does_not` | #843 第 1、2 點 |
| `two_threads_recording_different_services_keep_both_keys` | 2 個執行緒同時寫不同服務，2 個 key 都留下 |

- 真實帳號的請求成功後寫入記錄檔，這次沒有實測。實測要用真實的登入資料檔，會改到使用者的記錄檔。
