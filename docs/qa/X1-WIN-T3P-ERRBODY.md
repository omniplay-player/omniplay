# qa 報告：X1-WIN-T3P-ERRBODY

- **Issue：** #479（PR #483）
- **合併 commit：** `a7d44d84`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** PASS（Linux 上能驗證的範圍）

## 結果

在 `release/v0.11.0` 的暫時 worktree 執行。

| 條件 | 步驟 | 結果 |
|---|---|---|
| 其他請求的錯誤訊息不變 | `msl::tests::only_the_probe_license_error_keeps_the_whole_body`：本機的伺服器回 HTTP 400 與 5000 字的內文。manifest、license、release、event 都只留 300 字。呼叫 `keep_license_error_body` 後只有 license 留整段內文，其他 3 種仍是 300 字 | PASS |
| license 錯誤保留到 2000 字 | `nfprobe::tests::license_error_line_is_long_and_redacted`：license 錯誤行是 2000 字 | PASS |
| 遮蔽在截斷之前 | 同上的測試，祕密值跨過第 2000 字時仍被遮蔽，斷言不含 `NetflixId=SE`。qa 把 `redact` 改成先截斷再遮蔽，這個測試失敗（`nfprobe.rs:472`）。還原後通過 | PASS |
| license 請求只送 1 次 | `http_400` 輔助函式斷言沒有第 2 次請求。`nfprobe::tests::license_error_is_not_retried` 通過 | PASS |
| 測試 | `cargo test --lib msl::`：release 與 debug 各 `9 passed; 0 failed`。`cargo test --release --lib nfprobe`：`13 passed; 0 failed` | PASS |

- Linux 播放用的值：`Client::linux()` 的 User-Agent、`browsername`、`drmType`、`drmVersion` 與 profiles 和改動前的常數相同，錯誤內文上限仍是 300 字（讀程式碼）。qa 沒有用 Netflix 實測播放，本版不用租約。
- `nfprobe` 模組在 Linux 也會編譯，所以它的測試在 Linux 執行。
- home 上的 build、clippy 與 test：見 issue #479 的 swe 紀錄。qa 沒有在 Windows 執行。
