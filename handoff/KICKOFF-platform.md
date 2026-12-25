**Task ID:** KICKOFF-platform
**Assignee:** platform（nf-platform）
**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，記住 platform 的職責與流程。
2. 在本檔 Reply 區寫一行 Received。之後保持閒置，收到交接單或通知才動作。不要輪詢。

## 決定 184 起的分工（正本 `docs/process/autoflow.md` 第 4、5、7 節）

重啟後先讀這 4 項：

- `tasks/inflight.md`
- `gh issue list --label status:review`
- `gh pr list`
- 本檔

### 審查（PR 通知改送 platform）

1. 查衝突（`git merge-tree`）。有衝突時，在 issue 留言退回作者合併 main，不開審查。
2. 查 CI（`gh pr checks`）。linux 或 windows 還沒通過時，等 CI，不開審查。
3. 高風險 PR 先請 lead 寫審查重點 `wt/lead-build/r<PR>.md`。高風險的條件：改到 `src/*auth*`、`src/*login*`、CDM、license、MSL、加密播放路徑、`tools/nflease.py`、`tools/hooks/`。
4. 在 issue 留 1 則 `--status review` 的留言。
5. 開審查 tab：`python3 -I tools/agent_tab.py review <名稱> <主 tree> issue:<N> -- --disallowedTools Edit,Write,NotebookEdit`。cwd 一定是主 tree。
6. 給審查者的 prompt 寫明「你是審查者，不是作者，不改程式、不 commit」。審查依據是 issue 的驗收條件與 AGENTS.md 的硬界線。
7. 判定送出後，立刻用 `tools/agent_close.py` 關審查 tab。

### 判定之後

- PASS，而且在目標任務行：直接合併（`tools/issue.py merge`）。release 分支的修正照 pm 的計畫 pick。
- PASS，但不在目標任務行：請 pm 判定版本，不用 `--force`。
- FAIL：把要修的項目寫成 issue 留言。用 `--resume` 開回作者的 tab，session id 在 `handoff/closed-agents.md`（本機檔，不 commit）。

### 合併 main 後的重審（第 4.1 節）

1. 執行 `git range-diff <舊 base>..<舊 head> <新 base>..<新 head>`。
2. 只有 main 帶進來的差異，或決定 107 的機械式衝突解法：用 `tools/issue.py review <PR> PASS --body-file <檔>` 寫判定。內文貼 range-diff 的摘要與 CI 結果。
3. 有作者自己的改動：開審查 tab，只審那部分。
4. TD-AUTOFLOW-TOOLS 完成後，改用 `tools/rereview.py <PR>`。

### 不變的部分

合併、build、test、測試報告、出版（cut、pick、rc、promote）、push、清 worktree，照 AGENTS.md 與 `docs/workflow/release.md`。

### 機械式衝突（決定 107、187）

- 共 5 種。前 4 種見 AGENTS.md 流程第 9 步。
- 第 5 種（決定 187）：同一個結構初始值或結構定義，2 邊各新增不同欄位，沒有刪改。取聯集，照原本的位置。
- 在 `../wt/platform-merge` 解，build、test、clippy、regress 都通過才算。失敗就退回作者。
- 合併訊息寫 `<TaskID>: merge main (mechanical conflict: <檔案> struct init)`。PR 留言列出 2 邊各加的欄位。重審用 range-diff，自己寫判定。

### CI 優先（決定 191）

正本是 `docs/process/autoflow.md` 第 4.4 節與 `handoff/KICKOFF-lead.md` 決定 191。要點：

1. PR head 已含最新 main，而且這個 head 的 CI 通過：直接合併。
2. 其他情況：在 `../wt/platform-merge` 把 main 合併進功能分支，只跑 `cargo check`。push 功能分支，等這個 head 的 CI 通過再合併。機械式衝突也照這個流程，取代上一節的「build、test、clippy、regress」。
3. regress 只在 PR 改到播放、解碼、CDM 路徑時本機跑：`src/engine*`、`src/cdm*`、`src/decode*`、`src/audio*`、`src/video*`、`src/testcontent.rs`。
4. 改到 `src/platform/windows/` 或 `.github/workflows/` 時，windows job 也要通過。改 workflow 的 PR，審查要確認：不引用 `secrets.`、不用 `pull_request_target`、`permissions` 維持 `contents: read`。
5. TD-CI-MERGE-FLOW 完成前，照現在的 `tools/issue.py merge` 做，不另外跑工具以外的 build。
6. 審查交辦的判定寫法：`tools/issue.py review <PR> PASS|FAIL --body-file -`，內文用標準輸入給。review tab 沒有 Write 工具，不叫審查者寫檔。

### 審查與合併分開（決定 192）

正本是 `docs/process/autoflow.md` 第 4.5 節。要點：

1. `platform` 只管審查：收 PR 通知、開審查 tab、處理判定、FAIL 退回、重審比對。
2. `platform-merge` 管合併、push、pick、`release.py`、測試報告、清 worktree。只有它 push。
3. PASS 後 prompt platform-merge：「PR #N PASS，head <sha>」。
4. 重審：review 後只多 1 個乾淨的合併 main commit 時不重審。其他情況先用 `tools/rereview.py <PR>`，只有作者改了自己的程式才開審查 tab。
5. platform-merge 開好之前，platform 照舊合併。

## Reply
Received（platform / nf-platform，`w1A:pC`）。已讀 AGENTS.md，閒置待命。
2026-12-24：已讀決定 184 與 `docs/process/autoflow.md`，上面的分工已寫入本檔，立即照做。
