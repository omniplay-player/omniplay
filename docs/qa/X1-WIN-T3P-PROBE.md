# qa 報告：X1-WIN-T3P-PROBE

- **Issue：** #471（PR #477）
- **合併 commit：** `d20b2932`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** Linux 範圍 PASS。Windows 的項目等 win-lead 在 home 的紀錄。

## Linux 的結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| rc.1 的 build 與 test | `docs/releases/v0.11.0-rc.1.md`（`e6a2ffad`）：build／test PASS，1150 passed，0 failed | PASS |
| 探測程式的共用邏輯 | `release/v0.11.0` 的暫時 worktree，`cargo test --release --lib nfprobe`：`13 passed; 0 failed`。其中包含請求中停止時釋放 license（`stopped_during_the_request_releases`）、panic 與播放錯誤後釋放（`released_after_panic`、`released_after_playback_error`）、license 錯誤不重試、只送 1 個 license 請求 | PASS |
| hook | `tools/hooks/test_display_guard.py`：`Ran 65 tests`，`OK`（本任務改了 `display_guard.py`） | PASS |

- `nfprobe` 模組在 Linux 也會編譯。`mfplay`、`mfnetflix` 只在 Windows 編譯，qa 沒有執行。

## Windows（home）

- REQ-XPL-033 中不用送請求的項目，含 `CTRL_BREAK` 的 (5a)～(5e) 中可以用 `--fake` 驗的項目：由 win-lead 在 home 用 `cb34ccc1` 確認，結果回來後補在本節。
- 要送 license 請求的項目移到 X1-WIN-T3P。
