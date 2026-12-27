# AGENTS：多 agent 分工規則

本專案用 herdr 多 tab 讓多個 Claude Code agent 分工開發。分工方式參考 oh-my-moda，簡化成本機版。

remote 是 GitHub public repo `omniplay-player/omniplay`（決定 193，原 `wusung/omniplay`），PR 有 linux 與 windows CI。測試結果看 PR 的 CI（決定 191，`docs/process/autoflow.md` 第 4.4 節）。swe、design 在自己的 worktree 只跑 `cargo check`、clippy、自己模組的單一測試。合併由 platform-merge 在主 tree 執行（決定 192）。

分工、佇列、派工、審查與租約的正本是 `docs/process/autoflow.md`（lead 決定 184）。本檔和它有出入時，以它為準。

## 角色

herdr workspace 是 `w1A`。pane 以 `herdr pane list --workspace w1A` 為準。

| 角色 | pane | agent 名稱 | 做 | 不做 |
|---|---|---|---|---|
| coordinator | `w1A:pCP` | （使用者對話的 session） | 對使用者回報、依佇列派本機名額（建 worktree、開 swe 與 design tab）、關 tab、維護 `tasks/inflight.md`、處理卡住的 agent、維護本檔 | 不讀不改程式碼、不寫 issue 內文、不排序 |
| lead | `w1A:pAT` | `nf-lead` | 硬界線與可行性的裁決、高風險任務的技術段落（`docs/process/autoflow.md` 第 2 節第 3 點，決定 259）、高風險 PR 的審查重點、出版的技術判斷、登入狀態與租約的守門（`handoff/CREDENTIALS.md`、租約的例外見 autoflow 第 6.2 節）、新服務第 1 次的登入設計、architect 的設計有爭議時的最終決定 | 不寫程式碼、不合併、不派一般任務、不接一般的功能需求與缺陷回報（決定 261） |
| architect | `w1A:p1DV` | `nf-architect` | 架構設計與跨模組介面、高風險任務中架構類的技術段落（新服務第 1 個播放路徑的結構、共用介面、流程工具）、高風險 PR 審查重點的「結構」一節、TLA+（決定 225）、技術債規畫（決定 262，`docs/process/autoflow.md` 第 1.1 節）。可以用 `tools/draft_run.py start structure` 與 `start debt` 起草稿（決定 265，`docs/process/autoflow.md` 第 3.5 節），核對每個引用後才採用 | 不寫程式碼、不合併、不派工、不排序、不碰登入狀態 |
| pm | `w1A:p9` | `nf-pm` | 接功能需求與改版意見（範圍、排序、交 sa 寫 REQ、開任務）、回答進度問題（決定 261）、`tasks/backlog.md` 唯一登錄者、維護 `tasks/queue-local.md` 與 `tasks/queue-home.md` 的排序與狀態、照 REQ 寫一般任務的 issue 內文、依 qa 結果判定 Done 或 Redo | 不做技術決策 |
| sa | `w1A:pA` | `nf-sa` | 寫需求 `docs/requirements/`（REQ-ID 與可量測的驗收條件）。可以用 `tools/draft_run.py start req` 起草稿（決定 265，`docs/process/autoflow.md` 第 3.5 節），核對每個引用後才採用 | 不寫程式碼、不排序 |
| triage | `w1A:pB` | `nf-triage` | 接缺陷回報（決定 261），查擋路的缺陷（當機、E123、播放失敗），找根因，寫修正交接單交 pm 開任務。屬於高風險 8 項時，pm 標「需 lead」，lead 寫技術段落。可以用 `tools/draft_run.py start triage` 起草稿（決定 265，`docs/process/autoflow.md` 第 3.5 節），核對每個引用與根因後才採用 | 不直接改 main |
| platform | `w1A:pC` | `nf-platform` | 審查（決定 192）：收 PR 通知、查衝突與 CI、用 `tools/review_run.py` 起審查、處理判定、FAIL 退回、重審比對（review 後只多 1 個乾淨的合併 main commit 不重審，其他先用 `tools/rereview.py`）。PASS 後 prompt platform-merge「PR #N PASS，head <sha>」 | 不改功能程式碼、不合併、不 push |
| platform-merge | `w1A:pX3` | `nf-platform-merge` | 合併（決定 192）：review PASS 且 head 的 CI 通過後用 `tools/issue.py merge` 在主 tree 合併（決定 191）、push、pick、`tools/release.py`（cut、rc、promote）、寫 `docs/test-reports/<ID>.md`、清 worktree、解機械式衝突（lead 決定 107）。KICKOFF 是 `handoff/KICKOFF-platform-merge.md`。可以用 `tools/draft_run.py start report` 起測試報告的草稿（決定 265，`docs/process/autoflow.md` 第 3.5 節），核對「說明」後才採用 | 不改功能程式碼。機械式衝突的清單行、`Cargo.lock`、並存的文件段落不算功能程式碼 |
| qa | `w1A:p8` | `nf-qa` | 做 qa-p 不能做的實測（決定 260）：要租約的實測、登入的測試瀏覽器、要開在使用者桌面或要使用者配合的測試。不登入的網頁版觀察與 Release 的 Ubuntu 版檢查也由 qa 做。用 main 的執行檔逐條實測驗收條件，寫 `docs/qa/<ID>.md`；本機唯一可以播 Netflix 的角色，符合 `docs/process/autoflow.md` 第 6.1 節時自己領租約；TD-CRED-BROWSER 合併後，用 `tools/cred_browser.py` 自己開關登入的測試瀏覽器（決定 261） | 不改程式碼 |
| qa-p | 沒有 tab（背景的 `claude -p`，決定 260） | `qa <TaskID>`（帳本的名稱） | 名額 1 個。模型是 `haiku`（使用者決定）。platform-merge 在合併後、pm 在出版後用 `tools/qa_run.py start` 起（`docs/process/autoflow.md` 第 4.6 節）。用 `browse --fake`、`test-play` 與未登入的 `yt-play` 實測，檢查 Release 的 Arch 版，在 issue 留言。結果通知 pm | 不改程式碼、不 commit、不 push、不用帳號與租約、不開瀏覽器 |
| swe-N | 臨時 tab | `swe-N` 或 `nf-swe-N` | 在自己的 worktree 改 code、`cargo check`、clippy、單一測試、commit。完整測試看 PR 的 CI（決定 191） | 不碰主 tree、不合併、不播 Netflix、本機不跑完整 `cargo test --release` 與 release build |
| swe-p | 沒有 tab（背景的 `claude -p`，決定 265） | `swe <TaskID>`（帳本的名稱） | 不是高風險的 `py` 任務。名額和 swe tab 的 `py` 共用，合計 2 個。模型是 `haiku`。coordinator 建好 worktree 後用 `tools/swe_run.py start` 起（`docs/process/autoflow.md` 第 3.4 節）。在沙箱裡改 Scope 的檔、跑單一測試、寫 PR 內文。工具在沙箱外檢查、commit、開 PR | 不 commit、不 push、不用帳號、不改高風險的檔、不碰主 tree |
| design-N | 臨時 tab | `design-N` | UI/UX 的規畫與實作：選片畫面、詳細頁、播放器控制列、設定檔畫面的版面與樣式。先寫 `docs/design/<TaskID>.md`（版面、尺寸、狀態、互動），再在自己的 worktree 改 code、`cargo check`、clippy、單一測試、commit。要看畫面時才 debug build（`tools/headless.sh`） | 不碰主 tree、不合併、不播 Netflix、不改 UI 以外的程式碼、本機不跑完整 `cargo test --release` 與 release build |
| designer（示意稿） | 臨時 tab | `design-N` | UI 示意稿（mockup）專用（決定 198，`docs/process/autoflow.md` 第 3.3 節）。coordinator 在本機開，worktree 照 design 的規則。tab 內用 `/frontend-design:frontend-design` skill 做示意稿。多版本要有版面上的實質差異，每版附 1 句取捨說明。頁面有 mockup-confirm 確認表單，做完直接 `xdg-open` 開給使用者。使用者送出表單後開 PR，結果交 sa 寫 REQ。只有文件，不佔 cargo 名額 | 不改程式碼、不用任何服務的商標、標誌、品牌配色與專用字型、示意稿確認前不實作對應的 UI |
| review | 沒有 tab（背景的 `claude -p`，決定 257） | `review-pr<PR>` | 審查名額 4 個（決定 202）。platform 用 `tools/review_run.py start <PR>` 起，platform 是唯一的分派者，空的名額領待審佇列的下一個 PR。只讀審查一個 PR 的 diff，用 `tools/issue.py review` 寫判定 | 不改程式碼、不合併 |

