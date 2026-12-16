# qa 報告：TD-P2-FLAKY

- **Issue／PR：** issue #221，PR #222（合併 commit `7e3f636`）
- **版本：** 修正前 `7e3f636^1`，修正後 `7e3f636`。2 版都用 `git archive` 取出再 build lib 的測試執行檔。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** 暫時的 `HOME` 與 `XDG_*`。只跑測試，沒有送服務的請求。
- **結論：** PASS。

## 結果

| 驗收 | 結果 | 證據 |
|---|---|---|
| 1 修正前會失敗 | PASS | `<執行檔> browse::tests::fake_profiles_switch_home --exact -q` 連跑 100 次：失敗 11 次。11 次都是 `src/browse.rs:5489:9`，`left: 4`，`right: 1` |
| 2 修正後 0 失敗 | PASS | 同一個指令連跑 300 次：失敗 0 次 |
| 3 `cargo test` | PASS | 修正後 `cargo test --release --locked`：lib 520 passed，3 ignored，0 failed，和修正前相同。clippy 依 platform 的結果 |
| 只改測試 | PASS | diff 的 3 段都在 `mod tests` 內（`src/browse.rs` 第 5463、5486、5488 行附近） |

- 連跑時的系統負載（1 分鐘平均）約 12～13。

## 原始資料

- scratchpad 的 `flaky.sh`、`flaky.log`、`flaky/fail-base-*.log`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）。本任務只改測試，所以用同一個 commit 的 lib 測試執行檔。
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 01:05～01:06
- **執行環境：** qa-2 用 `git archive 526e24b` 取出，`CARGO_TARGET_DIR` 新建，`cargo test --release --locked --no-run`（36 分 28 秒，沒有拿 `nfperf.lock`）。lib 測試執行檔 sha256 開頭 `19e67322650df089`，路徑的雜湊 `de776fcb7e63ccbc` 和 platform 的 rc log 相同。暫時的 `HOME` 與 `XDG_*`。負載 19.64～20.29。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 連跑 200 次 | PASS | `<執行檔> browse::tests::fake_profiles_switch_home --exact -q` 連跑 200 次：失敗 0 次。最後 1 次 `1 passed; 0 failed; 0 ignored; 0 measured; 590 filtered out` |
| `cargo test` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed |

- 原始資料：qa-2 scratchpad 的 `flaky.sh`、`flaky.out`（本機，沒有 commit）。
