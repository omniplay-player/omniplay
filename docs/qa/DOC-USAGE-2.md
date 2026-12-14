# qa 報告：DOC-USAGE-2

- **Issue／PR：** issue #54，PR #55（合併 commit `ec89970`）
- **內容：** `docs/usage.md`，只有文件
- **日期：** 2026-12-14
- **執行環境：** 主 tree `f5cca7e`。只讀文件與原始碼，不開視窗、不連網。
- **結論：** PASS（驗收條件 1～5）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 指令與參數 | PASS | 用法字串（見「條件 3 的字串」第 1 列）和 `commands/play.rs` 的 `USAGE` 相同。`--fake` 以外的 `-` 開頭參數印出用法，和程式的 `starts_with('-')` 分支相同 |
| 2 快捷鍵表 | PASS | 6.2 節 E123 畫面：Enter 重試、`Esc` 關閉或返回，和 `ui.rs` 的按鈕相同 |
| 3 錯誤訊息與畫面字串 | PASS | 見下方。15 則用 `rg -F` 查 `src`，都找得到 |
| 3 數值 | PASS | 3.1 節的 60 秒、30 分鐘、3 秒和 `events.rs` 的 `KEEPALIVE_EVERY`、`PAUSE_STOP_AFTER`、`FINISH_WAIT` 相同。4.1 節的「結束前 0.5 秒」和 `playreport::clamp_start_ms` 相同 |
| 4 sttc lint | PASS | `0 finding(s)` |
| 5 機密與商標 | PASS | 沒有 cookie、token、金鑰的值。`Netflix` 只出現在程式訊息的引文與網址範例，和 DOC-USAGE 相同。沒有 logo |

## 條件 3 的字串

| 字串 | 檔案 |
|---|---|
| `usage: nfview play <id\|url> \| nfview play --fake` | `commands/play.rs` |
| `重試（Enter）`、`關閉（Esc）`、`返回（Esc）` | `ui.rs` |
| `重試（`、`秒後重試` | `ui.rs`（`format!("重試（{} 秒）")`、`format!("{} 秒後重試")`） |
| `無法播放：` | `browse.rs`、`ui.rs` |
| `準備播放…` | `ui.rs`、`commands/play.rs`、`browse.rs` |
| `SecureNetflixId: `、`nfvdid (optional, Enter to skip): ` | `netflix.rs`（都用 `rpassword::prompt_password`，畫面不顯示輸入） |
| `OK: cookies accepted by netflix.com` | `netflix.rs`（後面接 ESN 前綴，所以文件寫「以…開頭」正確） |
| `NFVIEW_FAKE_E123` | `testcontent.rs`、`commands/play.rs` |
| `bookmark_s`、`credits_offset_s` | `catalog.rs`、`browse.rs`、`playreport.rs` |
| ``(run `nfplay login`)`` | `catalog.rs`、`msl.rs` |

## 觀察

- B4-FIX（`37412eb`）合併在本任務之後。它改寫 4.1 節的看完規則：電影與單集用同一個門檻，加上 runtime 的計算。現行文件（`f5cca7e`）和 `playreport::start_position_s` 相同。
- 4.1 節「單集只用自己的 bookmark」和 `browse.rs` 的註解與單元測試相同。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **檢查對象：** tag `v0.3.0-rc.1` 的檔案（`git show v0.3.0-rc.1:<檔案>`）。rc 執行檔在 `/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`
- **日期：** 2026-12-14 23:50
- **結論：** PASS（條件 4）。tag 的 `docs/usage.md` 和 main 相同，條件 1～3、5 沿用 main 的結果。

| 項目 | 結果 | 證據 |
|---|---|---|
| 4 sttc lint | PASS | tag 的 `docs/usage.md`：`0 finding(s)` |
| 與 main 比較 | 相同 | `git diff v0.3.0-rc.1 main -- docs/usage.md` 沒有差異 |
| 2 E123 畫面按鍵 | PASS | rc 實測：Enter 重試（`retry via=Enter`），`Esc` 結束（`quit via=Esc`）。見 `docs/qa/G7-RETRY.md` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/docchk/`（本機，沒有 commit）。腳本是上一層的 `docchk.sh`。
