# qa 報告：DEF-RELEASE-LOG

- **Issue／PR：** issue #83，PR #84（合併 commit `b0b1b91`）
- **版本：** main `370b2f7`（含 `b0b1b91`）。執行檔是主 tree 的 `target/release/nfview`（01:20:31 build），複製一份後測。不是 rc（v0.4.0）。
- **日期：** 2026-12-15 01:20～01:21
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。`browse --fake tests/fixtures/browse`，不連 Netflix。
- **結論：** PASS（驗收條件 1～4）。條件 5、6 依 platform 的結果。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 有 license（播放後按 q） | PASS | 結束碼 0。`play end id=95034000 via=Q license released report_ms=0 release_ms=12` |
| 2 E123（沒有 license） | PASS | 結束碼 0。`play end id=95034000 via=Esc no license report_ms=0 release_ms=7`。`play end` 行沒有 `license released` |
| 2 準備播放時 Ctrl-C（沒有 license） | PASS | `play prepare` 後送 2 次 SIGINT，結束碼 130。`play cancel ... via=Ctrl-C`，`play end id=95034000 via=cancel no license report_ms=0 release_ms=10` |
| 3 release 失敗的字樣 | PASS | 測試內容沒有 release 請求，無法注入。主 tree 的 `cargo test --release --locked --lib browse`：`play_end_license_wording ... ok`、`license_log_states ... ok`，27 passed |
| 4 本機實測 | PASS | 上面 3 種情況都經主 tree 的 `headless.sh` 執行 |
| panic、core dump | 沒有 | 3 次 panic 0，core 0 |

- 主 tree 的 build 在量測鎖的佇列中執行（`flock -o`，cargo 不繼承鎖），沒有和量測同時跑。
- Ctrl-C 的情況：DEF-BROWSE-CTRLC 時寫 `via=cancel license released`。現在寫 `no license`，和 platform 的對照相同。

## 條件 5、6（依 platform）

- `rg -n 'play end' docs/workflow/measure.md docs/usage.md`：0 筆，不需要改文件。
- `cargo test`：lib 279 passed。clippy `-D warnings`：exit 0。來源：`docs/test-reports/DEF-RELEASE-LOG.md`。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/drl/`（本機，沒有 commit）。腳本是上一層的 `drl.sh`。
