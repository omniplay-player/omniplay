# qa 報告：TD-HOOKS-HOME-NOTIFY

- **Issue：** #494（PR #495，head `58b3011f`）
- **合併 commit：** `a6fe508f`（0.13.0）。測試報告 commit `778ac142`。
- **日期：** 2026-12-23
- **方式：** Linux。用 `git archive` 取出合併前 `3737f0b7` 與合併後 `a6fe508f` 的 `tools/`，在暫時目錄執行。設 `NF_HOOK_DRYRUN=1`，不送通知到真的 pane。`HOME` 與 `XDG_RUNTIME_DIR` 都用暫時目錄，沒有在使用者的家目錄建立設定檔。
- **判定：** PASS（Linux）。home 的實測由 win-lead 在合併後做（#494）。

## 結果

| 條件 | 步驟 | 結果 | 判定 |
|---|---|---|---|
| 測試通過 | `a6fe508f` 的 `tools/hooks/test_hooks_io.py` 與 `test_display_guard.py` | `Ran 15 tests` `OK`，`Ran 65 tests` `OK` | PASS |
| 新測試在修改前失敗 | 新的 `test_hooks_io.py` 放到 `3737f0b7` 執行 | `Ran 15 tests`，`FAILED (failures=5)`：`test_env`、`test_empty_env_is_unset`、`test_env_over_file`、`test_file`、`test_file_with_bom` | PASS |
| Linux 既有斷言不變 | 舊測試在舊程式 `OK`，新測試保留了舊的斷言 | PASS |
| 有設定時送到指定的對象 | 見下方黑箱：環境變數、設定檔、有 BOM 的設定檔，`ask_guard` 與 `notify` 都送到指定的 pane。`ask_guard` 的回覆寫的是指定的 pane | PASS |
| 優先順序 | 環境變數與設定檔都有時，用環境變數。和 `common.py` 的註解相同：`NF_HOOK_NOTIFY_PANE`，再來 `~/.config/omniplay/hooks.json` 的 `notify_pane`，最後是 `coordinator.json` 的 coordinator | PASS |
| 沒有設定時不變 | 沒有設定、環境變數是空字串：`ask_guard` 與 `notify` 的 stdout、stderr、結束碼和舊程式逐位元組相同，送到 `w1A:pCP` | PASS |
| 設定檔有問題時 hook 不失敗 | 10 種壞的設定檔：格式錯誤、沒有 `notify_pane`、數字、空字串、含換行、最上層是陣列、cp950 編碼、讀不到（權限 000）、`hooks.json` 是目錄。都送到 coordinator，輸出和舊程式逐位元組相同，`ask_guard` 仍然是 `deny`，沒有 Traceback | PASS |
| 本機的設定 | lead 電腦沒有 `~/.config/omniplay/hooks.json`，也沒有設 `NF_HOOK_NOTIFY_PANE`。只確認檔案存不存在，沒有讀這個目錄的其他內容 | 照舊通知 coordinator |
| 不改 `display_guard` | `git diff --stat 3737f0b7 a6fe508f`：hooks 只改 `ask_guard.py`、`common.py`、`test_hooks_io.py` | PASS |

### 黑箱：通知對象（15 種設定 × 2 個 hook，比較新舊程式）

| 設定 | 送到 |
|---|---|
| 沒有設定 | `w1A:pCP` |
| `NF_HOOK_NOTIFY_PANE=w9:pE` | `w9:pE` |
| `NF_HOOK_NOTIFY_PANE=`（空） | `w1A:pCP` |
| `hooks.json`：`{"notify_pane": "w9:pF"}` | `w9:pF` |
| 同上，檔案開頭有 BOM | 設定的 pane |
| 環境變數與設定檔都有 | 環境變數的 pane |
| 10 種壞的設定檔 | `w1A:pCP` |

30 個組合都符合，`bad 0`。

## home

- review（win-lead，#494）：沒有設定時，輸出和原本逐位元組相同，壞的設定檔不會讓 hook 放行。
- 合併後 win-lead 在 home 建設定檔，實測 1 次通知。結果還沒回來，不在本報告。

## 備註

- 環境變數的值不檢查格式。例如含換行的值也會直接當成 pane id。設定檔的值有檢查（`isprintable`）。環境變數由使用者自己設，影響小，不擋。
- win-lead 自己觸發 `ask_guard` 時，問題會送回自己的 pane（review 備註）。
- `stop_guard` 通知 lead 的對象沒有改，不在本任務的範圍。

## v0.13.0-rc.1

- **版本：** v0.13.0-rc.1（`e17f1cf9`）
- 在 `release/v0.13.0` 的暫時 worktree 執行 `tools/hooks/test_hooks_io.py`（15 個）與 `test_display_guard.py`（65 個），都 OK。
- main CI（run 51375040181）：linux 與 windows 的 2 個 hook 測試都 OK。
- Windows（home）的實測由 win-lead 確認。
- 判定：PASS（Linux）。

## v0.13.0-rc.2

- **版本：** v0.13.0-rc.2（`0c4e0dbc`）
- rc.1 到 rc.2 之間，`tools/` 與 `.github/` 沒有變更（`git diff --stat e17f1cf9 0c4e0dbc` 沒有輸出）。
- 在 `release/v0.13.0` 的暫時 worktree 執行 `tools/hooks/test_hooks_io.py`（15 個）與 `test_display_guard.py`（65 個），都 OK。
- 判定：PASS（Linux）。Windows 由 win-lead 確認。
