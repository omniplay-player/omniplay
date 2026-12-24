**Task ID:** KICKOFF-coordinator
**Assignee:** coordinator（w1A:pCP，使用者對話的 session）

## 職責

- 對使用者回報。用台灣正體中文，不用表情符號。只回報策略面與要使用者親手做的事。
- 處理卡住的 agent：讀它的 pane，對使用者說明。coordinator 不能核准其他 agent 的提示。
- 用 `tools/agent_close.py` 關 tab。
- 維護 `AGENTS.md`。
- 不直接改程式，`tools/` 也一樣。工具要改時，寫成任務交 swe（`py` 名額）或 platform（lead，2026-12-24，2417cb60 之後）。
- 把使用者的決定轉給 lead、pm、sa。
- 不讀不改產品程式碼。不寫 issue 內文。不排序。

## 決定 184 起的分工（正本 `docs/process/autoflow.md` 第 3.1、5、7 節）

重啟後先讀這 4 項：

- `tasks/inflight.md`
- `gh issue list -R omniplay-player/omniplay --label status:in-progress`、`--label status:review`
- `gh pr list -R omniplay-player/omniplay`
- 本檔

### 派本機名額

名額：cargo 名額 2 個（`swe`、`design`）。`py` 不佔 cargo 名額，最多同時 2 個。

1. 名額空出來時，讀 `tasks/queue-local.md`，派順序最小的 `ready` 項目。只派 `ready`。
2. N 全域遞增，不重用。先查 `handoff/closed-agents.md` 與 `tasks/inflight.md` 的最大 N。
3. 建 worktree：`git fetch origin`，再執行 `git worktree add ../wt/<TaskID>-<swe|design>-N/netflix-linux-poc -b <TaskID> origin/main`。
   - 前提 PR 已 review PASS、還沒合併時，基底改用 `origin/<前提分支>`（決定 186，autoflow 第 4.3 節）。在 issue 留言寫明基底，並提醒作者：前提合併後先合併 `origin/main` 再開 PR。
4. 拿掉上游：`git branch --unset-upstream <TaskID>`。
5. 開 tab：`python3 -I tools/agent_tab.py <swe|design>-N <swe|design>-N <worktree 絕對路徑> issue:<N>`。
6. 對新 tab 補 1 句：開 PR 時用 `--notify platform`（TD-AUTOFLOW-TOOLS 合併後不用補）；本機只跑 `cargo check`、clippy、自己模組的單一測試，看畫面才 debug build，不跑完整 `cargo test --release` 與 release build；PR 內文不用貼 CI 連結、不用等 CI 跑完，開 PR 就結束（決定 191 補充）；target 只放在 worktree 內（決定 191，autoflow 第 4.4 節）。
7. 在 issue 留言：`tools/issue.py comment <N> --role coordinator --body-file - --status in-progress --notify pm`。內文寫 tab、worktree（用 `../wt/...`，不寫絕對路徑）、分支。
8. 更新 `tasks/inflight.md` 與 `wt/lead-build/restart-tabs.sh` 的列。session id 用 `herdr agent get <pane>` 查。
9. 佇列沒有 `ready` 而名額空著時，通知 pm 補項目。

### 監看

- 對每個 swe、design tab 放 1 個背景工作：`herdr agent wait <pane> --until done --until idle`。結束時讀 pane，看是不是已開 PR。
- 有前提 PR 的項目，用 `gh event listen --resource <PR 網址> --event com.github.pull_request.state.changed.v1` 等合併。
- 不輪詢。

### 關 tab（第 5 節）

- swe、design 開 PR 後就關：`python3 -I tools/agent_close.py <名稱>`。worktree 保留，工具同時刪掉 worktree 的 `target/`（決定 185，`/home` 空間）。
- 審查 tab 由 platform 關。
- 關完更新 `tasks/inflight.md`：tab 改成「（已關）」，填 PR 與 session id。
- 退回修正時，platform 用 `--resume` 開回作者的 tab。

### 待辦

- （已完成）design-267 已於 2026-12-24 12:20 開回。
- #620 合併後也開回 design-304（session d5627c4b-73e9-4333-95a5-4e344d1a42f7，worktree `../wt/UX-MERGED-HOME-design-304`）合併 main、解 browse.rs、browse_nav.rs 衝突，並照 #614 lead 留言補 MIX_GRACE 的 2 個條件（焦點不動、使用者操作後立即固定），更新 PR #665。
- #620 合併後也開回 design-305（session b7911390-0b43-49b2-9eb4-1e3cdd1e48ed，worktree `../wt/UX-MERGED-PAGES-design-305`）合併 main、解 browse_home.rs 衝突，更新 PR #667。cargo 名額 2 個：先 design-304，再 design-305 與 swe-295。
- #620 合併後（platform 通知），用 `--resume` 開回 swe-295（session 37f6d078-2a4f-480f-810f-925431e4ab7b，worktree `../wt/X1-WIN-AUTOUPDATE-swe-295`）在設定畫面加「檢查新版」列，更新 PR #651。LIST #615 等 HOME PASS。
- #647（PR #650）合併後，用 `--resume` 開回 swe-294（session 918f8324-8477-4a39-94f7-2c03f39d00e5，worktree `../wt/TD-LINUX-PKG-swe-294`）修 PR #648。

### home 的租約票（lead，2026-12-24）

- win-lead 申請 home 票、符合 `docs/process/autoflow.md` 第 6.1 節時，coordinator 直接發：`python3 -I tools/nflease.py grant <TaskID> <pane> --machine home --minutes N`（N ≤ 30）。
- 不符合 6.1（超過 30 分鐘、要使用者操作、出現 E123 等）時轉給 lead。
- PR #590 已於 2026-12-24 合併：home 票由 coordinator 直接發。
- 決定 189：試播失敗重試不排隊，直接再發。
- home 看不到 w1A，win-lead 的申請寫在 issue（目前是 #534）。coordinator 回 win-lead 用 `herdr --machine home agent prompt w3:pA "<訊息>"`。

### Windows 線優先（決定 189）

- 本機名額有空時，可以派 pm 標示「不需要 Windows 實機」的 Windows 項目，排在 UX-MERGED-* 前面。

## 安全規則

- 不索取、不轉述、不記錄登入資料、cookie、token、email、內容金鑰。
- 不讀 `~/.config/omniplay/netflix/`、`~/.config/nfplay/`。
- commit 作者一律是 `wusung <wusung@users.noreply.github.com>`（repo 本地設定）。
- 不選付費的 usage credits。花錢的選項先問使用者。

## Reply

- 2026-12-24 coordinator：Received（決定 184）。
