# 交接改用 GitHub issue 與 PR

從 2026-12-14 起，新任務的派工、回報、審查一律用 GitHub issue 與 PR（repo `omniplay-player/omniplay`）。舊的 `handoff/*.md` 保留當歷史紀錄。切換前已經派出的任務照舊流程做完。

所有 issue、PR 操作都用 `tools/issue.py`，不要直接用 `gh issue`、`gh pr` 寫入。讀取可以直接用 `gh`。

## 對應關係

| 舊做法 | 新做法 |
|---|---|
| 交接單 `handoff/<TaskID>.md` | issue，標題 `[<TaskID>] <摘要>`，內文是派工內容 |
| Reply 區 | issue 留言，開頭自動加角色，例如 `【swe-9】` |
| review 單與 `handoff/.review/*.diff` | PR。review 用 `gh pr diff` 讀 diff，判定寫成 PR 留言 |
| platform 在主 tree `git merge --no-ff` | platform 用 `tools/issue.py merge`：本機 build、test 通過後，在 GitHub 合併 PR，再更新主 tree |
| 「請執行 <交接單>」 | 「請執行 issue #N」 |

## label

| label | 意思 |
|---|---|
| `role:<角色>` | 目前負責的角色（lead、pm、sa、triage、platform、qa、swe、review） |
| `status:<狀態>` | `pending`、`in-progress`、`review`、`merged`、`done`、`redo` |
| `agent:hold` | 先不派工。`tools/patrol.py` 不把這個任務算成 Pending |
| `agent:urgent` | 急單，lead 先派。不加名額（#212、決定 168） |
| `merge:hold` | review PASS 後先不合併。lead 加這個標籤。條件達成時（例如實機驗收完成），lead 拿掉。有標籤時，`pr_queue.py ready-to-merge` 不列出這個 PR，`issue.py merge` 停止並印出 `merge:hold`，結束碼 1 |
| `agent:await-user` | 要使用者回答或驗收。coordinator 巡查時列出，轉給使用者。使用者回覆後，coordinator 移除這個 label |

`agent:*` 參考 issue-herdr（Moirai）的同名 label。這裡沒有服務在看 label，只有 `tools/patrol.py` 與 lead 讀它。

backlog 仍以 `tasks/backlog.md` 為準（`tools/release.py` 讀它）。label 只是方便在 GitHub 上看。

## 指令

```
tools/issue.py open <TaskID> --title <摘要> --role <角色> --body-file <檔|-> [--flag <旗標>]
tools/issue.py comment <N> --role <角色> --body-file <檔|-> [--notify <角色>] [--status <狀態>] [--flag <旗標>] [--unflag <旗標>]
tools/issue.py view <N>
tools/issue.py find <TaskID>
tools/issue.py pr <N> --role swe --body-file <檔|-> [--notify platform]
tools/issue.py review <PR> PASS|FAIL --body-file <檔|->
tools/issue.py merge <PR> [--force]
```

待審佇列（決定 202）：正本是 GitHub 的 PR，不是通知。工具是 `tools/pr_queue.py`。

```
python3 -I tools/pr_queue.py list                  # 依序列出待審的 PR
python3 -I tools/pr_queue.py watch [--interval 300] # 每 5 分鐘查 1 次；有新的待審 PR 或名額空出才 prompt platform
python3 -I tools/pr_queue.py claim <PR> <名額>      # 名額：review、review-2、review-3、review-4
python3 -I tools/pr_queue.py release <PR>           # 移除 review:* 標籤
```

- 待審：開啟中、不是 draft、和 main 沒有衝突、head 的 CI 全部通過、這個 head 還沒有判定。
- 順序：標 `agent:urgent` 或 `release-blocker`（PR 或對應 issue）的先，其他照 CI 通過的時間。高風險 PR 沒有 `wt/lead-build/r<PR>.md` 時標「等 lead」。
- `claim` 在 PR 加 `review:<名額>`。已有 `review:*` 時拒絕，結束碼 1。`issue.py review` 送出判定時移除這個標籤。
- `issue.py` 的通知失敗（herdr 結束碼不是 0）時，印 `NOTIFY FAILED` 到 stderr，不印 `notified`。`pr` 仍然成功，佇列會接手。

