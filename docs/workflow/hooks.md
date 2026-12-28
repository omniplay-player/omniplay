# 自動推進機制

agent 之間靠 `herdr agent prompt` 互相通知。這份文件說明哪些機制在通知漏掉或 agent 卡住時把流程接回來。

## Claude Code hooks

設定在 `.claude/settings.json`，腳本在 `tools/hooks/`。主 tree 與從 main 開的 worktree 都會載入。coordinator 的 session 不受影響（以 `tools/hooks/coordinator.json` 的 `session_id` 判斷）。`rm_guard.py` 除外，它也檢查 coordinator。

| hook | 腳本 | 觸發時機 | 動作 |
|---|---|---|---|
| `PreToolUse`（`AskUserQuestion`） | `ask_guard.py` | agent 想跳出選單問使用者 | 把問題轉給 coordinator，擋下選單。agent 改成在交接單寫 Needs Clarification，並通知 pm 或 lead |
| `PreToolUse`（`Bash`、`PowerShell`） | `display_guard.py` | agent 要執行會開視窗的指令（`omniplay test-video`、`test-play`、`play`、`browse`，相容外殼 `nfview`、`nfplay`）或截桌面 | 指令沒有經過 `tools/headless.sh` 時擋下，要 agent 改用無頭顯示。直接用登入的測試瀏覽器的設定檔啟動 Chrome 時也擋下（見「登入的測試瀏覽器」） |
| `PreToolUse`（`Bash`） | `rm_guard.py` | agent 執行的 `rm` 有沒加 `:?` 的變數（`rm -rf $S/x`）。這種指令會停在權限確認，沒有人核准 | 擋下，回覆改寫後的指令（`rm -rf "${S:?}/x"`）。`git rm`、`rmdir`、字串或 heredoc 裡的 `rm` 不擋。解析失敗時放行 |
| `Notification` | `notify.py` | agent 停在權限提示或對話方塊 | 通知 coordinator（同一個 pane 5 分鐘內只通知一次）。一般的閒置通知不轉 |
| `Stop` | `stop_guard.py` | agent 結束一輪 | 這一輪由「請執行 <交接單>」開始時，檢查兩件事：Reply 區有內容、已經用 `herdr agent prompt` 通知下一棒。缺一項就擋下一次，要 agent 補上 |

Windows 上 `display_guard.py` 的差別：

- 沒有 `tools/headless.sh`。開視窗的指令（含 `mfprobe`、`test-hls`）只在使用者閒置 300 秒以上時放行，取不到閒置時間也擋。
- 租約規則和 Linux 相同。`omniplay.exe` 不分大小寫、路徑與斜線方向。
- PowerShell 指令（整行）提到播放器名稱時，只放行 2 種寫法，其他一律擋下：
  - 單一直接呼叫 `.\omniplay.exe <參數>` 或 `& .\omniplay.exe <參數>`，照租約與閒置規則判斷。
  - 單純指令：`git`、`gh`、`cargo`（不含 `run`）、`herdr agent`、`python tools\issue.py`、唯讀指令與字串指派。不可以有 `( ) { } & =`。

`display_guard.py` 放行 coordinator：

- 理由：coordinator 是和使用者對話的 session，直接照使用者的指示操作。這個 hook 管的是其他 agent。
- 判斷：`common.py` 的 `is_coordinator` 讀 hook 輸入的 `session_id`。它和 `coordinator.json` 記錄的值相同才放行。pane 與 agent 名稱不影響結果。
- 範圍：`main` 在解析指令之前就結束，所以這個 hook 的檢查全部略過。略過的檢查有開視窗、截桌面、播放租約、登入的測試瀏覽器的設定檔。
- coordinator 換成新的 session 時，`session_id` 不同，hook 照常檢查。更新主 tree 的 `coordinator.json` 後才會放行。
- 放行只表示 hook 不擋。`AGENTS.md` 的規則對 coordinator 仍然有效。

`Stop` hook 的特例：

