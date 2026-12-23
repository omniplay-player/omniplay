# qa 報告：X1-WIN-T3P-PROBE

- **Issue：** #471（PR #477）
- **合併 commit：** `d20b2932`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** PASS（Linux 範圍與 home）

## Linux 的結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| rc.1 的 build 與 test | `docs/releases/v0.11.0-rc.1.md`（`e6a2ffad`）：build／test PASS，1150 passed，0 failed | PASS |
| 探測程式的共用邏輯 | `release/v0.11.0` 的暫時 worktree，`cargo test --release --lib nfprobe`：`13 passed; 0 failed`。其中包含請求中停止時釋放 license（`stopped_during_the_request_releases`）、panic 與播放錯誤後釋放（`released_after_panic`、`released_after_playback_error`）、license 錯誤不重試、只送 1 個 license 請求 | PASS |
| hook | `tools/hooks/test_display_guard.py`：`Ran 65 tests`，`OK`（本任務改了 `display_guard.py`） | PASS |

- `nfprobe` 模組在 Linux 也會編譯。`mfplay`、`mfnetflix` 只在 Windows 編譯，qa 沒有執行。

## Windows（home）

引用 issue #471 的 win-lead 留言。**電腦：** home（Windows 11，組建 22621），commit `cb34ccc1`，由 win-lead 在 2026-12-23 執行。執行 `mfprobe --netflix --fake 60`，不送請求。qa 沒有在 Windows 執行。

| 條目 | 結果 |
|---|---|
| (5a) `--fake` 播放中送 `CTRL_BREAK` | PASS：第 10.10 秒送出，0.29 秒後結束，結束碼 0 |
| (5b) 收到訊號 → `license released` → 結束 | PASS（`--fake`）：log 依序是 `license ok level=fake`、`CTRL_BREAK or Ctrl-C received`、`interrupted`、`license released`、`end` |
| (5c) 歸還後在 Linux 播 1 集 | 沒有驗，要實測 |
| (5d) 沒取得 license 時不重試、不 release | 只有單元測試：`license_error_is_not_retried`、`stopped_before_the_request` 通過 |
| (5e) 先 release 再結束 | PASS（讀程式）：Windows 路徑沒有 `process::exit` |

- fake 的 log 中 `eyJ`、`Bearer`、`NetflixId` 都是 0 筆。
- 啟動後 0.10 秒就送 `CTRL_BREAK` 時，處理器還沒裝好，系統直接終止程序（`0xC000013A`）。處理器在讀設定與送請求之前安裝，所以這時沒有 license 要釋放。
- **沒有驗（移到 X1-WIN-T3P）：** 真的 license 釋放與 (5c)。
- **判定：** PASS（Linux 與 home 的 `--fake` 項目）。