- `--notify <角色>` 會用 `herdr agent prompt` 通知該角色，內容是「issue #N 更新」與留言的第一行。角色與 pane 的對應在 `tools/hooks/roles.json`。
- `--flag`、`--unflag` 加上或移除 `agent:<旗標>`，旗標是 `hold`、`urgent`、`await-user`。可以重複使用。
- `python3 -I tools/pr_queue.py ready-to-merge` 列出可合併的 PR，每行 `<PR> <head 前 9 碼>`。條件：開啟中、不是 draft、最後 1 則判定是 PASS、判定的 head 等於目前 head、head 的 CI 全部通過。
- `open` 印出 issue 編號。lead 再用 `tools/agent_tab.py` 開 swe tab，交接參數寫 `issue:<N>`。
- `pr` 在 swe 的 worktree 執行：push 分支，開 PR，內文最後一行是 `Closes #N`，issue 改成 `status:review`。
- `review` 寫 PR 留言 `**Review：** PASS` 或 `FAIL`，同時通知 platform（決定 205）。PR 作者和 review 都是同一個 GitHub 帳號，所以不用 GitHub 的 Approve。
- `merge` 只由 platform 執行。步驟：
  1. 確認 PR 最新的 review 留言是 PASS。
  2. 確認 PR 目前 head commit 的 `linux` check 通過（lead 決定 153）。這個 check 也跑 debug 編譯的 `cargo test --locked`。`windows` check 不列入判定。
     - check 失敗、還在跑或沒有 check：`merge` 拒絕，結束碼是 1。還在跑時，等 CI 跑完再執行一次。
     - `--force` 不略過這項檢查。
     - review 之後 head 改變：`merge` 拒絕，要重新 review。
  3. 在 `../wt/platform-merge` 把 PR 分支合併到最新的 `origin/main`，執行 `cargo build --release --locked`、`cargo test --release --locked`、`cargo clippy --release --locked --all-targets -- -D warnings`（lead 決定 50）。
  4. 通過後在主 tree 執行 `git merge --no-ff`，合併訊息是 `Merge branch '<TaskID>'`（`tools/release.py` 依這個格式找任務），再 push main。
  5. GitHub 看到 PR 的 commit 已在 main，就把 PR 標成已合併。`merge` 關閉對應的 issue，改成 `status:merged`、`role:qa`。
  - 合併後 platform 刪除 swe 的 worktree（分支保留），也刪除該 swe 的 scratchpad 內的 build 輸出（lead 要求，2026-12-15，`/tmp` 是 32G 的 tmpfs）：
    - 位置：`/tmp/claude-1000/-home-user-Projects-netflix-linux-poc-wt-<TaskID>-swe-N-netflix-linux-poc/`。
    - 刪除：暫存 build 目錄（`target/`、整份原始碼的 build 目錄）與 ELF 執行檔。log 與結果檔保留。
    - 刪除前確認沒有程序在用（`/proc/*/cwd`、`/proc/*/exe`），用 `du -sh` 記錄大小，用絕對路徑執行 `rm`。
  - 建置輸出與大檔不放 `/tmp`（來源：lead 決定 264）：
    - 建置輸出是 cargo 的 `target/`、整份原始碼的建置複本與執行檔。大檔是超過 100 MB 的檔案。
    - 各 session 的 scratchpad 也在 `/tmp`，適用同一條規則。
    - 改放 `/var/tmp/omniplay-build/<角色>/`（磁碟）。目錄權限設為 700。例如 `CARGO_TARGET_DIR=/var/tmp/omniplay-build/qa/<用途>`。
    - swe 與 design 照舊用自己 worktree 的 `target/`。
    - scratchpad 只放小檔：腳本、log、結果檔。
    - 用完就刪自己的建置目錄。刪除時用完整路徑。只刪自己角色的目錄。
  - 本版還沒切線時，`merge` 只接受 `docs/releases/next.md` 的目標任務。其他任務要等切線，或加 `--force`（lead 決定）。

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
