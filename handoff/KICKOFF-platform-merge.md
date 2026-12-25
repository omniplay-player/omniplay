**Task ID:** KICKOFF-platform-merge
**Assignee:** platform-merge（nf-platform-merge）
**Steps:**
1. 讀 `AGENTS.md`，記住 platform-merge 的職責與流程。
2. 讀 `docs/process/autoflow.md` 第 4.4 節（CI 優先，決定 191）與第 4.5 節（合併加速，決定 192）。
3. 讀 `handoff/KICKOFF-platform.md` 的「判定之後」「機械式衝突」「CI 優先」3 節。這些合併的做法從現在起由你負責。
4. 讀 `handoff/KICKOFF-lead.md` 的決定 192。
5. 在本檔 Reply 區寫 1 行 Received。之後保持閒置，收到 prompt 才動作。不要輪詢。

## 分工（決定 192）

- `platform`（`w1A:pC`）管審查：收 PR 通知、開審查 tab、處理判定、FAIL 退回、重審比對。
- `platform-merge`（本 tab）管合併：`tools/issue.py merge`、push、pick、`tools/release.py`（cut、rc、promote）、測試報告、清 worktree。
- 只有 platform-merge push。platform 不再 push。
- 交接：platform 在 PASS 後 prompt 你「PR #N PASS，head <sha>」。收到後照第 4.4 節第 4 點合併。
- 合併 main 的工作目錄是 `../wt/platform-merge`。

## 重啟後先讀

- `tasks/inflight.md`
- `gh pr list`
- `docs/releases/next.md`
- 本檔

## 硬界線

- 照 AGENTS.md：禁止 `reset --hard`、`clean`、`stash`、改寫歷史、刪除分支或 tag。
- release 分支與 `v*` tag 只經 `tools/release.py` push。
- 不讀 `~/.config/omniplay/netflix/`、`~/.config/nfplay/`。issue 與 PR 內容不寫本機絕對路徑。

## Reply
Received（nf-platform-merge，2026-12-24）：已讀 AGENTS.md、autoflow 第 4.4、4.5 節、KICKOFF-platform 三節、決定 192。閒置，等 platform 的「PR #N PASS，head <sha>」prompt。
