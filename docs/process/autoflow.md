# 持續自動推進：分工與佇列（lead 決定 184）

來源：使用者要求「任何機器都不能因為等 lead 而閒置」，並核准拆分 lead 的工作（2026-12-24，經 coordinator 的查詢 session 轉達）。本檔是流程的正本。和 `AGENTS.md` 的「流程」有出入時，以本檔為準。`AGENTS.md` 由 coordinator 同步。

## 1. 分工

| 工作 | 改前 | 改後 |
|---|---|---|
| 技術決策、硬界線的裁決 | lead | lead（不變） |
| 佇列與排序 | pm 排 backlog，lead 逐一派 | pm 維護 `tasks/queue-local.md`、`tasks/queue-home.md` |
| issue 內文 | lead | 一般任務由 pm 照 REQ 寫。標「需 lead」的任務由 lead 寫技術段落 |
| 本機派工（worktree、開 tab） | lead | coordinator |
| home 派工 | lead 逐一 prompt win-lead | win-lead 自己從 `tasks/queue-home.md` 接 |
| 開審查 tab、處理判定 | lead | platform |
| 合併 main 後的重審 | 開完整審查 tab | platform 用 range-diff 比對，只有非預期差異才開審查 tab |
| 租約 | lead 逐一核准 | 符合第 6 節的條件時自己領。例外才找 lead |
| 交辦狀態 | lead 的對話記憶 | `tasks/inflight.md`（coordinator 維護）與 GitHub issue 的標籤 |

lead 保留的工作：

- 技術決策，「需 lead」任務的技術段落。
- 高風險 PR 的審查重點（第 4 節）。
- 出版的技術判斷。
- 登入資料與帳號安全，租約例外。

## 2. 佇列

檔案：`tasks/queue-local.md`（本機）、`tasks/queue-home.md`（home）。pm 維護排序，sa 補 REQ，lead 補技術前提。

每項 1 列，欄位：

| 欄位 | 內容 |
|---|---|
| 順序 | 數字，小的先做 |
| TaskID | 和 backlog 相同 |
| 角色 | `swe`、`design`、`py`（只改 Python 或文件，不佔 cargo 名額） |
| 狀態 | `ready`（issue 已開、內文齊全、前提滿足）、`blocked: <原因>`、`需 lead` |
| issue | 編號 |
| 前提 | 要先合併的 PR 或任務 |

規則：

1. 只有 `ready` 的項目可以派。
2. 每個佇列至少保持 2 個 `ready`。少於 2 個時，pm 補項目。缺技術段落時，pm 通知 lead。
3. 下面的任務標「需 lead」：
   - 新的服務請求或協定。
   - 改到 DRM、license、登入資料。
   - 新增模組或相依套件。
   - 改到硬界線列出的行為。
4. 其他任務由 pm 照 REQ 的驗收條件寫 issue 內文（`AGENTS.md` 的派工內容範本）。
5. 0.x 的修正（release 分支要 pick 的）排在最前面。

## 3. 派工

### 3.1 本機（coordinator）

名額：cargo 名額 2 個（`swe`、`design`）。`py` 不佔 cargo 名額，最多同時 2 個。

1. 監看 herdr 的 idle 與 tab 關閉事件。名額空出來、佇列有 `ready` 的項目時，派第 1 個。
2. 派工步驟和 `AGENTS.md` 流程第 4、5 步相同：`git worktree add`、`tools/agent_tab.py`。N 全域遞增。
3. 更新 `tasks/inflight.md`，在 issue 留言 `--status in-progress`，通知 pm。

### 3.2 home（win-lead）

1. win-lead 做完 1 項就從 `tasks/queue-home.md` 接下一項，不等 lead。
2. win-lead 可以自己開 swe tab、建 worktree。名額 4 個（決定 170）。
3. Windows 專屬的後續任務（`X1-*`），win-lead 可以自己寫 issue 內文，再請 pm 登錄。技術上有疑問時問 lead。
4. PR 照常用 `tools/issue.py pr <N> --notify platform`。

## 4. 審查與合併（platform）

1. swe、design 開 PR 時用 `--notify platform`，不再通知 lead。
2. platform 收到後檢查：
   - 和 main 有衝突：退回作者合併 main，不開審查。
   - CI 還沒過：等 CI，不開審查。
