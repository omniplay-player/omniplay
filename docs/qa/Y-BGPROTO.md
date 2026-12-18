# qa 報告：Y-BGPROTO

- **Issue：** #193
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:37（只讀檢查，沒有執行視窗）
- **執行環境：** 沒有執行 omniplay。只讀 rc 的 `cargo test` log、`git show 0121c5a4:Cargo.toml`，對 rc 執行檔執行 `ldd`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 假輔助程序：讀 3 項結果、錯誤、無輸出、壞 JSON | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`youtube_bg::tests::youtube_bg_ok_reads_three_items ... ok`、`youtube_bg_helper_error ... ok`、`youtube_bg_no_output ... ok`、`youtube_bg_bad_json ... ok`、`youtube_bg_parse_output_rules ... ok`、`youtube_bg_spawn_failure ... ok` |
| 1 時間上限（SIGTERM、SIGKILL） | PASS | `youtube_bg_timeout_sigkill ... ok`、`youtube_bg_timeout_ends_within_35s ... ok` |
| N2 stderr 每行截斷 | PASS | `youtube_bg_stderr_lines_capped ... ok` |
| 4 主程式不連結 WebKit | PASS | `ldd ~/.local/opt/omniplay/v0.5.0-rc.1/omniplay \| rg -i webkit`：0 行，結束碼 1 |
| F1 WebKit 只給 feature `ytbg` | PASS | rc 的 `Cargo.toml`：`required-features = ["ytbg"]`，`ytbg = ["dep:gtk", "dep:javascriptcore-rs", "dep:soup3", "dep:webkit2gtk"]`。rc 安裝目錄只有 `omniplay` 1 個檔，沒有 `omniplay-ytbg` |
| `youtube_bg` 測試數量 | PASS | 9 項都是 `ok`（和合併時的 9 項相同） |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

- `omniplay` 的指令沒有呼叫 `youtube_bg`。

### 沒有驗證的項目

- 3 `omniplay-ytbg` 不連網路時回 `{"error":...}`：rc 沒有打包 `omniplay-ytbg`（只 build 預設 feature），本次不 build，所以沒有重做。

### 帳號或網路實測，qa 另做

- 真實 YouTube 的 PO token（REQ-YT-021、026、027，T3、T4）：要連 YouTube、要用 `--features ytbg` build 的 `omniplay-ytbg`、要 lead 安排（cookie 用帳號時另外申請）。

### 帳號實測的結果（2026-12-18）

- 真實 YouTube 的 PO token（REQ-YT-021、026、027，T3、T4）與 `omniplay-ytbg` 的第 3 項：**未驗證**。
  - 原因：YouTube 還沒接上播放流程。rc 沒有打包 `omniplay-ytbg`。lead 決定不開瀏覽器、不 build。
  - 依據：lead 的決定（2026-12-18）。0.5.0 記未驗證，不擋 promote。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
