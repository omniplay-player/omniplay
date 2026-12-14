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