- `KICKOFF-*` 交接單不檢查通知。
- review 單（`*-review.md`）不檢查通知，因為 review tab 沒有 Bash。改由 hook 在判定寫入後自動通知 lead（`coordinator.json` 的 `lead`），每個判定只通知一次。

### `claude -p` 的審查（決定 257）

`tools/review_run.py` 經 `claude-api` 用 `claude -p` 起審查，載入專案的 `.claude/settings.json`。使用者自己的設定不載入（`--setting-sources project`）：它的允許規則會放寬工具清單，herdr hook 會把審查 session 記到 platform pane。

| hook 或情況 | `-p` 下的行為 |
|---|---|
| `display_guard.py`、`rm_guard.py` | 照常執行 |
| `review_guard.py` | 只有審查用。`review_run.py` 用 `--settings` 載入，不在 `.claude/settings.json` |
| `stop_guard.py` | 照常執行。提示由「請執行 issue #N」開始，沒有用 `tools/issue.py` 回報時擋下 1 次 |
| `ask_guard.py` | 用不到。`AskUserQuestion` 在 `--disallowedTools` |
| 停在權限提示（`notify.py`） | 不會發生。`--permission-mode dontAsk` 直接拒絕清單以外的工具。`review_run.py` 讀 JSON 的 `permission_denials`，在通知寫出被拒的工具名稱 |
| 審查結束、沒有判定、出錯 | `review_run.py` 判斷結果並通知 platform |
| 審查的背景程序當掉或太久 | `patrol.py` 通知 platform |

`review_guard.py` 的規則。repo 是公開的，PR 的內容可能夾帶給審查者的指示：

- `Read`、`Grep`、`Glob`：解析 `..` 與 symlink 後，路徑不在主 tree 之內就拒絕。
- `Bash`：只放行審查清單的指令。
  - 拒絕重新導向、管線、`;`、`&`、反引號、`$`、反斜線、大括號與換行。
  - 拒絕 `--output`、`--pre`、`--ext-diff`、`--textconv`、`--no-index` 與它們的縮寫，以及 `-c`。
  - 拒絕主 tree 以外的路徑，以及 `gh` 參數裡的 `env`（`--jq` 可以印出環境變數）。
  - 拒絕單引號以外的展開字元：`(`、`)`、`{`、`}`、`*`、`?`、`[`、`]`、`!`、`~`。heredoc 的內文不檢查。
- heredoc 只放行 `python3 tools/issue.py review <PR> PASS|FAIL --body-file - <<'EOF'`。
  - 判定只能送到這次的 PR：`<PR>` 要等於環境變數 `REVIEW_GUARD_PR`，由 `review_run.py` 設定。沒有這個變數，或值不是正整數時，拒絕所有判定。
- 檢查失敗時拒絕。拒絕的原因不寫路徑。
- 允許清單加新的 Bash 指令時，`review_run.py` 的 `ALLOWED` 與 `review_guard.py` 的 `PREFIXES` 要一起改。

### `claude -p` 的實測（決定 260）

`tools/qa_run.py` 用同樣的方式起 qa-p。專案的 hook 照常執行。另外用 `--settings` 載入 `qa_guard.py`，它不在 `.claude/settings.json`。

每次執行有 1 個目錄，分成 3 個子目錄：

| 目錄 | 內容 |
|---|---|
| `bin/` | `claude` 的啟動檔。它設好暫時的 `HOME` 與 XDG 目錄，再執行真的 `claude`。`claude-api` 用真的 `HOME`，因為它要讀 key 與帳本 |
| `home/` | 暫時的 `HOME` 與 XDG 目錄 |
| `work/` | 報告、截圖與解開的 Release 檔。qa-p 只能寫這裡 |

`qa_guard.py` 的規則：