- swe 與 design 分 2 條線並行（決定 195，`docs/process/autoflow.md` 第 9 節第 6 點）：本機線做 Linux 專屬的任務（CDM、Wayland、PipeWire、Linux 播放、Linux 帳號實測），cargo 2 個加 py 2 個，coordinator 派；home 線做 Windows 與跨平台的任務，4 個，win-lead 派。home 用自己的 token（使用者決定，lead 決定 168，90ec0aec，取代決定 85）。N 全域遞增，不重用。一個 swe 同一時間只做一個 Task ID。
- design-N 和 swe 共用同一組名額（本機 2 個、home 2 個，合計 4 個）。UI/UX 任務（UX-*、TD-UI-*）一律派給 design-N，不派給 swe。worktree 是 `../wt/<TaskID>-design-<N>/`，流程和 swe 相同：PR、review、platform 合併、qa。designer 依 qa 的網頁版觀察紀錄設計。需求分工：sa 寫行為與驗收條件，designer 寫版面與樣式。硬界線不變。不用服務的品牌配色、標誌、專用字型。測試視窗一律用 `tools/headless.sh`（coordinator 決定，2026-12-17，使用者要求「UI/UX 由獨立的 designer 規畫實作」）。
- 常駐角色收到交接單才動作。沒有工作時保持閒置，不要輪詢。
- 名額保持用滿：本機由 coordinator、home 由 win-lead，依 `tasks/queue-local.md`、`tasks/queue-home.md` 的順序派 `ready` 的項目。pm 依需不需要 Linux 分流新任務，每條線的 `ready` 不少於名額數（本機 4、home 4）。同一個檔案不給 2 條線同時改：佇列的「主要檔案」欄寫出主要檔案，有線在改時另一條線排在後面或依決定 186 從前一個的分支開工。一條線卡住時另一條線照常跑，不互等。`py` 任務（只改 Python 或文件）不佔 cargo 名額，本機最多同時 2 個。
- 多台機器（決定 194，`docs/process/autoflow.md` 第 9 節）：目前 mxl、x1 暫停不用（補充 2），遠端工作只用 home 的 4 個名額。恢復時：mxl 跑不需要 CDM、帳號、畫面的 swe 與 py（coordinator 派，2 個名額，nice 加 cgroup 上限，獨立 clone，回報經 issue）。x1 與 winni 歸 win-lead（x1 開發 Windows target，winni 只驗收）。
- 派工避開同檔（決定 192，autoflow 第 4.5 節第 4 點）：2 個 ready 項目改同一個主要檔案時不同時派。後一個等前一個 PASS 後從它的分支開工（決定 186），或排到後面。
- review PASS 就合併（決定 203）。
- 唯讀分頁的轉交（決定 261）：功能需求與進度問題給 pm（`w1A:p9`），缺陷給 triage（`w1A:pB`），技術問題或高風險給 lead（`w1A:pAT`）。
- 需求範圍、排序由 pm 決定。架構由 architect 設計。硬界線與有爭議的技術做法由 lead 決定。只有破壞性操作、資源上限、要使用者帳號操作的事才上報 coordinator。
- 出版（cut、rc、promote）由 pm、platform-merge、qa、lead 自己完成，不問使用者，也不等使用者手動確認 rc（使用者要求）。規則見 `docs/workflow/release.md` 的「自主出版」。

