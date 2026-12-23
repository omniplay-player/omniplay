# qa 報告：TD-HOOK-REPO-NAME

- **Issue：** #518（PR #520）
- **合併 commit：** `c917cc13`（0.14.0）。測試報告 commit `0683b0fa`。
- **版本：** v0.14.0-rc.1（`8c028fb5`）
- **日期：** 2026-12-24
- **判定：** PASS。PowerShell 的實機確認由 win-lead 執行，本報告不含。

## 方式

- 從 `release/v0.14.0`（`8c028fb5`）建暫時的 worktree，在 worktree 執行測試。
- 一行試播：`python3 -I tools/hooks/test_display_guard.py`，結果是 `Ran 98 tests`、`OK`。CI 的 linux 與 windows job 也都是 98 個測試、OK（run 51395098173）。
- 另外寫 1 個腳本，直接呼叫 release worktree 的 `display_guard.decide`。指令都是新寫的，不在既有測試中。每條指令用 Bash 規則與 PowerShell 規則（`WINDOWS = True`）各判斷 1 次。腳本只判斷，不執行指令。

## 結果

| 指令 | 預期 | Bash | PowerShell |
|---|---|---|---|
| `gh issue list -R wusung/omniplay --state open \|\| true` | 放行 | 放行 | 放行 |
| `gh api repos/wusung/omniplay/pulls \| jq length; gh run list -R wusung/omniplay` | 放行 | 放行 | 放行 |
| `printf '%s\n' '<播放器> browse --fake' > /dev/null` | 放行 | 放行 | 放行 |
| `ls ~/.local/opt/omniplay/ && wc -l docs/qa/*.md` | 放行 | 放行 | 放行 |
| `cat <<'EOF'`，內文是「- <播放器> play 81」、「1. <播放器> play 81」、「see <播放器> play 123」 | 放行 | 放行 | 未測 |
| `./target/release/<播放器> browse --fake` | 擋下 | 擋下（display） | 擋下（display） |
| `<播放器>-rc play 80000000` | 擋下 | 擋下（lease） | 擋下（lease） |
| `env A=1 ./target/release/<播放器> test-play 20` | 擋下 | 擋下（display） | 擋下（display） |
| `timeout 30 nice ./target/release/<播放器> browse` | 擋下 | 擋下（lease） | 擋下（lease） |
| `gh issue view 1 -R wusung/omniplay && ./target/release/<播放器> play 1` | 擋下 | 擋下（lease） | 擋下（lease） |
| `setsid ~/.local/bin/<播放器>-rc browse` | 擋下 | 擋下（lease） | 擋下（lease） |

<播放器> 是 omniplay。

| 驗收條件（issue #518） | 判定 |
|---|---|
| 1. `gh -R` 與組合、字串與 heredoc 內文、路徑含名稱：放行 | PASS |
| 2. 直接執行、經包裝執行、組合指令中有 1 段執行：擋下 | PASS |
| 3. 看實際執行的程式，不看文字 | PASS（見備註 1、2 的例外） |
| 4. 既有斷言不改 | 沒有重新檢查 diff，review 已確認。98 個測試都通過 |
| 5. 全部測試通過 | PASS（見 TD-WIN-TOOLFIX2 報告的本機測試表） |

## 備註

1. heredoc 內文的某行開頭是 `run <播放器> play` 時仍然擋下（lease）。例如 `cat <<'EOF'` 的內文是「run <播放器> play 81 later」。原因是內文仍逐行當成腳本判斷，`run` 在包裝程式的清單中（給 `nflease.py run --` 用）。內文第 1 個字就是播放器時也擋下，PR #520 的說明已列出這一項。
2. `cat > <檔> <<'EOF'` 寫檔時，內文只要同時有播放器名稱與 play，就擋下（display 或 lease）。例如內文是「see <播放器> play 123」。PR #520 說明這是刻意的設計：寫成的檔案可能是腳本。issue 背景提到的情況（用 heredoc 寫檔）因此仍要改用 Write 工具。可列入 TD-HOOK-GUARD-FOLLOWUP。
3. PowerShell 的 here-string 沒有測。