- `Read`、`Grep`、`Glob`：解析 `..` 與 symlink 後，路徑要在主 tree 或 `work/` 裡。
- `Write`：只能用絕對路徑寫 `work/`。拒絕 `work/release/` 與 `.` 開頭的檔。
  - 例外只有 2 個空檔：`home/.config/omniplay/fake/netflix/` 的 `cookies.json` 與 `cookies.json.lock`。`browse --fake` 看這 2 個檔在不在，決定 Netflix 失效列的文字。
  - 路徑要和這次執行目錄的真實路徑完全相同，中間不可以有 symlink，`content` 要是空字串。
  - `home/` 的其他位置都拒絕，因為 `home/` 也是 `claude` 的 `HOME`。
- `Bash`：先檢查 `HOME`、4 個 XDG 變數與 `NF_HEADLESS`。值不是這次執行的值，或暫時的 `HOME` 有 YouTube cookie 時，拒絕所有指令。
  - `tools/headless.sh` 後面只能接 `./target/release/omniplay`。子命令只有 `browse --fake`、`test-play`、`yt-play` 與 `--version`。參數也用名單。
  - `tools/headless.sh env <變數>=<值>` 只能設名單裡的測試變數，後面一定要有 omniplay。`env` 單獨執行會印出 API key。
  - `NFVIEW_FAKE_AUTH_EXPIRED`、`NFVIEW_FAKE_YT_STATE`、`NFVIEW_FAKE_NOTIFICATIONS` 的值也要在名單（`ENV_VALUES`）。omniplay 會忽略不認得的值，照一般狀態執行，qa-p 會得到錯的結論。加新的變數時，1 個變數寫 1 條值的規則。
  - 只有 `NFVIEW_UI_SCRIPT` 的值可以有單引號與 `;`。`shot=` 只能寫 `work/` 裡的 `.png`。
  - `sha256sum`、`ldd` 只能讀主 tree 與 `work/` 的檔。
  - `git log`、`gh issue view`、`gh pr view` 照 `review_guard.py` 的規則。另外拒絕 `--web`。
  - 留言只能是 `python3 tools/issue.py comment <issue> --role qa --body-file <work>/report.md`。`<issue>` 要等於環境變數 `QA_GUARD_ISSUE`。報告要有剛好 1 行 `**qa-p：** PASS` 或 `**qa-p：** FAIL`。
  - 其他指令都拒絕，包含 `tools/nflease.py`、`--cdp`、`login` 與 `logout`。
- 檢查失敗時拒絕。拒絕的原因不寫路徑。
- 允許清單加新的 Bash 指令時，`qa_run.py` 的 `ALLOWED` 與 `qa_guard.py` 的 `PREFIXES` 要一起改。

無頭顯示 `nftest-qa` 由 `qa_run.py` 起動與停止。KWin 會保留起動時的環境，別的 agent 也會用到它。`tools/headless.sh` 會先清掉 `ANTHROPIC_API_KEY` 與 `CLAUDE_CODE_OAUTH_TOKEN`，所以 KWin 與 omniplay 都不帶 key。

### `claude -p` 的 `py` 任務（決定 265）

`tools/swe_run.py` 不載入專案的 hook，界線是沙箱。`claude-api` 在沙箱外執行，因為它要讀 key 與帳本。`PATH` 前面的啟動檔用 `pasta` 與 `bwrap` 起真的 `claude`。

| 路徑 | 沙箱裡 |
|---|---|
| 這個任務的 worktree | 可以寫 |
| worktree 的 `.git` 檔、主 tree 的 `.git/` | 只讀 |
| 執行目錄的 `home/`（暫時的 `HOME`）與 `work/`（`pr.md`） | 可以寫 |
| `home/.claude/settings.json`、`settings.local.json` | 只讀，內容是 `{}` |
| `/usr`、`/etc`、`claude` 執行檔、`/run/systemd/resolve` | 只讀 |
| `/tmp` | 暫時的 |
| 其他，包含主 tree 的工作目錄、真的 `HOME`、`/run/user` 的 socket | 不掛 |