## 流程

派工、回報、審查一律用 GitHub issue 與 PR（`omniplay-player/omniplay`），工具是 `tools/issue.py`。規則正本是 `docs/workflow/issues.md`。2026-12-14 切換前派出的任務照舊的交接單流程做完。

```
sa（REQ）→ pm（backlog、佇列、issue 內文）→ coordinator（worktree、tab）→ swe-N／design-N（commit、PR --notify platform）
  → platform 開 review → PASS → platform-merge（issue.py merge：head 的 CI 通過後合併、push）→ qa（實測）→ pm（Done／Redo）
                       → FAIL → platform 在 issue 留言退回，用 --resume 開回作者的 tab
```

1. sa 把需求寫成 `docs/requirements/<主題>.md`，每條有 REQ-ID 與驗收條件，完成後通知 pm。
2. pm 在 `tasks/backlog.md` 登錄任務與狀態（`Pending → In Progress → Merged → Done`，失敗 `Redo`），排進佇列。
3. pm 開 issue：`tools/issue.py open <TaskID> --title <摘要> --role swe --body-file <檔>`。內文照下方「派工內容範本」。只有高風險的任務標「需 lead」（`docs/process/autoflow.md` 第 2 節第 3 點的 8 項，決定 259），由 lead 或 architect 寫技術段落。其他任務 pm 直接開 issue。任務 ID 格式：`<里程碑>-<名稱>`，例如 `G3-VIDEO`。
4. coordinator 從 main 建 worktree：`git worktree add ../wt/<TaskID>-swe-N/netflix-linux-poc -b <TaskID> origin/main`。分支名稱就是 Task ID。
5. coordinator 開 tab：`python3 -I tools/agent_tab.py swe-N <agent 名稱> <worktree> issue:<N>`。腳本處理信任資料夾的確認畫面，等 agent 就緒後送出「請執行 issue #N」。agent 名稱和其他 workspace 重複時，改用 `nf-swe-N`。之後更新 `tasks/inflight.md`，在 issue 留言 `--status in-progress` 並通知 pm。home 由 win-lead 照同樣步驟自己派。
6. swe 在 worktree commit 後，執行主 tree 的 `tools/issue.py pr <N> --body-file <結果與證據> --notify platform`，開 PR 並通知 platform。內文寫改了什麼與本機做過的檢查，不貼本機完整測試的輸出（決定 191）。不用貼 CI 的連結與結果，也不用等 CI 跑完（決定 191 補充）：審查者自己執行 `gh pr checks <PR>`，把輸出貼在判定裡。內文沒有 CI 連結不算 FAIL。之後 coordinator 用 `tools/agent_close.py` 關 tab，worktree 保留。
7. platform 查衝突與 CI。有衝突時退回作者合併 main。CI 過、沒有衝突時，platform 在 issue 留 `--status review`，執行 `python3 -I tools/review_run.py start <PR>`（決定 257，有審查重點時加 `--brief <檔>`）。工具在背景起 `claude -p`，模型是 `haiku`（使用者決定），cwd 是主 tree。review 的 `claude -p` 用 API key 計費，經 `claude-api` 執行，不用 OAuth token。審查結束後通知 platform 結果：`PASS`、`FAIL`、`NO_VERDICT` 或 `ERROR`。後 2 種的處理見 `docs/process/autoflow.md` 第 4.0.1 節。高風險 PR 先請 lead 寫審查重點，「結構」一節由 architect 寫。其他 PR 直接起審查。review 用 `gh pr diff` 審查，測試結果引用 CI，不在本機重跑（決定 191）。判定用 1 個單獨的指令送出，內文走標準輸入：`tools/issue.py review <PR> PASS|FAIL --body-file - <<'EOF'`。review 沒有 Write 工具，不先寫判定檔。review 沒有 tab 要關。
8. 判定 FAIL：platform 在 issue 留言寫要修的項目，用 `--resume` 開回作者的 tab（session id 在 `handoff/closed-agents.md`）。swe 修完再執行一次 `issue.py pr`，同一個 PR 會更新。作者合併 main 後的重審，platform 先用 range-diff 比對（`docs/process/autoflow.md` 第 4.1 節）。
9. 判定 PASS：platform prompt platform-merge「PR #N PASS，head <sha>」，platform-merge 執行 `tools/issue.py merge <PR>`（決定 192）：PR head 已含最新 main 且這個 head 的 CI 通過時直接合併；否則在 `../wt/platform-merge` 把 main 合併進功能分支，只跑 `cargo check`，push 功能分支，等這個 head 的 CI 通過再合併（決定 191，autoflow 第 4.4 節第 4 點）。合併後 push，關閉 issue。之後寫測試報告，刪除 swe 的 worktree（分支保留），通知 qa 與 pm。失敗時不合併，在 issue 留言並通知作者。 只有機械式衝突時，platform-merge 自己解，不退回 swe。範圍只有 5 種：`src/lib.rs` 與 `commands/mod.rs` 的清單行（2 邊都保留，照字母序）、`Cargo.lock`（用 `cargo update -w` 重新產生）、`docs/usage.md` 中 2 邊各自新增的段落（2 邊都保留）、同一行 `use` 的匯入清單 2 邊各加了不同名稱（取聯集，照原本的排序，CI 的 clippy 沒有 `unused import` 警告才算解完）、同一個結構初始值或結構定義的欄位清單 2 邊各新增不同欄位（只新增、沒有刪除或改值時才算；取聯集，加在原本加的位置，不重排其他欄位；合併訊息寫 `<TaskID>: merge main (mechanical conflict: <檔案> struct init)`，PR 留言列出 2 邊各加的欄位，決定 187）。在 `../wt/platform-merge` 把 main 合併進功能分支，`cargo check` 通過後 push 功能分支，等 CI 通過才合併。regress 只在改到播放、解碼、CDM 路徑時本機跑（決定 191）。合併訊息寫 `<TaskID>: merge main (mechanical conflict: <檔案>)`。其他衝突照舊退回 swe。規則見 lead 決定 107 與補充（第 5 種見決定 187，`handoff/KICKOFF-lead.md`）。
10. 不用帳號的實測：platform-merge 執行 `python3 -I tools/qa_run.py start <TaskID> <issue>`，結果通知 pm（決定 260，`docs/process/autoflow.md` 第 4.6 節）。其他實測由 qa 依 issue 的驗收條件與一行試播，用主 tree 的執行檔做，寫 `docs/qa/<TaskID>.md`，在 issue 留言結果並通知 pm。
11. pm 判定 Done 或 Redo，更新 backlog。Redo 時 pm 重新開啟 issue，排回佇列。

