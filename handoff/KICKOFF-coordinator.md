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
   - `handoff/closed-agents.md` 是本機檔（`tools/agent_close.py` 寫，存 `--resume` 用的 session id），不 commit（TD-CLOSED-AGENTS-LOCAL）。
3. 建 worktree：`git fetch origin`，再執行 `git worktree add ../wt/<TaskID>-<swe|design>-N/netflix-linux-poc -b <TaskID> origin/main`。
   - 前提 PR 已 review PASS、還沒合併時，基底改用 `origin/<前提分支>`（決定 186，autoflow 第 4.3 節）。在 issue 留言寫明基底，並提醒作者：前提合併後先合併 `origin/main` 再開 PR。
4. 拿掉上游：`git branch --unset-upstream <TaskID>`。
5. 開 tab：`python3 -I tools/agent_tab.py <swe|design>-N <swe|design>-N <worktree 絕對路徑> issue:<N>`。
6. 對新 tab 補 1 句：開 PR 時用 `--notify platform`（TD-AUTOFLOW-TOOLS 合併後不用補）；本機只跑 `cargo check`、clippy、自己模組的單一測試，看畫面才 debug build，不跑完整 `cargo test --release` 與 release build；PR 內文不用貼 CI 連結、不用等 CI 跑完，開 PR 就結束（決定 191 補充）；target 只放在 worktree 內（決定 191，autoflow 第 4.4 節）。
   - 另外重申（lead）：會開視窗或出聲的指令一律經主 tree 的 `tools/headless.sh` 執行。
   - 不可改寫成腳本檔繞過 hook。只有 hook 誤判改程式的 heredoc 時，才可以改用腳本檔。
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

### home 的租約票（lead，2026-12-24）

- win-lead 申請 home 票、符合 `docs/process/autoflow.md` 第 6.1 節時，coordinator 直接發：`python3 -I tools/nflease.py grant <TaskID> <pane> --machine home --minutes N`（N ≤ 30）。
- 不符合 6.1（超過 30 分鐘、要使用者操作、出現 E123 等）時轉給 lead。
- PR #590 已於 2026-12-24 合併：home 票由 coordinator 直接發。
- 決定 189：試播失敗重試不排隊，直接再發。
- home 看不到 w1A，win-lead 的申請寫在 issue（目前是 #534）。coordinator 回 win-lead 用 `herdr --machine home agent prompt w3:pA "<訊息>"`。

### Windows 線優先（決定 189）

- 本機名額有空時，可以派 pm 標示「不需要 Windows 實機」的 Windows 項目，排在 UX-MERGED-* 前面。

### mxl（決定 194，autoflow 第 9 節）

- **暫停（決定 194 補充 2，使用者指示）：mxl、x1 先不用，不派工、不再安裝。mxl 已裝的 rustup、clone、2 個 worktree（swe-307、swe-308 未開 tab）留著不動。以下是恢復時的做法。**
- 恢復時照第 9 節第 3 點：mxl 不做 GitHub 操作。coordinator 用 scp 傳 TASK.md 與 RULES.md（草稿在 scratchpad 的 mxl/），讀回 REPORT.md 代貼 issue，`git fetch ssh://mxl/<worktree> <分支>:<分支>` 取回後在本機 `issue.py pr`。

- 名額 2（swe、py，不需要 CDM、帳號、畫面）。mxl load 超過 48 不開新的。
- clone：mxl 的 `~/Projects/omniplay/omniplay`。worktree 放 `~/Projects/omniplay/wt/<TaskID>-swe-N/`。
- cargo 一律 `systemd-run --user --scope -p CPUQuota=800% -p MemoryMax=32G nice -n 19`，`CARGO_BUILD_JOBS=8`。做完清 target。
- 開 tab：`herdr --machine mxl ...`（`agent_tab.py` 還不支援 mxl）。開好後背景等 tab 閒置，看 PR 開了就通知 platform、關 tab。
- swe 開 PR 用預設的 `--notify platform`（`--notify none` 要等 TD-ISSUE-NOTIFY-NONE #670 合併）。mxl 看不到 w1A，通知可能送不到，coordinator 看到 PR 開了要自己通知 platform。
- 前提（2026-12-24 未完成）：使用者在 mxl 裝 apt 套件、設好 gh（fine-grained token，之後 `gh auth setup-git`）。mxl 的 claude 已可用。py 任務只需要 gh。
- 待開：swe-307（TD-CI-RELEASE-LINUX #655）、swe-308（TD-MERGE-QUEUE #666），worktree 已建在 mxl，基底 origin/TD-LINUX-PKG。

- 決定 198（autoflow 第 3.3 節）：UI 示意稿任務（例如 UX-MOCKUP-YT）不派一般 design。開專用的 designer tab（`design-N`，worktree 照 design 規則），prompt 寫明：用 `/frontend-design:frontend-design` skill、多版本要有版面上的實質差異、每版 1 句取捨、mockup-confirm 表單、做完直接 `xdg-open`、不用服務品牌。不佔 cargo 名額。
- YouTube 使用者動手清單（U1、U2）：`wt/lead-build/yt-user-U1-U2.md`，peer 轉交。使用者回「U1 完成」「U2 完成」時通知 lead。

- DEF-CARD-RELOGIN-LATE #704 派工前（lead，`wt/lead-build/platform-696-note.md` 最後一段）：先 `git fetch`，再跑 `git merge-base --is-ancestor origin/DEF-CARD-RELOGIN origin/DEF-SEARCH-RELOGIN-MSG`。結束碼 0：基底 `origin/DEF-SEARCH-RELOGIN-MSG`。不是 0（含分支不存在）：基底 `origin/DEF-CARD-RELOGIN`。

- Y-PLAY-WIRE（lead，`wt/lead-build/yt-next-steps.md` 第 1 節）：pm 登錄後派。基底 `origin/Y-PLAY`，建 worktree 後在 worktree 內 `git merge origin/Y-PLAY-SABR`（衝突只會在 `src/lib.rs` 的清單行），再開 tab。

- Y-UI-WATCH（lead，`wt/lead-build/y-catalog-next-tech.md` 第 2 節，派前不用問 lead）：前提 Y-UI、Y-CATALOG-NEXT、Y-PLAY-WIRE 都 PASS。
  - 3 個都已合併進 main：基底 `origin/main`。
  - 有沒合併的：基底 `origin/Y-UI`，worktree 內依序 `git merge origin/Y-CATALOG-NEXT`、`git merge origin/Y-PLAY-WIRE`。衝突只在清單行：交 swe 照機械式處理（2 邊都保留）。有其他衝突：先問 lead，不要讓 swe 自己解。

- `browse.rs` 的任務（lead r716，決定 192 第 4 點的缺口）：派 Y-UI-WATCH 等改 `browse.rs` 的任務時，開工分支要含當時 `browse.rs` 鏈的最後 1 個分支（2026-12-25 是 `origin/UX-WINDOW-STATE`）。派前用 `git merge-base --is-ancestor` 確認。

## 安全規則

- 不索取、不轉述、不記錄登入資料、cookie、token、email、內容金鑰。
- 不讀 `~/.config/omniplay/netflix/`、`~/.config/nfplay/`。
- commit 作者一律是 `wusung <wusung@users.noreply.github.com>`（repo 本地設定）。
- 不選付費的 usage credits。花錢的選項先問使用者。

## Reply

- 2026-12-24 coordinator：Received（決定 184）。