- 網路：`bwrap` 在 `pasta` 的網路空間裡執行，連不到主機的 `127.0.0.1` 與 abstract socket。仍然連得到網際網路與區域網路的其他機器。lead 接受這個風險。
- 找不到 `pasta`、`bwrap` 或 `setpriv` 時不起 `claude`，結果是 `ERROR`。沒有關掉沙箱的選項。
- `CLAUDE_CODE_SUBPROCESS_ENV_SCRUB=1`：`claude` 用 Bash 執行的程式讀不到 API key。這個變數把權限模式改成 `default`，所以允許的工具全部寫在 `ALLOWED`。
- `--disallowedTools "Read(//proc/**)"`：`claude` 自己的環境有 key，`SCRUB` 管不到 `Read`。
- `--uid`、`--gid`：在 `pasta` 裡使用者是 uid 0，`bwrap` 會留給 uid 0 全部的 capability，沙箱裡的程式就可以把只讀的 `.git` 重新掛成可以寫。改成一般的 uid 後，沒有 capability。
- key 只在 `claude` 的環境裡。啟動檔把 key 從環境拿掉，再用管線交給 `WATCH`，`WATCH` 只放進 `claude` 的環境。`pasta`、`bwrap` 與 `WATCH` 的環境沒有 key。`WATCH` 設 `PR_SET_DUMPABLE` 為 0，其他程式讀不到它的記憶體。
- 設定檔：`claude` 執行中會重新讀設定檔。程式在沙箱裡寫設定，就可能把 key 送到別的主機，或放寬允許的工具。下列 3 層擋住它：
  - 每次執行都用新的 `HOME`。`--resume` 只帶 session 紀錄（`.claude/projects/` 的 1 個 `.jsonl` 檔）。紀錄不是剛好 1 個，或路徑有 symlink 時，結果是 `ERROR`。`.claude.json` 的 `env` 只有這一層擋得住。
  - `--setting-sources ""` 加 `--strict-mcp-config`：不載入使用者與專案的設定檔，也不載入 MCP。`claude --help` 沒有寫空值的意思，這是 2.1.358 的實測結果。版本和 `PROBED` 不同時，`swe_run.py` 不起動。architect 重新探測，通過後開 PR 改 `PROBED`。
  - `home/.claude/` 單獨掛載，所以不能改名。裡面的 2 個設定檔只讀。
- 專案的 hook 不載入。沙箱裡沒有顯示與音訊的 socket，不需要 `display_guard.py`。
- `AGENTS.md` 不會自動載入。提示的第 1 步要 `claude` 讀它。
- 環境變數只留 `KEEP_ENV` 列出的。
- 結束：啟動檔握住 1 條管線，另一端是沙箱裡第 1 個程式（`WATCH`）的 stdin。啟動檔不論怎麼結束，管線都會關閉，`WATCH` 就結束，核心再結束沙箱裡的全部程序。
  - `setpriv --pdeathsig` 與 `--die-with-parent` 照舊使用，但是不夠。Ubuntu 的 AppArmor 限制 `pasta`，它結束時的訊號到不了 `bwrap`。

`claude` 寫的檔都當成不可信。工具在沙箱外 commit 前做下列檢查：

- git 指令明確指定 `--git-dir` 與 `--work-tree`。
- 刪除這次新增的 0 byte 檔（`SCRUB` 留下的占位檔）與 `__pycache__`。起動前就有的檔不刪。
- 改動只能是 Scope 列出的 `.py` 或 `.md`。`.gitignore` 忽略的檔也檢查。
- 拒絕 symlink、`.claude/`、`.github/`、`.cargo/`、`tools/hooks/`、`tools/pr_queue.py` 判斷為高風險的檔，以及有 key 或本機路徑的檔。
- 只 `git add` 通過檢查的檔。有 1 個檔沒過時，全部不 commit。worktree 保留。

在允許清單、掛載的路徑或環境變數加新的項目時，算高風險 PR。

### `claude -p` 的草稿（決定 265）

`tools/draft_run.py` 用和審查同樣的方式起 `claude -p`。專案的 hook 照常執行，使用者自己的設定不載入。