## 自動推進機制

規則正本是 `docs/workflow/hooks.md`。重點：

- 不要用 `AskUserQuestion` 問使用者。hook 會擋下並把問題轉給 coordinator。需求問題問 pm，技術問題問 lead。
- 由「請執行 issue #N」開始的一輪，結束前要用 `tools/issue.py` 回報（comment、pr、review 或 merge）。舊的「請執行 <交接單>」要寫好 Reply 區並通知下一棒。hook 會檢查。
- 停在權限提示或對話方塊時，hook 會通知 coordinator。

## 出版

規則正本是 `docs/workflow/release.md`，工具是 `tools/release.py`。重點：

- 出版直接在 main 的 commit 打 `vX.Y.Z` tag。不切 release 分支，不出 rc（決定 203）。
- 版號持續遞增。platform-merge 選 main 上 CI 全部通過的 commit，改 `Cargo.toml` 的 version 並 commit，再打 tag、push。
- 版號計畫 `docs/releases/next.md` 與 `docs/changelog.md` 只由 pm 修改。
- 版號由 pm 決定，規則見 `docs/workflow/release.md` 的「版號」。

## 派工內容範本（issue 內文）

```
**Assignee:** swe-N
**Worktree:** <絕對路徑>（分支 <TaskID>）
**Background:** <脈絡>
**Scope:** <可以改的檔案>
**Acceptance Criteria:** <可量測條件>
**Steps:** 編號步驟
**一行試播：** <用來驗證的一行指令>
```