3. CI 過、沒有衝突時，platform 開審查 tab（cwd 是主 tree）。審查依據是 issue 的驗收條件與 `AGENTS.md` 的硬界線。
4. 高風險 PR 先請 lead 寫審查重點 `wt/lead-build/r<PR>.md`，再開審查。高風險的條件：改到登入與換新（`src/*auth*`、`src/*login*`）、CDM、license、MSL、播放的加密路徑、`tools/nflease.py`、`tools/hooks/`。
5. 開審查 tab 前，issue 的最後狀態要是 `review`（先留 1 則 `--status review` 的留言）。給審查者的 prompt 寫明「你是審查者，不是作者，不改程式、不 commit」。
6. 判定 PASS 且在目標任務行：platform 直接合併（`tools/issue.py merge`）。release 分支的修正照 pm 的計畫 pick。
7. 判定 FAIL：platform 把要修的項目寫成 issue 留言，用 `--resume` 開回作者的 tab（session id 在 `handoff/closed-agents.md`）。
8. 判定送出後，platform 立刻用 `tools/agent_close.py` 關審查 tab。

### 4.1 合併 main 後的重審

作者合併 main 後，PR head 變了，`issue.py merge` 要求新的審查。platform 先用比對代替審查 tab：

```
git range-diff <舊 base>..<舊 head> <新 base>..<新 head>
```

- 只有 main 帶進來的差異，或決定 107 的機械式衝突解法：platform 用 `tools/issue.py review <PR> PASS --body-file -` 寫判定，內文貼 range-diff 的輸出摘要與 CI 結果。
- 有其他差異（作者改了自己的程式）：開審查 tab，只審那部分。
- 之後由 TD-AUTOFLOW-TOOLS 做成 `tools/rereview.py`。

### 4.2 合併的節流（決定 186）

1. 只改 `tools/`、`docs/`、`tasks/`、`handoff/` 的 PR：不跑 `cargo build`、`cargo test`、`tools/regress.sh`，只跑 `python3 -m unittest`（有改 Python 時）與 CI。
2. regress 一律用 `tools/lowload.sh --max 99 --hold 1`（決定 79），不長時間等低負載。
3. 0.x 修正（要 pick 的）先合併，其他照 PR 的編號順序。

### 4.3 以前提分支為基底先開工（決定 186）

前提 PR 已 review PASS 時，後續任務可以用前提的分支為基底開工，不等前提合併：

1. 開分支：`git worktree add ... -b <TaskID> origin/<前提分支>`。
2. 前提合併到 main 後，作者把最新 `origin/main` 合併進來，再開 PR。開 PR 時和 main 沒有衝突。
3. 前提 PR 還沒 PASS 時，不用它當基底。改的檔案不同時，直接從 `origin/main` 開工，後合併的一方解衝突。

### 4.4 CI 優先（決定 191）

使用者的原則：CI/CD 盡量在 GitHub Actions 跑。本機留給必須真的播放的測試。

1. 測試結果的依據是 PR 的 CI（linux job 必過；改到 `src/platform/windows/` 或 `.github/workflows/` 時 windows job 也必過）。
2. swe、design 在本機只做：
   - `cargo check`、`cargo clippy`。
   - 自己改的模組的單一測試（`cargo test <名稱>`，debug）。
   - 要執行程式看畫面時，才做 debug build（`tools/headless.sh`）。
   - 不在本機跑完整的 `cargo test --release` 與 release build。PR 內文不用貼 CI 的連結與結果（決定 191 補充）：審查者自己執行 `gh pr checks <PR>`，把輸出貼在判定裡。內文沒有 CI 連結不算 FAIL。
3. review 引用 CI 結果，不在本機重跑。
4. platform 合併：
   - PR head 已含最新 main，且這個 head 的 CI 通過：直接合併。
   - 否則在 `../wt/platform-merge` 把 main 合併進功能分支，只跑 `cargo check`，push 功能分支，等這個 head 的 CI 通過再合併。機械式衝突的解法也照這個流程。
   - 只有改到播放、解碼、CDM 路徑的 PR（`src/engine*`、`src/cdm*`、`src/decode*`、`src/audio*`、`src/video*`、`src/testcontent.rs`）才在本機跑 regress。
   - `tools/issue.py merge` 改成這個流程之前（TD-CI-MERGE-FLOW），照現在的工具做，但不另外跑工具以外的 build。