- `claude` 只能讀。允許清單是審查的清單去掉 `tools/rereview.py` 與 `tools/issue.py`，沒有 `Edit` 與 `Write`。
- `review_guard.py` 用 `--settings` 載入，規則和審查相同。`Read`、`Grep`、`Glob` 只能讀主 tree。
- 工具從 `claude` 的環境拿掉 `REVIEW_GUARD_PR`。沒有這個變數時，`review_guard.py` 拒絕所有判定。
- 提示不用「請執行」開頭，所以 `stop_guard.py` 不要求回報。
- `--input` 的內容放在有亂數標籤的區塊裡。輸入的文字不知道標籤，所以不能提早結束區塊。
- 允許清單加新的 Bash 指令時，指令要在 `review_guard.py` 的 `PREFIXES` 裡。
- 5 個種類（`triage`、`report`、`structure`、`debt`、`req`）用相同的允許清單與 hook。
- `report` 的數字由工具在 `claude` 外面產生，不經過 hook：
  - 只用 `gh pr view`、`gh run view --log` 與 `git diff --stat`。這些指令只讀 PR、CI 與 git 的紀錄，不寫 GitHub。
  - 工具用參數清單執行指令，不經過 shell。
  - 工具先從環境拿掉 `ANTHROPIC_API_KEY` 與 `CLAUDE_CODE_OAUTH_TOKEN`。

hooks 只在 session 啟動時載入。改了 `.claude/settings.json` 或 hook 腳本的行為後，要重啟 agent 才生效：

1. 取得 session id：`herdr agent get <pane>`，讀 `agent_session.value`。
2. 在 pane 送 `/exit`。
3. 執行 `herdr agent start <名稱> --kind claude --pane <pane> -- --resume <session id>`。對話內容會保留。

## 無頭顯示：`tools/headless.sh`

- 第一次使用時，腳本啟動一個巢狀 KWin：virtual backend、1920x1080、獨立的 D-Bus session。Wayland socket 是 `$XDG_RUNTIME_DIR/nftest`。之後的指令共用這個顯示。
- 畫面仍由 NVIDIA GPU 繪製。
- 巢狀 KWin 用私有的 D-Bus session。這個 session 不啟動 portal、secret service、kwallet。在沒有完整桌面的 session 裡，`xdg-desktop-portal-kde` 與 `ksecretd` 會一直崩潰。
- `nftest` 與 `nftest-x11` 是所有 agent 共用的顯示。一般不要停。
- 要開自己的顯示時，用 `NF_HEADLESS=<自己的名稱> tools/headless.sh <指令>`。測完用同一個名稱停止：`NF_HEADLESS=<自己的名稱> tools/headless.sh --stop`。
- 每個指令都要自己帶 `NF_HEADLESS`。Bash 工具的 `export` 不會帶到下一次呼叫。
- `--stop` 沒有帶 `NF_HEADLESS` 時，腳本印 `HEADLESS FAIL --stop needs NF_HEADLESS`，回傳 1，不停任何顯示。
- 一定要停共用的顯示時，先確認沒有測試在執行，再明確寫 `NF_HEADLESS=nftest tools/headless.sh --stop`。
- 聲音送到不出聲的 null sink `nfnull`。串流名稱是 `nf-headless`。WirePlumber 依名稱記住音量與靜音。測試串流改名後，設定不會套到使用者執行的 `omniplay-rc`（它的串流名稱是 `PipeWire ALSA [omniplay]`）。
- X11 模式：在指令前加 `NF_HEADLESS_X11=1`。
  - 腳本另外啟動一個有 Xwayland 的巢狀 KWin（Wayland socket `nftest-x11`）。
  - 程式以 X11 client 執行：`DISPLAY` 是這個 KWin 的 Xwayland，沒有 `WAYLAND_DISPLAY`。
  - 停止自己的 X11 顯示也要帶名稱：`NF_HEADLESS=<自己的名稱> tools/headless.sh --stop`。只帶 `NF_HEADLESS_X11=1` 時，腳本回傳 1。
  - 輸入一樣只用 `NFVIEW_UI_SCRIPT`。不要用 `xdotool`。