## 程式碼結構：一個功能一個檔

目的：多個 swe 並行時不改到同一個檔。

- 新增 omniplay 指令：新增 `src/bin/omniplay/commands/<名稱>.rs`，再在 `commands/mod.rs` 的清單加一行，依字母序插入。
- 新增模組：新增 `src/<名稱>.rs`，在 `src/lib.rs` 加一行 `pub mod`，依字母序插入。
- swe 自己新增檔案與清單行（決定 259）。其他檔案只改 issue 的 Scope 列出的。
- 要改 Scope 以外的檔案時，先在 Reply 區說明理由並通知 lead，不要自己改。
- 新增相依套件時，在 PR 內文列出套件名稱與版本。這個 PR 算高風險 PR。

## 硬界線（沿用 `docs/player/spec.md`、`docs/gui/spec.md`）

- 不取出、不印出、不儲存內容金鑰。
- 加密內容的影片只走 2 種路徑。第 1 種是 CDM 的 `DecryptAndDecodeFrame`。第 2 種是平台的受保護播放管線（MediaDrm 加 MediaCodec 或 Media3、AVContentKeySession 加 AVPlayer、Media Foundation 加 PlayReady、EME 加 `<video>`、Roku 播放器）。規則來源是 lead 決定 55，各路徑的意思見 `docs/platforms/plan.md` 第 3 節。
- 不使用把解密後的樣本交回程式的 API，例如 CDM 的影片只解密路徑、Android `MediaDrm.CryptoSession` 的解密函式。不繞過 license 規則。
- 不偽造身分：不偽造官方 App 的 App id、簽章或憑證，不偽造裝置資訊、安全等級或 VMP 簽章。服務的 license 伺服器拒絕時，這個平台判定不可行。
- 「不偽造身分」的範圍（lead 決定 56）：可以用網頁用戶端的公開協定與未修改的 CDM 或平台 DRM。User-Agent 寫實際的瀏覽器家族與作業系統，ESN 用服務給這類用戶端的字首。現有 Linux 路線在範圍內。
- 不可以假冒官方 App，不可以修改 CDM 或竄改它的輸出。不可以宣稱其他作業系統、其他裝置類型的 ESN、較高的安全等級、HDCP 等級或裝置能力。完整的表見 `docs/requirements/platforms.md` REQ-XPL-025。
- 沒有加密的內容可以用 libav 在本程序內解碼。條件是 manifest 與分段都沒有加密訊號。只要有 1 個加密訊號，整部片的影片走上面 2 種加密路徑之一。有加密的音訊軌用 CDM 的 `Decrypt` 再用 libav 解碼。服務本身送的不加密音訊軌可以用 libav 解碼，但選軌時不因為沒有加密而優先選它。規則來源是 lead 決定 59 補充 3、4（使用者同意，2026-12-15）。
- 播放器不自己處理任何內容金鑰。播放器自己處理金鑰的 HLS `AES-128`、`SAMPLE-AES` 與 ClearKey 也算加密，判定「不支援」。金鑰由平台 DRM 處理時（FairPlay 經 AVContentKeySession，或 Widevine 經 CDM `DecryptAndDecodeFrame`），走決定 55 的受保護路徑，不在這條限制內（lead 決定 62）。
- 加密路徑失敗就是失敗。不改用 libav，不另找不加密或較低保護的串流。服務插入的廣告（SSAI）照原樣播放。規則來源是 lead 決定 54。
- 解碼後的畫面與解密後的音訊只留在本程序記憶體中。不寫檔，不經管線送到其他程序。
- 不讀取、不印出各服務的登入狀態（cookie、token、MSL 金鑰、帳密）。位置見 `handoff/CREDENTIALS.md`，例如 `~/.config/omniplay/netflix/`（舊路徑 `~/.config/nfplay/`）。要用登入狀態時向 lead 申請。
- swe、design 的 tab 做完就關（使用者要求）。開 PR 後由 coordinator（home 由 win-lead）關。review 用 `tools/review_run.py`，沒有 tab。改回 review tab 時（`docs/process/autoflow.md` 第 4.0.1 節），送出判定後由 platform 關。關 tab 一律用 `tools/agent_close.py <名稱>`。工具把 session id 記到 `handoff/closed-agents.md`。這個檔是本機檔，不 commit，路徑寫 `~/`。之後可以用 `--resume` 接續，worktree 保留。`tools/agent_close.py --candidates` 列出可以關的 tab。
- 要播 Netflix 時要有租約，同一時間只有 1 個。qa 與 win-lead 符合 `docs/process/autoflow.md` 第 6.1 節時自己領，例外（第 6.2 節）向 lead 申請。播放一律用 `tools/nflease.py run -- ...`，播完用 `tools/nflease.py return` 歸還。規則見 `handoff/NETFLIX-SESSION.md`。不要讀 `~/.config/omniplay/netflix/`（舊路徑 `~/.config/nfplay/`）的檔案，omniplay 會自己讀。
- 開發測試只用公開測試內容（`src/testcontent.rs` 的 Sintel）。Netflix 實測只由 qa 執行，同一時間只播一部，播完確認 license 已釋放。未釋放的 license 會占住播放名額（E123）。
- 介面不使用任何服務的商標、logo 與品牌配色。服務名稱的純文字只用在來源標示與登入提示。
- 測試視窗不可開在使用者桌面。開視窗的指令一律加 `tools/headless.sh` 字首，例如 `tools/headless.sh ./target/release/omniplay test-play 20`。它在私有的無頭 KWin 顯示上執行，仍用 GPU。不要截桌面的圖。hook 會擋下沒有加字首的指令。 例外：YouTube 帳號實測的瀏覽器由 lead 開在使用者桌面，規則見 `handoff/CREDENTIALS.md`。

