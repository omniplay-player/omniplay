# qa 報告：TD-HOOKS-PS-EDGE

- **Issue：** #470（PR #472）
- **合併 commit：** `275f2d0f`（0.11.0）。測試報告 `docs/test-reports/TD-HOOKS-PS-EDGE.md`（`bea0cc6c`）。
- **日期：** 2026-12-23
- **方式：** qa 只在 Linux 執行：
  - 跑 hook 的 2 個測試檔。
  - 把新的測試檔放到合併前（`275f2d0f^1`）的 hook 旁邊再跑，確認新測試在舊版會失敗。
  - 黑箱比對 `display_guard.decide` 的新舊版。Windows 分支在 Linux 上把 `WINDOWS` 設成 true，閒置時間用固定值。
  - 讓 `decide()` 丟出例外，檢查 `main()` 的結束碼。
- **執行環境：** 主 tree 的 `tools/hooks/` 與 `.claude/settings.json`，和 `275f2d0f` 相同。指令只當作字串交給 `decide()`，沒有執行任何指令，沒有開視窗，沒有用租約。
- **判定：** PASS（Linux 上能驗證的範圍）。Windows 實機由 win-lead 確認。

## 結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| 1. 單獨的 CR 當成換行 | 見下方 B、C 的 CR 案例 | PASS |
| 2. git 有引號的參數 | 見下方 B 的 git 案例 | PASS |
| 3. Linux 的 `test-hls` | 見下方 C | PASS |
| 4. 每點有會擋下的測試 | 新測試放在舊版旁邊跑：`test_display_guard.py` 有 34 個失敗（含子測試），`test_hooks_io.py` 有 1 個錯誤（`test_display_guard_lone_cr`）。失敗的測試包含 `test_lone_cr`、`test_git_quoted_args`、`test_test_hls`、`test_git_pager`、`HookError` | PASS |
| 5. 原有測試不改 | `git diff 275f2d0f^1 275f2d0f` 中 2 個測試檔沒有刪除的行，只有新增 | PASS |
| 6. 測試通過 | `test_display_guard.py`：`Ran 62 tests`，`OK`。`test_hooks_io.py`：`Ran 7 tests`，`OK` | PASS |

### A：Linux，新舊版比對

- 24 個指令，新版和合併前的 `decide()` 結果完全相同（diff 0）。
- 範圍和 DEF-WIN-HOOKS 報告的 A 相同，去掉 `test-hls`，加了 2 個 git 指令：
  - `git log --oneline -5 -- src/<播放器>.rs`：放行。
  - `git commit -m 'TD: <播放器> play' -- a.md`：放行。

### B：Windows 分支（新版，在 Linux 模擬）

`<p>` 是播放器的執行檔名。「舊版」欄是同一個指令在合併前的判定。

| 指令 | 新版 | 舊版 |
|---|---|---|
| `git status<CR>.\<p>.exe play 80000000` | `lease` | 放行 |
| `git status<CR><LF>.\<p>.exe play 80000000` | `lease` | — |
| `git status<CR><LF>git log -1` | 放行 | — |
| `git commit -m "fix <p> play subtitle" -- docs/a.md` | 放行 | — |
| `git log --grep "<p> play" -5` | 放行 | — |
| `git log --oneline -S '<p>.exe' -3` | 放行 | — |
| `git -c "alias.x=!<p> play 80000000" x` | `lease` | 放行 |
| `git -c "core.pager=.\<p>.exe play 80000000" log` | `lease` | 放行 |
| `git grep "-O.\<p>.exe play 80000000" foo` | `lease` | 放行 |
| `git grep -O".\<p>.exe play 80000000" foo` | `lease` | `lease` |
| `git rebase --exec ".\<p>.exe play 80000000" HEAD~1` | `lease` | `lease` |
| `git status`、`git commit -m "plain text" -- a.md` | 放行 | 放行 |
| `& .\<p>.exe test-hls 20`，閒置 299 秒或 300 秒 | 299 秒 `display`，300 秒放行 | — |

- DEF-WIN-HOOKS 的案例照舊：`& .\<p>.exe play` 是 `lease`，`browse --fake` 閒置 299 秒擋、300 秒放行，`mfprobe` 閒置 299 秒擋。
- `git status<CR>& .\<p>.exe browse --fake tests\fixtures\browse` 的判定是 `lease`，不是 `display`。用 `;` 或 LF 分開時，新舊版都是 `lease`。這是多個敘述時原本就有的從嚴判定，不是本任務的改動，也不是放行。

### C：Linux（新版）

| 指令 | 新版 | 舊版 |
|---|---|---|
| `./target/release/<p> test-hls 20` | `display` | 放行 |
| `~/.local/bin/<p>-rc test-hls 20` | `display` | 放行 |
| `tools/headless.sh ./target/release/<p> test-hls 20` | 放行 | — |
| `test-play 20`，沒有加與有加 `tools/headless.sh` | `display`、放行 | — |
| `git status<CR><p> play 80000000` | `lease` | 放行 |
| `git -c core.pager='<p> play 80000000' log` | `lease` | 放行 |
| `git -c 'alias.x=!<p> play 1' x` | `lease` | 放行 |
| `git commit -m '<p> play fix' -- a.md`、`git log --grep '<p> play' -3` | 放行 | — |

### D：hook 出錯時（`main()`）

- 把 `decide()` 換成會丟出例外的函式，從 stdin 送入 hook 的 JSON。
- Linux 與 Windows 分支結果相同：
  - `<p> play 1`、加了 `tools/headless.sh` 的 `test-play`：結束碼 2，擋下。
  - `git status`、`cargo build`：結束碼 0，放行。
- 和合併前不同：
  - 合併前 Linux 出錯時不處理例外，Windows 一律擋下。
  - 現在 2 邊都只擋下可能開視窗或播放的指令。

## 已知限制

- Linux 的 hook 也開始檢查 git 的 `-c`、alias、pager 參數。這是 Linux 的行為改變，A 的 24 個指令不受影響。
- 靜態解析防不了刻意繞過，`tools/nflease.py` 在 Windows 沒有 `fcntl`。這 2 點照 DEF-WIN-HOOKS 的紀錄，不在本任務範圍。
- 沒有驗證：Windows 實機上 hook 的實際判定。

## v0.11.0-rc.1 重測

- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- 在 `release/v0.11.0` 的暫時 worktree 執行：
  - `tools/hooks/test_display_guard.py`：`Ran 65 tests`，`OK`。
  - `tools/hooks/test_hooks_io.py`：`Ran 7 tests`，`OK`。
- `275f2d0f` 到 `cb34ccc1` 之間，`tools/hooks/` 另有 TD-NFLEASE-WIN 與 X1-WIN-T3P-PROBE 的改動。測試數因此從 62 個變成 65 個。
- 判定：PASS。