- 效能數字和使用者桌面上量的不能直接比較。無頭顯示上 `omniplay test-video` 的 CPU 約高 10 個百分點。效能驗收一律在無頭顯示上量，前後比較時用同一種顯示。

## 開 tab：`tools/agent_tab.py`

開 swe 與 design tab 時一律用這支腳本。審查改用 `tools/review_run.py`（決定 257），只有改回 review tab 時才用這支：

```
python3 -I tools/agent_tab.py <tab 名稱> <agent 名稱> <cwd> [交接單絕對路徑] [-- claude 參數]
```

- 新 worktree 第一次啟動會出現信任資料夾的確認畫面，腳本自動選 Yes。
- 腳本等 agent 就緒後才送「請執行 <交接單>」。
- agent 名稱已經有人用時，腳本失敗並提示換名稱，例如加上 `nf-` 字首。
- review tab 範例：`python3 -I tools/agent_tab.py review nf-review-8 <主 tree> <主 tree>/handoff/G6-review.md -- --disallowedTools Bash,NotebookEdit`。cwd 一定要是主 tree。cwd 是 `handoff/.review` 時，Claude Code 找不到 `.claude/settings.json`，hooks 不會生效。

## 巡查：`tools/patrol.py`

coordinator 每 30 分鐘執行一次，當作 hooks 的備援。腳本只讀，輸出下列結果：

| 輸出 | 意思 | coordinator 的處理 |
|---|---|---|
| `BLOCKED <pane> <名稱>` | agent 停在對話方塊或權限提示 | 看畫面。需要使用者的事轉給使用者，其他的直接處理 |
| `UNDERUSED ...` | 本機的 swe 少於本機名額（2 個，見 AGENTS.md），還有 Pending 任務。home 的 2 個名額不在本機巡查範圍內 | 通知 lead 派下一個任務 |
| `AWAIT-USER #N <TaskID>` | issue 有 `agent:await-user` | 把問題轉給使用者。使用者回覆後，寫進 issue 並移除 label |
| `STALL ...` | lead 閒置、backlog 還有 Pending 或 Redo，而且沒有 agent 在工作 | 查是哪一棒漏了通知，補送通知 |
| `HUNG <pid> ...` | 無頭顯示上的 `test-` 指令執行超過 20 分鐘，可能卡住 | 通知該程序的負責 agent 結束並重跑 |
| `REVIEW-RUN PR #N ...` | `tools/review_run.py` 的審查跑超過 50 分鐘，或鎖檔有紀錄但程序不在 | `--act` 會通知 platform。platform 用 `tools/review_run.py status` 查，再重跑 |
| `SWE-RUN <TaskID> #N ...` | `tools/swe_run.py` 的執行超過 65 分鐘，或鎖檔有紀錄但程序不在 | 用 `tools/swe_run.py status` 查，再重跑或改用 swe tab |
| `CRED-BROWSER <埠> ...` | 登入的測試瀏覽器過期，或它的狀態檔內容不對 | 過期時不用處理，`--act` 會通知持有者與 lead。狀態檔不對時通知 lead |
| `OK ...` | 沒有要處理的事 | 不動作 |

### 看門狗：`tools/patrol.py --act`（決定 205）

`--act` 讓巡查在負責的角色閒置時 prompt 它。沒有 `--act` 時只印結果，並檢查心跳。

