# qa 報告：TD-DSN-PLAY-NITS

- **Issue：** issue #189（合併 commit `3a6314d`）
- **版本：** 改前 `154073a`，改後 `3a6314d`。2 版都用 `git archive` 取出再 build。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令都加主 tree 的 `tools/headless.sh`。只用 `browse --fake`（Disney+ 分區播 Axinom cbcs）。沒有送 Disney+ 或 Netflix 的請求。
- **結論：** PASS。

## 結果

| 驗收 | 結果 | 證據 |
|---|---|---|
| 1 HTTP 429 | PASS | `disney_play::tests::http_429_is_unavailable_and_keeps_the_login`、`disney_auth::tests::switch_profile_429_keeps_the_login`、`refresh_unavailable_keeps_the_login` ok。其他登入失效的測試（`refresh_error_is_login_expired`、`missing_file_is_login_expired` 等）ok |
| 2 按 `Esc` 到結束播放 | PASS | 結束事件延遲 3 秒（`NFVIEW_FAKE_PROGRESS_DELAY_MS=3000`）：改後 0.007 秒與 0.014 秒。不延遲：改後 0.192 秒與 0.007 秒，改前 0.007 秒與 0.007 秒。都不到 0.5 秒 |
| 2 log | PASS | 改後延遲 3 秒時：`play end ... via=Esc license released` 先出現，之後才有 `progress playbackEnded sent` 與 `waited 2501 ms for the last events`。第 2 次播放前，程式等上一次的結束事件送出 |
| 3 regress | PASS | 改後 `--base <改前的結果>`：`summary pass=16 diff=0` |
| 3 `browse --fake` | PASS | 不延遲時，改前與改後各 2 次播放：行數 129 對 128。差異只有時間與 1 行分段下載（播放時間長短） |
| 4 `cargo test` | PASS | 改前 489 passed，改後 493 passed，0 failed。clippy 依 platform 的結果 |
| token | PASS | qa 的 log：`rg 'eyJ\|Bearer [A-Za-z0-9]'` 0 個檔案 |

- regress 經 `tools/lowload.sh --max 99 --hold 1`，`load_max` 16.37 與 14.41。本機有不屬於本專案的負載，依決定 79 採用。

## 說明

- 改前的版本沒有 `NFVIEW_FAKE_PROGRESS_DELAY_MS`，也不送測試內容的進度事件。所以「改前延遲 3 秒」的數字和不延遲相同，進度事件的順序沒有改前的 log 可比。
- 真實帳號的 Disney+ 進度事件：併到 DSN-ACCT-1 的 D1-PLAY 實測。

## 原始資料

- scratchpad 的 `nits.sh`、`nits.log`、`nits/`。
