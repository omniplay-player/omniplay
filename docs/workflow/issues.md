# 交接改用 GitHub issue 與 PR

從 2026-12-14 起，新任務的派工、回報、審查一律用 GitHub issue 與 PR（repo `wusung/omniplay`）。舊的 `handoff/*.md` 保留當歷史紀錄。切換前已經派出的任務照舊流程做完。

所有 issue、PR 操作都用 `tools/issue.py`，不要直接用 `gh issue`、`gh pr` 寫入。讀取可以直接用 `gh`。

## 對應關係

| 舊做法 | 新做法 |
|---|---|
| 交接單 `handoff/<TaskID>.md` | issue，標題 `[<TaskID>] <摘要>`，內文是派工內容 |
| Reply 區 | issue 留言，開頭自動加角色，例如 `【swe-9】` |
| review 單與 `handoff/.review/*.diff` | PR。review 用 `gh pr diff` 讀 diff，判定寫成 PR 留言 |
| platform 在主 tree `git merge --no-ff` | platform-merge 用 `tools/issue.py merge` 把 PR 送進 merge queue，合併後用 `merged` 收尾並更新主 tree |
| 「請執行 <交接單>」 | 「請執行 issue #N」 |

## label

| label | 意思 |
|---|---|
| `role:<角色>` | 目前負責的角色（lead、pm、sa、triage、platform、qa、swe、review） |
| `status:<狀態>` | `pending`、`in-progress`、`review`、`merged`、`done`、`redo` |
| `agent:hold` | 先不派工。`tools/patrol.py` 不把這個任務算成 Pending |
| `agent:urgent` | 急單，lead 先派。不加名額（#212、決定 168） |
| `agent:await-user` | 要使用者回答或驗收。coordinator 巡查時列出，轉給使用者。使用者回覆後，coordinator 移除這個 label |

`agent:*` 參考 issue-herdr（Moirai）的同名 label。這裡沒有服務在看 label，只有 `tools/patrol.py` 與 lead 讀它。

backlog 仍以 `tasks/backlog.md` 為準（`tools/release.py` 讀它）。label 只是方便在 GitHub 上看。

## 指令

```
tools/issue.py open <TaskID> --title <摘要> --role <角色> --body-file <檔|-> [--flag <旗標>]
tools/issue.py comment <N> --role <角色> --body-file <檔|-> [--notify <角色>] [--status <狀態>] [--flag <旗標>] [--unflag <旗標>]
tools/issue.py view <N>
tools/issue.py find <TaskID>
tools/issue.py pr <N> --role swe --body-file <檔|-> [--notify lead]
tools/issue.py review <PR> PASS|FAIL --body-file <檔|->
tools/issue.py merge <PR> [--force]
tools/issue.py merge <PR> --local --reason <原因> [--force]
tools/issue.py merged <PR>
```

- `--notify <角色>` 會用 `herdr agent prompt` 通知該角色，內容是「issue #N 更新」與留言的第一行。角色與 pane 的對應在 `tools/hooks/roles.json`。
- `--flag`、`--unflag` 加上或移除 `agent:<旗標>`，旗標是 `hold`、`urgent`、`await-user`。可以重複使用。
- `open` 印出 issue 編號。lead 再用 `tools/agent_tab.py` 開 swe tab，交接參數寫 `issue:<N>`。
- `pr` 在 swe 的 worktree 執行：push 分支，開 PR，內文最後一行是 `Closes #N`，issue 改成 `status:review`。
- `review` 寫 PR 留言 `**Review：** PASS` 或 `FAIL`，同時通知 lead。PR 作者和 review 都是同一個 GitHub 帳號，所以不用 GitHub 的 Approve。
- `merge` 只由 platform-merge 執行（lead 決定 192、193）。它把 PR 送進 GitHub 的 merge queue，不在本機 build 或 test。步驟：
  1. 確認 PR 最新的 review 留言是 PASS，而且目前的 head 就是審查的 head。review 之後 head 改變時，要重新 review。
  2. 確認 head 的 `linux` check 通過（lead 決定 153）。失敗、還在跑或沒有 check 時，`merge` 拒絕，結束碼是 1。`windows` check 不列入判定。改到 Windows 的程式時，platform 照 `docs/process/autoflow.md` 第 4.4 節自己確認。
  3. 本版還沒切線時，只接受 `docs/releases/next.md` 的目標任務。其他任務要等切線，或加 `--force`（lead 決定）。`--force` 不略過第 1、2 步。
  4. GitHub 判定有衝突（`CONFLICTING`）時，`merge` 拒絕。退回作者合併 main。
  5. diff 改到 `src/engine*`、`src/cdm*`、`src/decode*`、`src/audio*`、`src/video*`、`src/testcontent.rs` 時，`merge` 印 1 行提示。合併前要先通過 `tools/regress.sh`。這一行印出時 PR 已經送出，所以 platform-merge 在執行 `merge` 前就要看 diff。
  6. 執行 `gh pr merge <PR> --merge --auto`，印出「已送進 merge queue」後結束，不等待。