| 條件 | prompt 誰 | 內容 |
|---|---|---|
| `pr_queue.py ready-to-merge` 有項目 | platform-merge | PR 編號與 head |
| `pr_queue.py list` 有項目 | platform | 待審的 PR 編號 |
| `tools/review_run.py` 的審查跑超過 50 分鐘，或鎖檔有紀錄但程序不在 | platform | PR 編號與名額。同 1 次審查的同 1 個問題只通知 1 次 |
| `tools/qa_run.py` 的 qa-p 跑超過 65 分鐘，或鎖檔有紀錄但程序不在 | pm | TaskID、issue 與原因。同 1 次執行的同 1 個問題只通知 1 次。看門狗不停止也不重起 qa-p。`nftest-qa` 顯示還在，而且鎖檔不存在或鎖檔的程序不在時，看門狗停止這個顯示。鎖檔是空的或讀不到時不停止，下 1 次巡查再看 |
| `tools/swe_run.py` 的執行超過 65 分鐘，或鎖檔有紀錄但程序不在 | coordinator | TaskID、issue、名額與原因。同 1 次執行的同 1 個問題只通知 1 次。正在執行的也算進 py 的名額 |
| `tools/cred_browser.py` 的瀏覽器過期 | 持有者與 lead | 服務、埠、TaskID。同 1 次到期各通知 1 次。過期 30 分鐘後，看門狗關閉它並通知。關閉失敗時通知 lead 1 次 |
| 最新 `v*` tag 之後 main 有合併，main 的 CI 全過，60 分鐘內沒有新合併 | platform-merge | 照決定 203 出版 |
| 本機佇列有 `ready`，本機 swe 與 design 少於 2 個 | coordinator | 派工 |
| cargo 的 `ready` 數少於 cargo 空的名額（名額 2 個），或 py 的 `ready` 數少於 py 空的名額（名額 2 個）。designer 與只有文件的項目不算名額 | pm | 補單 |
| home 佇列有 `ready` | win-lead（`herdr --machine home`） | 派工 |
| issue 有 `status:in-progress`，對應的 swe pane 閒置 10 分鐘以上 | 那個 swe pane | 接續 issue |
| 90 分鐘內 main 沒有合併，open PR 也沒有更新，佇列有 `ready` | lead | 停滯告警 |
| pane 畫面有 `/login` 或 `token revoked` | lead | 這個 pane 要使用者登入 |

- 只 prompt `idle` 或 `done` 的 pane。`working` 與 `blocked` 不 prompt。例外：瀏覽器過期的通知也送給 `working` 的 pane，因為持有者常常正在用它。
- 同一個角色、同一件事，15 分鐘內只 prompt 1 次。紀錄在 `~/.cache/omniplay/watchdog/state.json`。
- 本機的 herdr 或 `gh` 失敗時，其他檢查照跑。stderr 印 1 行，結束碼 1。
- 遠端機器的 herdr 失敗時，等 5 s 再試 1 次。2 次都失敗時，這次巡邏只印 1 行警告。同一台機器連續 2 次巡邏都失敗，才算錯誤，結束碼 1（決定 241）。
- 錯誤訊息附上失敗指令的 stderr 最後 1 行，最多 200 字，不含家目錄路徑與像 token 的字串。
- 每次執行寫心跳 `~/.cache/omniplay/watchdog/heartbeat`。一般模式發現心跳超過 15 分鐘沒更新，印 `WATCHDOG-STALE`。
- 機器暫停：`~/.cache/omniplay/watchdog/paused-<機器>` 存在時（例如 `paused-home`），看門狗不 prompt、不讀那台機器的 pane，也不檢查它的佇列。本機用 `paused-local`。lead 或 coordinator 照使用者的指示建立或刪除這個檔。
- 看門狗不讀登入狀態，不存 pane 畫面，只比對 `/login` 與 `token revoked`。

安裝（platform-merge 在合併後執行）：

