# qa 報告：Y-JSC

- **Issue：** #183
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:37（只讀檢查，沒有執行視窗）
- **執行環境：** 沒有執行 omniplay。只讀 rc 的 `cargo test` log 與 `git ls-tree 0121c5a4`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-YT-001 沙箱沒有檔案、網路、行程 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`youtube_jsc::tests::sandbox_has_no_file_network_or_process_access ... ok` |
| REQ-YT-002 只執行抽出的函式（2 種結構） | PASS | `fixture_a_runs_only_extracted_functions ... ok`、`fixture_b_runs_only_extracted_functions ... ok`、`tokenizer_handles_regex_template_and_comments ... ok` |
| REQ-YT-003 時間、記憶體、堆疊上限與復原 | PASS | `time_limit_stops_infinite_loop_and_solver_recovers ... ok`、`memory_limit_stops_allocation_and_solver_recovers ... ok`、`stack_limit_stops_deep_recursion ... ok`、`pending_jobs_at_deadline_are_time_limit ... ok` |
| 4 `signature_timestamp` | PASS | `signature_timestamp_is_read_without_running ... ok` |
| 錯誤種類與內容（R2） | PASS | `failures_are_protocol_changed ... ok`、`error_text_does_not_contain_input ... ok`、`extract_survives_truncated_input ... ok` |
| REQ-YT-004 repo 只有合成的 `base.js` | PASS | `git ls-tree -r --name-only 0121c5a4 \| rg -i 'base\.js'`：3 行，`synthetic_a_base.js`、`synthetic_b_base.js`、`synthetic_limits_base.js` |
| `youtube_jsc` 測試數量 | PASS | 12 項都是 `ok`（和合併時的 12 項相同） |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

- `omniplay` 的指令沒有呼叫 `youtube_jsc`，所以沒有執行檔的實測項目。

### 帳號或網路實測，qa 另做

- 真實 YouTube `base.js` 的 `n` 與 `sig`（T13）：要從 YouTube 下載 `base.js`（網路），由 lead 安排。

### 帳號實測的結果（2026-12-18）

- 真實 YouTube `base.js` 的 `n` 與 `sig`（T13）：**未驗證**。
  - 原因：YouTube 還沒接上播放流程，rc 沒有指令可以下載 `base.js`。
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
