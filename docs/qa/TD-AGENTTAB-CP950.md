# qa 報告：TD-AGENTTAB-CP950

- **Issue：** #492（PR #493，head `5f97ef6c`）
- **合併 commit：** `0697f860`（0.13.0）。測試報告 commit `778ac142`。
- **日期：** 2026-12-23
- **方式：** Linux。用 `git archive` 取出合併前 `3737f0b7` 與合併後 `a6fe508f` 的 `tools/`，在暫時目錄執行。沒有執行真的 herdr，沒有開 tab。
- **判定：** PASS（Linux）。home（cp950）的結果引用 win-lead 的 review（#492）。

## 結果

| 條件 | 步驟 | 結果 | 判定 |
|---|---|---|---|
| 測試通過 | `python3 -I -B tools/test_agent_tab.py`（`a6fe508f`） | `Ran 15 tests`，`OK` | PASS |
| 新測試在修改前失敗 | 把新的 `test_agent_tab.py` 放到 `3737f0b7` 的 `tools/` 執行 | `Ran 15 tests`，`FAILED (failures=4)`：`test_prints_cjk`、`test_reads_herdr_error`（2 個子測試）、`test_reads_trust_screen`。測試把預設編碼換成 cp950，所以 Linux 上也重現 | PASS |
| Linux 既有斷言不變 | `3737f0b7` 的舊測試在舊程式：`OK`。新測試在新程式：`OK`。新測試保留了舊測試 | PASS |
| 只改指定的檔案 | `git diff --stat 3737f0b7 0697f860`：只有 `tools/agent_tab.py` 與 `tools/test_agent_tab.py` | PASS |
| 明確用 UTF-8 | `agent_tab.py` 只有 1 個子程序呼叫（`herdr`），改成 `encoding="utf-8"`、`errors="replace"`。`main()` 把 stdout、stderr 設成 UTF-8。這個檔沒有讀檔，也沒有讀 stdin | PASS |
| 預設 workspace 等其他行為不變 | 差異只有上面 2 處，`w1A` 與其他流程沒有改 | PASS |

## home（引用 win-lead 在 #492 的 review）

- home 清掉 `PYTHONUTF8` 後，15 個測試都通過。換回修改前的程式，新測試失敗 4 個。
- 修改前，解碼失敗時讀不到 herdr 的整段輸出。錯誤訊息變成 `no pane id in {}`，也認不出信任資料夾的確認畫面。

## 沒有驗證的項目

- 用真的 herdr 開 tab。Linux 與 home 都沒有在合併後執行。下次 lead 開 swe 或 review tab 時，就會用到這個程式。

## v0.13.0-rc.1

- **版本：** v0.13.0-rc.1（`e17f1cf9`）
- 在 `release/v0.13.0` 的暫時 worktree 執行 `tools/test_agent_tab.py`：`Ran 15 tests`，`OK`。
- main CI（run 51375040181，`e17f1cf9`）：linux 與 windows 的 `test_agent_tab.py` 都是 15 個，OK。
- 判定：PASS。

## v0.13.0-rc.2

- **版本：** v0.13.0-rc.2（`0c4e0dbc`）
- rc.1 到 rc.2 之間，`tools/` 與 `.github/` 沒有變更（`git diff --stat e17f1cf9 0c4e0dbc` 沒有輸出）。
- 在 `release/v0.13.0`（`0c4e0dbc`）的暫時 worktree 執行 `tools/test_agent_tab.py`：`Ran 15 tests`，`OK`。
- 判定：PASS。
