# qa 報告：Y-SABR

- **Issue：** #190
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:37（只讀檢查，沒有執行視窗）
- **執行環境：** 沒有執行 omniplay。只讀 rc 的 `cargo test` log 與 `git show`／`git ls-tree 0121c5a4`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 合成 UMP：區塊種類、長度、內容 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`youtube_sabr::tests::fixture_parts_kind_and_size ... ok`、`fixture_events_content ... ok`、`varint_forms ... ok` |
| 1 跨批輸入（1 位元組、7 位元組、整份） | PASS | `youtube_sabr::tests::chunk_sizes_give_same_result ... ok` |
| 2 損壞資料 3 種與未知種類略過 | PASS | `bad_length_is_error ... ok`、`unknown_required_kind_is_error ... ok`、`truncated_is_error ... ok`、`protobuf_decode_failure_names_field ... ok`、`unknown_kind_is_skipped ... ok` |
| 3 SABR 請求 round trip | PASS | `request_round_trip ... ok`、`structs_match_proto_file ... ok` |
| 4 `CUEPOINT_LIST` 的時間與長度 | PASS | `cuepoint_list_times ... ok`、`cuepoint_without_time_is_error ... ok` |
| log 不印秘密值 | PASS | `debug_hides_secret_values ... ok` |
| 5 `src/engine.rs` 沒有 sabr、ump | PASS | `git show 0121c5a4:src/engine.rs \| rg -n -i -w 'sabr\|ump'`：0 行，結束碼 1 |
| `youtube_sabr` 測試數量 | PASS | 14 項都是 `ok`（和合併時的 14 項相同） |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

- `omniplay` 的指令沒有呼叫 `youtube_sabr`，所以沒有執行檔的實測項目。

### 帳號或網路實測，qa 另做

- 真實 YouTube 的 SABR 回應解析：要連 YouTube（網路），要 Y-PLAY 之類把模組接上播放流程的指令。

### 帳號實測的結果（2026-12-18）

- 真實 YouTube 的 SABR 回應解析：**未驗證**。
  - 原因：YouTube 還沒接上播放流程，rc 沒有指令可以送 SABR 請求。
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
