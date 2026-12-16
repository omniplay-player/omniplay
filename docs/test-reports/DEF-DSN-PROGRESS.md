# 測試報告：DEF-DSN-PROGRESS

- **Issue／PR：** issue #227，PR #231（head `9a1b492`）
- **Review：** PASS（issue #227 lead 留言）
- **合併 commit：** `bbe4daf`（`tools/issue.py merge 231`）
- **版號線：** v0.4.0
- **日期：** 2026-12-16

## 改動檔案（PR）

```
 src/disney_play.rs | 293 ++++++++++++++++++++++++++++++++++++++++++++++++++++++------
 1 file changed, 276 insertions(+), 17 deletions(-)
```

Disney+ 進度回報的網址把 `{condition}` 換成 `fresh`。回報失敗只寫 log，不停止播放。連續失敗時減少 log 行數。本文（`event_body`）沒有改，合併後仍可能回 400（DEF-DSN-PROGRESS-BODY）。

## 檢查程序

1. 合併前確認 PR head 是 `9a1b492`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 231`。
3. base 是 M6 合併後的 `omniplay`（`34f7ea9`）。新版是 platform-merge 的 `omniplay`（`c9e09bc`，`src` 和 `bbe4daf` 相同）。
4. 每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake` 與公開測試內容。沒有送 Disney+ 或 Netflix 的請求。
5. 比對 log 前，去掉時間欄位與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 559 passed，3 ignored，0 failed（合併前 553）。`omniplay` 執行檔 19 passed（和合併前相同） |
| 驗收 1 的單元測試 | 同上 | `progress_url_condition_is_fresh`、`progress_url_without_condition_unchanged`、`progress_http_errors_log_only`、`progress_network_error_kind_only`、`progress_repeated_failures_thinned`、`progress_failures_do_not_stop_reports`、`progress_start_pause_heartbeat_end_same_id` 都是 ok |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 231` | `MERGED PR #231 (DEF-DSN-PROGRESS) as bbe4daf; pushed main` |
| `--fake` 播放 | 選片畫面選 Disney+ 的片子播放、Esc，base 與新版 | 2 個都 exit 0，181 行。`license released` 都是 1 次。`已停止播放` 0 筆。去掉時間欄位後，只差播放秒數與影格數 |
| REQ-MSV-061 | `rg 'hmac=\|psid=\|aid=\|did=\|eyJ\|Bearer'`（2 個 log） | 0 筆 |
| regress | `tools/regress.sh --base <M6 的結果>` | `summary pass=16 diff=0`，exit 0 |

- `load_max=27.75`（合併）與 `19.27`（regress），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- `--fake` 不送進度回報，log 沒有 `[disney] progress` 的行。HTTP 400、401、503、網路錯誤與連續失敗的處理以 `cargo test` 的假 HTTP 回應為準。
- 真實帳號的進度回報：由 qa 實測。本文沒有改，伺服器仍可能回 400。這時 log 應寫 `[disney] progress <事件> not sent (HTTP 400); playback continues`，播放不停止。

## 交給 qa

- 照 issue #227 的驗收條件。
- 優先確認：真實播放時進度回報失敗不會停止播放，log 沒有「已停止播放」。
