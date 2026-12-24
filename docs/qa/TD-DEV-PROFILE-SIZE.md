# qa 報告：TD-DEV-PROFILE-SIZE

- **Issue：** #596（PR #601）
- **合併 commit：** `1c5a97db`（0.20.0）。測試報告 `docs/test-reports/TD-DEV-PROFILE-SIZE.md`。
- **原始碼：** main `1d9694bb`，用 `git archive` 取出。
- **日期：** 2026-12-24
- **判定：** PASS。dev 的 target 變小，backtrace 仍有檔名與行號。

## 改動

- `Cargo.toml` 加 `[profile.dev] debug = "line-tables-only"`，相依套件 `debug = false`（lead 決定 185）。

## 結果

| 驗收 | 步驟 | 結果 |
|---|---|---|
| 1 target 的大小 | 空的 target，`cargo test --locked --lib --no-run` | `du -sh target` 是 1.9G，用時 6 分 58 秒。PR 量的改前 5.6G、改後 2.7G（`cargo build` 加 `cargo test --no-run`）。qa 只 build 函式庫的測試，所以比 2.7G 小 |
| 3 backtrace | 在暫存的原始碼副本加 1 個會 panic 的測試，`RUST_BACKTRACE=1` 執行 | PASS。`panicked at src/testcontent.rs:411:18`，backtrace 有 `at ./src/testcontent.rs:411:18` 與 `:409:24` |
| 2 build、test、clippy、regress | platform 的測試報告 | 都通過。regress 的 `play.frames` 差異是基準在高負載下量到，和這個改動無關 |

- 會 panic 的測試只加在暫存目錄的副本，沒有 commit。量完已刪除暫存的 target。