5. 本機保留：
   - 需要 Netflix 或 Disney+ 帳號、租約、license 的實測。
   - 需要 CDM 的播放（Sintel 的 `test-play`、`test-audio`，regress 的這 2 項）。
   - 要看畫面或聽聲音的檢查。
6. rc 與正式版的執行檔：TD-CI-ARCH-BUILD 完成後，`tools/release.py` 從 tag commit 的 CI artifact 下載（做法同 #628），不在本機 build。完成前照現在的做法。
7. CI 的限制（public repo）：
   - workflow 不引用 `secrets.`，不用 `pull_request_target`，`permissions` 維持 `contents: read`。
   - 不下載 CDM，不連任何串流服務，不放需要帳號的測試。
   - log 與 artifact 不可以有 cookie、token、ESN、license 資料。
8. `cargo fmt --check` 暫不加：現在有 5323 處格式差異，一次格式化會讓所有開著的分支衝突。等 lead 另定時機。

### 4.5 合併加速（決定 192）

1. 不用 GitHub auto-merge 與 branch protection（理由見決定 192）。
2. 重審：review 後只多 1 個乾淨的合併 main commit 時不重審（#632 驗收 3）。其他情況先用 `tools/rereview.py`，只有作者改了自己的程式才開審查 tab。
3. 分工：`platform` 管審查，`platform-merge` 管合併、push、pick、出版。只有 `platform-merge` push。PASS 後 platform prompt platform-merge「PR #N PASS，head <sha>」。
4. 派工避開同檔：2 個 ready 項目改同一個主要檔案時不同時派，後一個依第 4.3 節從前一個的分支開工，或排到後面。

## 5. tab 的生命週期

1. 審查 tab：判定送出後立刻關（platform）。
2. swe、design tab：開 PR 後就關（作者的最後 1 步是 `issue.py pr`，之後由 coordinator 或 win-lead 關）。worktree 保留，coordinator 同時刪掉它的 `target/`（決定 185）。
3. 退回修正時，用 `--resume` 開回原本的 tab。
4. 關 tab 一律用 `tools/agent_close.py`。沒有 agent 名稱時，先把 session id 記進 `handoff/closed-agents.md`，再用精確的 tab id 關。

## 6. 租約

### 6.1 可以自己領的條件

qa（本機）與 win-lead（home）符合全部條件時，可以自己領租約，不用等 lead：

1. 這個服務目前沒有人持有租約（`tools/nflease.py status`）。
2. 用途是 issue 驗收條件或 rc 驗收計畫中的項目。
3. 時間 30 分鐘以內。
4. 播放時，同一時間只播 1 部。正片只選沒有進度的。播之前記下片子 id。
5. 不切換設定檔，不輸入 PIN，不重新登入，不改帳號設定。
6. home 開視窗或播放前，前景閒置 5 分鐘以上。
7. 播完確認 `license released`，沒有 E123。

領租約的方式：

- 本機的 qa：用 `nflease.py grant --self`。
- home 的 win-lead：租約紀錄只存在本機（決定 151），home 執行不到。win-lead 向 coordinator 申請，coordinator 用 `grant <TaskID> <home pane> --machine home` 代發，條件相同。
- TD-AUTOFLOW-TOOLS 合併前，照舊向 lead 申請。lead 符合條件就直接發，不追問。

### 6.2 例外（找 lead）

- 超過 30 分鐘，或要同時用 2 個服務。
- 要使用者操作：登入、PIN、切換設定檔、重新登入。
- 540p 以上的設定檔嘗試，改安全等級或 HDCP 等級的實驗。
- 出現 E123、license 沒有釋放、服務鎖住帳號。

## 7. 交辦不中斷

1. `tasks/inflight.md` 由 coordinator 維護。每個名額 1 列：機器、tab、角色、TaskID、issue、PR、狀態、session id。派工、關 tab、PR 狀態改變時更新。
2. 各角色重啟後先讀：
   - `tasks/inflight.md`
   - `gh issue list --label status:in-progress`、`--label status:review`
   - `gh pr list`
   - 自己的 KICKOFF 檔
3. lead 的 `wt/lead-build/restart-tabs.sh` 改由 coordinator 依 `tasks/inflight.md` 維護。

## 8. 工具任務

TD-AUTOFLOW-TOOLS（角色 `py`，lead 寫技術段落）：

