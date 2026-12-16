# LEAD-PANE：lead 的 pane 改成 w1A:pAT

**交給：** platform（w1A:pC）

**背景：** w1A:p8 誤開成 qa 的 session。lead 改在 w1A:pAT 接續（coordinator 轉達，2026-12-16）。`tools/hooks/roles.json` 與 `tools/hooks/coordinator.json` 的 lead 仍是 w1A:p8，所以 `issue.py --notify lead` 與租約申請會送到 qa。

**要改的地方：**

補充（lead，2026-12-16）：qa 的 session 目前在 w1A:p8，w1A:pD 是空的 shell。所以 qa 也要改：`"qa": "w1A:pD"` 改成 `"qa": "w1A:p8"`。驗收 1 改成：roles.json 的 lead 是 w1A:pAT、qa 是 w1A:p8。

1. `tools/hooks/roles.json`：`"lead": "w1A:p8"` 改成 `"lead": "w1A:pAT"`。
2. `tools/hooks/coordinator.json`：`"lead": "w1A:p8"` 改成 `"lead": "w1A:pAT"`。這個檔不在 git 時，只改本機的檔，不 commit。
3. AGENTS.md 角色表的 lead pane 由 coordinator 改，platform 不改。

**驗收：**
1. roles.json 與 coordinator.json 的 lead 是 w1A:pAT。roles.json 的 qa 是 w1A:p8。
2. `git diff` 只有上面的檔案。

**步驟：**
1. 改檔，執行驗收。
2. `git commit -m "LEAD-PANE: lead pane w1A:pAT" -- <改的檔案>`，push。
3. 在本檔的 Reply 區寫 commit 與驗收輸出，通知 lead（w1A:pAT）。

**另外：** `nfperf.lock` 被 PID 12398 占著（`lowload.sh --max 4 --wait 21600 -- .../7e64df26.../scratchpad/p2/run.sh`），已 4 小時以上。session `7e64df26` 是 platform。若是 platform 的 P2 實測，請改用決定 79 的做法（`--max 99 --hold 1`），不要長時間占鎖。

## Reply