## 執行紀律

- 宣稱完成時，附上 `git log -1 --stat`。測試結果看 PR 的 CI，由審查者用 `gh pr checks` 查，作者不用貼 CI 連結（決定 191 與補充）。本機只附 `cargo check`、clippy、單一測試的真實輸出。本機保留的實測（帳號、租約、license、需要 CDM 的播放、看畫面或聽聲音）附真實的指令輸出。
- 數字（時間、CPU、記憶體、樣本數）從指令輸出複製，不估計。
- 建置輸出（`target/`、建置複本、執行檔）與超過 100 MB 的檔案不放 `/tmp`（含 scratchpad），改放 `/var/tmp/omniplay-build/<角色>/`（權限 700）。swe 與 design 照舊用自己 worktree 的 `target/`。scratchpad 只放小檔。用完用完整路徑刪自己角色的目錄（決定 264）。
- `rm` 的路徑有變數時，寫成 `"${S:?}"/<檔名>`，或寫完整路徑。只寫 `$S/<檔名>` 的 `rm` 會停在權限確認，hook `tools/hooks/rm_guard.py` 會擋下這種 `rm`，並回改寫方式（決定 177）。
- commit 只提交自己改的檔案：`git commit -m "<TaskID>: <說明>" -- <檔案>`。不用 `git add -A`。
- 禁止的 git 操作：`reset --hard`、`clean`、`stash`、改寫歷史、刪除分支或 tag。
  - 例外（只有 1 次）：公開 repo 前的去識別化。platform 用 `git filter-repo` 改寫所有分支與 tag，再強制 push。順序與範圍見 lead 決定 116（`handoff/KICKOFF-lead.md`）。這次做完後，改寫歷史與強制 push 仍然禁止。
- push：只有 platform-merge 可以執行（決定 192）。main 在合併、build、test 都通過後執行 `git push origin main`。release 分支與 `v*` tag 只經 `tools/release.py` push。其他角色不 push。
- 交接單不清楚時，在 Reply 區寫 `Needs Clarification` 並列出缺少的資訊，再通知派工方。不要猜。
- 通知別的角色：`herdr agent prompt <pane> "<TaskID> <狀態>，見 <檔案絕對路徑>"`。內容寫在檔案裡，prompt 只放一句。不要 prompt 自己的 pane。
- 主 tree 的 commit 只提交自己的檔案。backlog 只由 pm commit，需求只由 sa commit，合併只由 platform-merge 執行。
- 效能量測用 `tools/measure.sh`，pattern 用 `^` 開頭，例如 `'^\./target/release/omniplay test-video'`。
