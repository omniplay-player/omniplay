# qa 報告：DEF-WIN-HOOKS

- **Issue：** #465（PR #468）
- **合併 commit：** `fd1daa62`（0.11.0）。測試報告 `docs/test-reports/DEF-WIN-HOOKS.md`（`caccdcc3`）。
- **日期：** 2026-12-23
- **方式：** issue #465 的派工與 review 要求。qa 只在 Linux 執行：
  - 跑 hook 的 2 個測試檔。
  - 黑箱比對 `display_guard.decide` 的新舊版（合併前是 `fd1daa62^1`）。
  - 在 Linux 上把新版的 `WINDOWS` 設成 true、閒置時間用固定值，檢查 Windows 分支的判定。
- **執行環境：** 主 tree 的 `tools/hooks/` 與 `.claude/settings.json`，和 `fd1daa62` 相同。指令只當作字串交給 `decide()`，沒有執行任何指令，沒有開視窗，沒有用租約。
- **判定：** PASS（Linux 與 home，home 的結果見「v0.11.0-rc.1 home 驗收」節）。

## 結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| hook 的測試 | `tools/hooks/test_display_guard.py`：`Ran 54 tests`，`OK`。`tools/hooks/test_hooks_io.py`：`Ran 6 tests`，`OK` | PASS |
| Linux 的判定不變 | 23 個 Bash 指令，新舊版的判定與訊息都相同（見下方 A） | PASS |
| `settings.json` | 只改 1 行：`display_guard` 的 matcher 從 `Bash` 改成 `Bash\|PowerShell` | PASS |
| Windows 分支：租約 | 8 種播放寫法都是 `lease`（見下方 B） | PASS |
| Windows 分支：閒置時間 | 299 秒擋，300 秒放行，取不到時擋 | PASS |
| Windows 分支：平常指令 | `git status`、`cargo build`、`gh pr view` 放行 | PASS |

### A：Linux，新舊版比對

- 23 個指令的 `decide()` 結果，新版和合併前完全相同（種類與訊息都比對）。
- 擋下（`display`），3 個：
  - 沒有加 `tools/headless.sh` 的 `test-play 20`、`browse --fake`。
  - `$(echo <播放器>) play 1`。
- 擋下（`lease`），6 個：
  - `play 80000000`，有加與沒有加 `tools/headless.sh` 各 1 個。
  - 加了 `tools/headless.sh` 的 `browse`，main 的執行檔與 rc 各 1 個。
  - `bash -c '<播放器> play 80000000'`。
  - `nflease.py run --service disney -- … play abc`。新舊版相同，不是本任務的改動。
- 放行，14 個：
  - `ls`、`git status`、`cargo test`、`gh pr view`。
  - 加了 `tools/headless.sh` 的 `test-play`、`test-hls`、`browse --fake`，含先 `cd` 的寫法。
  - `nflease.py run -- …` 的 `play` 與 `browse`。
  - `echo`、`rg` 的字串中有播放器名稱。
  - `catalog home`、`--version`。

### B：Windows 分支（新版，在 Linux 模擬）

| 工具 | 指令（`<p>` 是播放器的執行檔名） | 閒置 | 判定 |
|---|---|---|---|
| PowerShell | `& .\<p>.exe play 80000000` | 9999 | `lease` |
| PowerShell | `.\<p>.exe play 80000000` | 9999 | `lease` |
| PowerShell | `& <P>.EXE play 80000000`（大寫） | 9999 | `lease` |
| PowerShell | `& .\<p>.exe. play 80000000`（結尾多 1 個點） | 9999 | `lease` |
| PowerShell | `Start-Process .\<p>.exe -ArgumentList 'play 80000000'` | 9999 | `lease` |
| PowerShell | `cmd /c .\<p>.exe play 80000000` | 9999 | `lease` |
| PowerShell | `$x = '.\<p>.exe'; & $x play 80000000` | 9999 | `lease` |
| Bash | `./<p>.exe play 80000000` | 9999 | `lease` |
| PowerShell | `& .\<p>.exe browse --fake tests\fixtures\browse` | 299 | `display` |
| PowerShell | 同上 | 300 | 放行 |
| PowerShell | 同上 | 取不到 | `display` |
| PowerShell | `& .\<p>.exe mfprobe 30 --sl 2000` | 299 | `display` |
| Bash | `./<p>.exe browse --fake tests/fixtures/browse` | 10 | `display` |
| PowerShell | `& .\<p>.exe --version` | 0 | 放行 |
| PowerShell | `git status`、`cargo build --release --locked`、`gh pr view 468` | 0 | 放行 |

