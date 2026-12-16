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

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:36～00:41
- **執行環境：** 每次都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，設 `OMNIPLAY_NO_AUDIO=1`，經主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`，不連 Netflix。load 25.01～27.38。
- **腳本的調整：** rc 用 `--fake` 開首頁時，先顯示 Netflix 設定檔選單（多服務的改動）。所以 `NFVIEW_UI_SCRIPT` 在第 2 秒多按 1 次 Enter 選設定檔，之後的步驟各延後 2 秒。第 1 次照原本的腳本執行，停在詳細頁，沒有播放，不採用。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 有 license（播放後按 q） | PASS | 結束碼 0。`play end id=95034000 via=Q license released report_ms=0 release_ms=10` |
| 2 E123（沒有 license） | PASS | 結束碼 0。`play end id=95034000 via=Esc no license report_ms=0 release_ms=0`。`play end` 行沒有 `license released` |
| 2 準備播放時 Ctrl-C（沒有 license） | PASS | `play prepare` 後對自己啟動的 PID 送 2 次 SIGINT，結束碼 130。`play cancel id=95034000 via=Ctrl-C`，`play end id=95034000 via=cancel no license report_ms=0 release_ms=4` |
| 3 release 失敗的字樣 | PASS | 單元測試 `play_end_license_wording`、`license_log_states`：rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 4 本機實測 | PASS | 上面 3 種情況都經主 tree 的 `headless.sh` 執行 |
| panic、core dump | 沒有 | 3 次 panic 0。rc 執行檔的 core 0 |
| 5 文件 | PASS | `git grep -n 'play end' 526e24b -- docs/workflow/measure.md docs/usage.md`：1 筆，`docs/usage.md` 第 519 行，是 main 驗收以後加的說明：「log 有 `play end ... license released`」。這和條件 1 的 log 相同（有 license 時寫 `license released`） |
| 6 `cargo test`、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

- 記錄：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/rt2b.log`、同目錄的 `rt2b/`。腳本是同目錄的 `rt2b.sh`。