1. `tools/rereview.py <PR>`：算出舊 head 與新 head 的 range-diff，分成「只有 main」與「有作者改動」2 種，印出摘要。
2. `tools/nflease.py grant --self`：只給本機的 qa。coordinator 可以代發 home 的票（`--machine home`）。程式檢查第 6.1 節的 2 個條件：沒有其他持有者、30 分鐘以內。發出時寫 log，通知 lead。
3. `tools/issue.py pr` 的 `--notify` 預設改成 platform。

## 9. 多台機器（決定 194）

使用者授權 4 台機器加本機。登入資料與租約規則照舊：Netflix、Disney+ 租約各 1 個；cookie 只由使用者複製；不登出。

| 機器 | 做什麼 | 不做什麼 | 名額 | 誰派 |
|---|---|---|---|---|
| 本機 | 常駐角色、qa 的真實播放、需要 CDM 或帳號的 swe、design（`tools/headless.sh`） | — | cargo 2、py 2 | coordinator |
| mxl（Linux） | 不需要 CDM 與帳號的 swe、py 任務。驗證靠 PR 的 CI 與單元測試 | 不放任何服務的登入資料，不播放，不下載 CDM，不跑開視窗的測試（沒有 `headless.sh` 的環境前不派 design） | 2（先 2 個，看 mxl 的 load 再調） | coordinator（`herdr --machine mxl`） |
| home（Windows） | Windows 線的開發與實機驗收 | 不 build linux-gnu | 4 | win-lead |
| x1（Windows） | Windows target 的開發與測試，和 home 同一條線 | 不 build linux-gnu（使用者規定） | 上線並探測後由 win-lead 定，先 2 | win-lead |
| winni（Windows，別人的電腦） | 只做 Windows 版驗收：安裝 CI 產出的 zip、`--fake`、租約下的實機播放 | 不裝 cargo、claude 或其他開發工具；可用記憶體少於 4 GB 時不執行 | — | win-lead |

1. **mxl 的資源上限：** cargo 一律用 `nice -n 19`，`CARGO_BUILD_JOBS=8`，並用 `systemd-run --user --scope -p CPUQuota=800% -p MemoryMax=32G` 包起來。mxl 的 load 超過 48 時不開新的 swe。mxl 上的其他服務容器不動。
2. **mxl 的 repo：** 獨立 clone（`omniplay-player/omniplay`），每個任務 1 個 worktree、自己的 target（決定 185）。fake 測試照例用暫時的 HOME 與 XDG 變數。做完清 target。
3. **mxl 與 x1 不做 GitHub 操作（使用者決定）：** 不裝 GitHub token，不執行 gh、`tools/issue.py`，不 push，不開 PR，不在 issue 留言。x1 上別的專案的 gh 設定不動。
   - **派工：** coordinator 用 `herdr --machine <機器>` 開 tab，把 issue 內文寫成檔案傳到遠端（`scp`），prompt 寫「請執行 <檔案>」。遠端 agent 只在自己的 worktree commit。
   - **回報：** 遠端 agent 把結果寫在 worktree 的 `REPORT.md`（不 commit），做完後閒置。coordinator 背景等 tab 閒置，讀回 `REPORT.md`，代貼到 issue。
   - **取回 commit：** coordinator 在本機的 worktree 執行 `git fetch ssh://<機器>/<遠端 worktree 路徑> <分支>:<分支>`，確認只有這個任務的 commit（`git log origin/main..<分支>`）後，在本機執行 `tools/issue.py pr <N> --body-file <REPORT.md 轉成的內文>`（push 分支、開 PR、通知 platform）。
   - **FAIL 退回：** platform 照常在 issue 寫要修的項目。coordinator 把留言轉成檔案傳回遠端，同一個 tab（或 `--resume`）修完，再取回、再執行 `issue.py pr`。
   - **x1：** win-lead 定 x1 做哪些任務、寫 issue 內文。傳送、取回、開 PR 由本機的 coordinator 做（本機能 `ssh x1`）。
4. **佇列：** pm 在 `tasks/queue-local.md` 加「機器」欄（`本機`／`mxl`／`都可`）。不需要 CDM、帳號、畫面檢查的 swe 與 py 任務標 `mxl` 或 `都可`，本機負載高時優先派 mxl。Windows 項目照舊在 `tasks/queue-home.md`，win-lead 分給 home 與 x1。
5. **winni 與 home 的時段：** 17:00～22:00 有人用，開視窗或播放前確認前景閒置 5 分鐘以上（第 6.1 節第 6 點）。winni 只在驗收時才用。