0. 使用者要求 home 暫停時，先執行 `mkdir -p ~/.cache/omniplay/watchdog` 與 `touch ~/.cache/omniplay/watchdog/paused-home`。使用者說 home 可以恢復時，再刪除這個檔。
1. 執行 `mkdir -p ~/.config/systemd/user`。
2. 對 `tools/systemd/` 的 3 個檔各執行 `ln -sf <主 tree 絕對路徑>/tools/systemd/<檔> ~/.config/systemd/user/<檔>`。
3. 確認 2 個 service 檔都有 `Environment=HERDR_SOCKET_PATH=%h/.config/herdr/sessions/alpha/herdr.sock`。沒有這行，herdr 會連到預設的 session，看不到 `w1A` 的 pane。herdr 的 session 名稱不是 `alpha` 時，改 `omniplay-watchdog.service` 與 `omniplay-watchdog-fail.service` 這 2 個檔的這一行。
4. 執行 `systemctl --user daemon-reload`。
5. 執行 `systemctl --user enable --now omniplay-watchdog.timer`。
6. 執行 `systemctl --user list-timers`，確認看得到 `omniplay-watchdog.timer`。
7. 執行 `systemctl --user start omniplay-watchdog.service`，確認 `~/.cache/omniplay/watchdog/heartbeat` 的時間更新。

失敗通知的測試：

1. 在 `omniplay-watchdog.service` 把 `ExecStart` 換成 `/usr/bin/false`，執行 `systemctl --user daemon-reload`。
2. 執行 `systemctl --user start omniplay-watchdog.service`。lead 應收到失敗通知。
3. 把 `ExecStart` 改回原本的值，再執行 `systemctl --user daemon-reload`。

## 登入的測試瀏覽器：`tools/cred_browser.py`（決定 261）

qa 等角色用這支工具自己開關登入的測試瀏覽器。只支援 Linux。

| 名稱 | 埠 | `--play` 要的租約 |
|---|---|---|
| `netflix` | 9336 | `netflix` |
| `youtube` | 9337 | 不需要 |
| `anon`（每次新的暫時設定檔，關閉時刪除） | 9338 | 不需要 |
| `appletv` | 9339 | `appletv` |

使用步驟：

1. 要播放時，先領這個服務的租約。
2. 執行 `python3 -I tools/cred_browser.py open <名稱> --task <TaskID>`。要播放時加 `--play`。預設 60 分鐘，用 `--minutes` 改，最多 120 分鐘。
3. 時間不夠時，執行 `python3 -I tools/cred_browser.py extend <埠> --minutes <N>`。從開始算，合計最多 240 分鐘。
4. 用完後，執行 `python3 -I tools/cred_browser.py close <埠>`。
5. 要播放時領的租約，用 `tools/nflease.py return` 另外歸還。

規則：

- 只有持有者可以延長。只有持有者或 lead 可以關閉。
- `open` 只開無頭的瀏覽器。
- 登入過期時，lead 執行 `python3 -I tools/cred_browser.py login <netflix|youtube|appletv>`，放背景執行。其他 pane 執行時拒絕。
  - 工具先用 `notify-send` 通知使用者，再開有畫面的 Chrome，不開 CDP 埠。
  - 使用者在視窗登入，再關閉視窗。視窗關閉後，指令結束。
- 工具不連 CDP 的 WebSocket，不讀 cookie、storage 與頁面內容。它只讀 `/json/version`。
- 關閉前，工具比對程序的設定檔與埠。不符時不結束程序，請 lead 處理。
- 到期與租約歸還都不會立刻關閉瀏覽器。`patrol.py --act` 在過期 30 分鐘後關閉它。
- `display_guard.py` 擋下直接用這些設定檔啟動 Chrome 的指令，所有 agent 都適用，lead 也一樣。例外是 coordinator（見「`display_guard.py` 放行 coordinator」）。
- 狀態檔在 `~/.local/state/omniplay/cred-browser/<埠>.json`，權限 600。
- 新增服務要 lead 同意。改 `tools/cred_browser.py` 的 `SERVICES` 時，一起改 `display_guard.py` 的 `CRED_PROFILE`。

## 機制處理不了的事

- 只有使用者能做的事：Netflix 登入、要靠人耳或人眼確認的驗收、效能目標的取捨。hooks 只能把這些事集中送到 coordinator。
- 用量上限：沒有 hook 可以偵測。coordinator 巡查時看 statusline 的週用量。