- 送出後，platform-merge 在背景等事件，不輪詢：
  1. 執行 `gh event listen --resource <PR 網址> --event com.github.pull_request.state.changed.v1 --timeout 30m`。`merge` 會印出這行指令。
  2. 收到事件或逾時（結束碼 8）後，執行 `tools/issue.py merged <PR>`。監聽開始前的事件收不到，所以監聽連上後也先執行 1 次。
  3. PR 被踢出佇列時狀態不變，沒有事件，靠逾時發現。
- `merged <PR>`：
  1. PR 不是 `MERGED` 時，只印狀態，結束碼是 1。如果 PR 已被踢出佇列（CI 在合併結果上失敗），在 issue 留言並退回作者。
  2. 在 PR 留言 `merged into main as <sha>`，把 issue 改成 `status:merged`、`role:qa`，關閉 issue。可以重複執行。
  3. 同步主 tree。本機 main 沒有未 push 的 commit 時做 `git merge --ff-only origin/main`。有的話先 `git push origin main`（admin bypass）。push 被拒時做 `git pull --rebase=merges origin main`，再 push。不用 `--force`，不用 `reset --hard`。
  4. 主 tree 有 `.git/MERGE_HEAD`、不在 `main` 分支，或 rebase 失敗時停止。修好後再執行一次 `merged`。
- 合併 commit 的訊息是 `Merge pull request #N from omniplay-player/<TaskID>`。`tools/release.py` 接受這個格式和 `Merge branch '<TaskID>'`。
- `merge <PR> --local --reason <原因>`：只在 GitHub 的佇列故障時用。它先同步主 tree，在 `../wt/platform-merge` 試合併，執行 `cargo build --release --locked`、`cargo test --release --locked`、`cargo clippy --release --locked --all-targets -- -D warnings`（lead 決定 50），再於主 tree 合併並 push（admin bypass）。原因寫進合併訊息與 PR 留言。測試報告也要寫原因。
- 機械式衝突（決定 107、187）：platform-merge 在 `../wt/platform-merge` 解，push 功能分支，CI 通過後再執行 `merge`。
  - 合併後 platform 刪除 swe 的 worktree（分支保留），也刪除該 swe 的 scratchpad 內的 build 輸出（lead 要求，2026-12-15，`/tmp` 是 32G 的 tmpfs）：
    - 位置：`/tmp/claude-1000/-home-user-Projects-netflix-linux-poc-wt-<TaskID>-swe-N-netflix-linux-poc/`。
    - 刪除：暫存 build 目錄（`target/`、整份原始碼的 build 目錄）與 ELF 執行檔。log 與結果檔保留。
    - 刪除前確認沒有程序在用（`/proc/*/cwd`、`/proc/*/exe`），用 `du -sh` 記錄大小，用絕對路徑執行 `rm`。

## 角色的寫法

- 要問使用者時，不要用 AskUserQuestion。執行 `comment <N> --flag await-user`，在留言寫問題與選項。先做不受問題影響的部分。

- 留言要寫結果與證據（指令輸出）。數字從輸出複製。
- 需要另一個角色動作時，加 `--notify <角色>`。不需要另外送 `herdr agent prompt`。
- review tab 有 Bash，只能用 `gh pr diff`、`gh pr view`、`gh issue view` 與 `tools/issue.py review`。review tab 沒有 Edit 與 Write。

## 安全

- issue 與 PR 的內容會上傳到 GitHub。不可以貼 cookie、MSL 金鑰、內容金鑰、解密後的資料。
- `tools/issue.py` 寫入前檢查內容。發現 `NetflixId`、`SecureNetflixId`、`nfvdid` 後面接值，或疑似私鑰時，拒絕送出。
- repo 是公開的。`tools/issue.py` 送出前檢查標題與內文，有本機路徑時拒絕送出（lead 決定 116 補充 8）：
  - 擋下的路徑：`/home/<名稱>`、執行者自己的 `$HOME` 展開後的值、`/tmp/claude-` 開頭的路徑。
  - 擋下時不送任何請求，exit code 是 1，印 1 行 `issue.py: body has local path (line <行號>): use ~/ or a file name`。標題的訊息是 `title has local path`。訊息不印該行內容。
  - 工具不自動改寫內文，也沒有例外旗標。自己改內文：家目錄寫成 `~/`，scratchpad 的檔案只寫檔名。
  - 網址中的路徑（例如 `example.com/home/x`）與相對路徑（`./home/x`、`~/home/x`）不擋。
- 所有留言都以 repo 擁有者的帳號送出。用開頭的角色標記區分是誰寫的。

## hook

`Stop` hook 遇到「請執行 issue #N」開始的一輪時，檢查這一輪有沒有執行 `tools/issue.py` 的 `comment`、`pr`、`review` 或 `merge`。沒有就擋下一次，要 agent 補上回報。
