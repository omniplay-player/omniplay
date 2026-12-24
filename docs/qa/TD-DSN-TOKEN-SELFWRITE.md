# qa 報告：TD-DSN-TOKEN-SELFWRITE

- **Issue：** #607（PR #610）
- **合併 commit：** `68ba359d`（0.20.0）。測試報告 `docs/test-reports/TD-DSN-TOKEN-SELFWRITE.md`。
- **執行檔：** main `1d9694bb`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** PASS。驗收全部是單元測試，都通過。沒有用 Disney+ 帳號。

## 結果

| 驗收 | 測試 | 結果 |
|---|---|---|
| 1 本程序寫檔，`LoginWatch::poll` 回空清單 | `browse_profile::tests::own_write_token_refresh_is_skipped` | ok |
| 2 另一段程式改寫，`poll` 回 Disney+ | 同上（設不同的修改時間） | ok |
| 3 `Watch`：本程序寫檔不設 `changed`，外部改寫才設 | `browse_relogin::tests::watch_skips_own_write` | ok |
| 4 build、test、clippy、regress | platform 的測試報告 | 都通過 |

- 指令：`cargo test --release --locked --lib -- own_write_token_refresh_is_skipped watch_skips_own_write`，`2 passed; 0 failed`。

## 程式碼檢查

- `save_login` 寫檔後，只記下檔案的修改時間，不讀內容。
- 修改時間和記下的相同時，browse 印 `[relogin] service=disney login file written by this program, skipped`，不重跑設定檔流程。
- 測試沒有擷取 stderr，`skipped` 那 1 行只從程式碼確認。

## 之後

- 這次合併在 0.20.0，v0.19.0 的 rc 沒有這 1 行。之後用 main 或 0.20.0 的 rc 做 Disney+ 換新的實測時，看 log 有沒有 `skipped`。
