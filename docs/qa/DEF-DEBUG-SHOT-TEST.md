# qa 報告：DEF-DEBUG-SHOT-TEST

- **Issue／PR：** issue #288，PR #290（合併 commit `a3cec0a`）
- **版本：** qa 用 `git archive` 取出合併前的 main（`86b5590`）與合併 commit（`a3cec0a`），在 scratchpad 用 debug profile build。`nfperf.lock` 沒有拿。`XDG_DATA_HOME` 是暫時目錄。
- **日期：** 2026-12-17 06:43～07:00
- **判定：** PASS

## 結果

| 驗收 | 指令 | 改前（`86b5590`） | 改後（`a3cec0a`） | 判定 |
|---|---|---|---|---|
| 1 | `cargo test --locked --lib ui::tests::shot_only_for_test_content`（debug） | `FAILED`，`panicked at …/epaint-0.38.0/src/textures.rs:337:9`，結束碼 101 | `test ui::tests::shot_only_for_test_content ... ok`，`1 passed; 0 failed` | PASS |
| 2 | `cargo test --locked --lib`（debug） | 沒有跑 | `723 passed; 10 failed; 4 ignored`。10 個都在 `epaint` 的 `textures.rs:337` | PASS（列出失敗的測試） |
| 3 | `cargo test --release`、clippy | 以 platform 的結果為準：lib 733 passed，0 failed（`docs/test-reports/DEF-DEBUG-SHOT-TEST.md`） | | PASS |
| 4 | PR 寫出根因 | 改動的註解：第 1 次執行上傳字型材質，測試中沒有 renderer 套用，丟棄還沒套用的 `TexturesDelta` 時觸發 debug assert | | PASS |

驗收 2 的 10 個失敗測試，和 PR #290 記錄的數量與檔案相同（`browse.rs` 9 個、`browse_details.rs` 1 個）：

```
browse::tests::horizontal_wheel_direction_change_resets
browse::tests::horizontal_wheel_rest_reset_after_details
browse::tests::horizontal_wheel_rest_reset_on_row_change
browse::tests::line_wheel_unchanged
browse::tests::relogin_esc_closes_screen_not_program
browse::tests::relogin_other_keys_stay
browse::tests::relogin_q_quits
browse::tests::shift_smooth_vertical_wheel_moves_in_row
browse::tests::smooth_horizontal_wheel_adds_up
browse_details::tests::click_outside_closes
```

## 改動的檢查

- 改動只在測試輔助函式 `shot_commands`：`run_ui` 的輸出改成可變，計數前執行 `out.textures_delta.clear()`。
- 測試沒有用 `#[ignore]` 或 `cfg` 跳過。`allowed` 為真與假的 2 種情況，仍然比對截圖指令的數量（lead 決定第 4、5 點）。
- 正式程式碼沒有改動，所以沒有跑 regress。

## 原始資料

- qa scratchpad 的 `dbgshot/run.sh`、`dbgshot/one-*.log`、`dbgshot/full-a3cec0a.log`（本機，沒有 commit）。debug build 的 `target/` 寫完報告後刪除。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **判定：** PASS（短確認，不用實測。`handoff/RC-v0.5.0-pm.md` 第 11 節）
- **日期：** 2026-12-18

| 項目 | 判定 | 證據 |
|---|---|---|
| 測試在 rc.2 存在並通過 | PASS | `docs/releases/v0.5.0-rc.2.log`：`test ui::tests::shot_only_for_test_content ... ok`。lib `812 passed; 0 failed; 4 ignored` |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