## 已知限制（確認）

- review 留下的註記 1：單獨的 CR 沒有當成換行。qa 在模擬中確認：
  - 指令 `git status<CR>.\<p>.exe play 80000000` 的判定是放行。
  - 在 PowerShell 中，這等於沒有租約就播放。
  - review 建議另開小任務，不擋本任務的判定。
- review 的其他限制照 issue #465 的紀錄：
  - 靜態解析防不了刻意繞過，例如整行沒有出現播放器名稱。
  - `tools/nflease.py` 用了 Windows 沒有的 `fcntl`。home 拿到租約也不能播放。
  - Linux 的 hook 沒有檢查 `test-hls`。這是既有的缺口，A 的結果中它是放行。
  - `ask_guard` 在 herdr 失敗時改成拒絕。這是 Linux 上唯一的行為改變，qa 沒有實測。
- 沒有驗證的項目：
  - Windows 分支是在 Linux 上把 `WINDOWS` 設成 true 執行的。沒有在 Windows 上實跑，閒置時間的 `GetLastInputInfo` 也沒有實測。
  - `ask_guard`、`notify`、`stop_guard` 在 cp950 的編碼修正，qa 只跑了上方的測試檔，沒有在 Windows 上實測。

## v0.11.0-rc.1 重測（Linux）

- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- 在 `release/v0.11.0` 的暫時 worktree 執行：
  - `tools/hooks/test_display_guard.py`：`Ran 65 tests`，`OK`。
  - `tools/hooks/test_hooks_io.py`：`Ran 7 tests`，`OK`。
- 單獨的 CR 加播放指令：TD-HOOKS-PS-EDGE 已修正，qa 在 `docs/qa/TD-HOOKS-PS-EDGE.md` 確認判定是 `lease`。
- Linux 範圍的判定：PASS。

## v0.11.0-rc.1 home 驗收（引用 issue #465 的 win-lead 留言）

- **電腦：** home（Windows 11，組建 22621），commit `cb34ccc1`，由 win-lead 在 2026-12-23 執行。不播放，不送請求。qa 沒有在 Windows 執行。
- 4 個 hook 都會執行：
  - `display_guard`：擋下播放指令。
  - `ask_guard`：擋下 `AskUserQuestion`。
  - `stop_guard`：沒有回報就結束時回報問題。
  - `notify`：停在權限詢問時建立限速標記。
- 沒有租約時，Bash 的 `./<播放器>.exe play 80000000`：hook 擋下，指令沒有執行。
- cp950：hook 的訊息在畫面與 transcript 都是正常中文。
- 單獨的 CR：用 hook 的 JSON 輸入送 `git status<CR>` 加播放指令，Bash 與 PowerShell 的寫法都是 `deny`。對照的 `git status<CR>git log -1` 是 `allow`。指令沒有執行。
- home 上 hook 測試 65 個與 7 個，OK。
- **判定：** PASS（Linux 與 home）。
- win-lead 另外看到的項目（不擋本版）：
  - `tools/agent_tab.py` 在 home 印出 cp950 的 `UnicodeDecodeError`，tab 仍有開成功。
  - `ask_guard`、`notify` 在 home 通知不到 coordinator。
