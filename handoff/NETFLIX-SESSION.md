# Netflix 登入與播放租約（lead 管理）

本檔不含任何 credential。各服務共用的規則見 `handoff/CREDENTIALS.md`。任何角色都不讀、不印、不複製 `~/.config/nfplay/cookies.json`。nfplay 與 nfview 自己會讀這個檔。

## 登入狀態

| 項目 | 值 |
|---|---|
| 狀態 | 有效 |
| 最後檢查 | 2026-12-14 09:15（lead） |
| 檢查方式 | `./target/release/nfplay probe 81205851`。只取 manifest，不取 license，不占播放名額。輸出有 `movieId` 就是有效。 |
| 檢查結果 | `movieId 81205851 duration 4431218`（09:15，main 的 nfplay 含 G7-NET） |

登入無效時，由 lead 開 pane 讓使用者執行 `nfplay login`。其他角色不要自己登入。

不登出（lead 決定 161，2026-12-24）：網頁版觀察（9336）、T1-E 與其他瀏覽器實測做完時，不要登出 Netflix。不要點「登出」，也不要導向 `/SignOut`。只關視窗，刪除暫時 profile。理由：2 次登出後，omniplay 的登入在 1 分鐘內失效（[推論]）。

home 與 x1 的租約（lead 決定 161、236）：lead 一律用 `nflease.py grant <TaskID> <遠端 pane> --machine home|x1` 發票。win-lead 按播放前，先在播放的機器執行 `nflease.py status`，確認有票。只有文字通知、沒有票時，不播放。

- 每個服務同一時間只有 1 張票，不分機器。x1 有票時，不能發 home 的票。反過來也一樣。
- `collect`、`revoke` 使用租約上記的機器，不用寫 `--machine`。`status` 顯示 `machine=home` 或 `machine=x1`。
- `~/.cache/omniplay/watchdog/paused-<機器>` 存在時，`grant` 拒絕發票給那台機器。`collect` 與 `revoke` 照常可用。

## 測試用 title id

- 81205851（之前 POC 用過，有 zh-Hant 字幕，1080p）
- 83132062（之前 POC 用過）

## 租約

| 持有者（Task ID） | pane | 開始時間 |
|---|---|---|
| 以 `tools/nflease.py status` 為準。09:18 E123 後暫停，等使用者回覆（見 `handoff/NETFLIX-E123-qa.md`） | — | — |

## 申請方式

從 2026-12-14 09:25 起，使用者要求：license 只由 lead 發放，同一時間只能 1 個。這條規則由 `tools/nflease.py` 與 Bash hook 強制執行。

2026-12-14 12:30 使用者決定：

- 租約由 lead 核准即可，不用再問使用者。
- 同一時間只能 1 個，租約一定要歸還。
- lead 可以隨時要求持有者直接歸還。

工具的對應：

- `grant` 加上期限，預設 120 分鐘（`--minutes N` 可改）。到期後 `run` 拒絕執行，巡查會列出 `LEASE ... EXPIRED`。
- `revoke` 對正在播放的程序送 SIGINT。程序釋放 license 後結束，租約收回。
- `run` 檢查輸出。有 `license ok` 但沒有 `license released` 時，工具通知 lead 與 coordinator，`status` 顯示 `UNRELEASED`。REQ-PLAY-092（故意讓 release 失敗）也會觸發這個通知，這是預期的結果。

1. 要播 Netflix 的角色送出：`herdr agent prompt w1A:pAT "NETFLIX 申請 <TaskID>，見 <交接單>"`。
2. lead 用 probe 確認登入有效。
3. lead 執行 `tools/nflease.py grant <TaskID> <角色>`。工具通知持有者。已經有人持有時，工具拒絕。
4. 持有者用下面的指令播放。一次一部：

   ```
   <主 tree>/tools/nflease.py run -- <主 tree>/tools/headless.sh <nfplay 或 nfplay-rc> play <title id>
   ```

5. 播完後，確認輸出有 `license released`。
6. 持有者執行 `tools/nflease.py return <說明>`。工具通知 lead。
7. 出現 E123 時，持有者停止播放並通知 lead。lead 執行 `tools/nflease.py revoke E123`，並通知 coordinator。

`nflease.py run` 在下列情況拒絕執行：

- 呼叫的 pane 不是持有者。
- 另一個播放正在執行。
- 上一次播放結束不到 300 秒。E123 是在上一個 license 釋放後 0～2 分鐘內出現的。

其他規則：

- Bash hook 擋下沒有經過 `nflease.py run` 的 `nfplay play`。`nfplay probe` 不取 license，不受限制。
- 查狀態：`tools/nflease.py status`。狀態存在 `~/.local/state/nfplay/lease.json`。
- 只有 lead 能執行 `grant` 與 `revoke`。

目前只有 qa 可以播 Netflix（AGENTS.md）。使用者已同意 qa 播放（2026-12-14，USER-REQUESTS B3）。swe 不申請租約。

### Disney+ 租約（M4，246714b）

- Disney+ 的播放也要租約。每個服務各自有 1 個租約與 1 個 lock。2 個服務的租約可以同時存在。
- 指令加 `--service disney`，放在子指令之後：
  - 發放：`tools/nflease.py grant <TaskID> <角色> --service disney`
  - 播放：`<主 tree>/tools/nflease.py run --service disney -- <主 tree>/tools/headless.sh <omniplay 或 omniplay-rc> play <entity-id>`
  - 歸還：`tools/nflease.py return <說明> --service disney`
  - 收回：`tools/nflease.py revoke <原因> --service disney`
- 不帶 `--service` 時是 Netflix，用法不變。
- 申請：`herdr agent prompt w1A:pAT "DISNEY+ 申請 <TaskID>，見 <交接單>"`。
- `status` 列出 2 個服務。Disney+ 的行以 `disney ` 開頭，例如 `disney holder: none`。
- Disney+ 的狀態存在 `~/.local/state/nfplay/lease-disney.json`。
- `run` 檢查 `[disney] license <N> bytes` 之後有 `license released`。沒有時，工具記錄 `unreleased`，並通知 lead 與 coordinator。
- 300 秒的間隔依服務分開計算。
- Bash hook 依播放目標判斷服務。`disneyplus.com` 網址、`entity-<UUID>`、只有 UUID 的參數要 Disney+ 租約。Netflix 的租約不能用來播 Disney+。
- hook 的服務判斷（DEF-HOOK-SVC，1ff42b5）：hook 用和播放器相同的規則整理目標，再判斷服務。判斷不出服務時一律拒絕，例如變數、`$(...)`、`xargs`、非 ASCII 的網域、不合格式的 id。目標請寫成字面的 id 或網址。
- 反引號與命令替換（DEF-HOOK-BACKTICK，bae709a）：播放指令的參數有反引號、`$(...)`、`<(...)`、`>(...)`、here-string 或 heredoc 時，hook 一律拒絕。註解只在 `#` 是字的開頭時才算。
- 已知缺口：用 alias 或函式把播放器改名後，hook 看不到播放器，不要求租約。lead 發放租約時，確認播放指令直接寫出執行檔的路徑。
- Disney+ 實測只由 qa 執行，要先有 Disney+ 的登入（`omniplay login disney`，使用者自己輸入）。

### 第 2 路租約（NF-LEASE-TRIAL #214，LEASE-2WAY #229）

- 每個服務最多 2 個租約：原路 1 個，第 2 路 1 個。規則來源是 lead 決定 90 與 98。
- 第 2 路預設關閉。lead 依服務啟用：
  - Netflix：`tools/nflease.py trial on`
  - Disney+：`tools/nflease.py trial on --service disney`
  - 關閉時把 `on` 改成 `off`。
- 發第 2 路的條件：
  - 原路的持有者是任務 ID 以 `USER-` 開頭的任務，例如 `USER-BROWSE`、`USER-DSN`。
  - 第 2 路的持有者一定是 qa 的 pane。
  - 原路沒有 `UNRELEASED`，第 2 路沒有封鎖。
- 指令（Disney+ 在子指令後加 `--service disney`）：
  - 發放：`tools/nflease.py grant <TaskID> qa --slot trial [--minutes N]`，預設 30 分鐘。
  - 播放：`<主 tree>/tools/nflease.py run --slot trial -- <主 tree>/tools/headless.sh omniplay play <id>`
  - 歸還：`tools/nflease.py return <說明> --slot trial`
  - 收回：`tools/nflease.py revoke <原因> --slot trial`
  - 解除封鎖：`tools/nflease.py unblock --slot trial`（`clear` 相同）
- 第 2 路的限制：
  - 每個租約只能播 1 次，每次最多 `NF_TRIAL_MAX` 秒（預設 30）。只能無頭播放。
  - 第 2 路的指令不對原路的播放送訊號。
  - 收回時，工具比對記錄的 pid 與啟動時間。不相符時不送訊號，重用的 pid 不受影響。
- 同時播放數超過上限時，工具立刻停止第 2 路並封鎖：
  - Netflix：log 出現 `E123` 或 `CONCURRENT_STREAM_QUOTA_EXCEEDED`，封鎖原因 `E123`。
  - Disney+：log 出現 `同時播放的裝置數已達上限`（`PlayError::Quota` 的訊息），封鎖原因 `Quota`。
  - 工具不重試，並通知 lead 與 coordinator。
  - lead 至少等 10 分鐘才能解除封鎖。
- 有 license 但沒有 `license released` 時，工具封鎖第 2 路。包裝程序異常結束時，工具也封鎖第 2 路。lead 確認帳號狀態後再解除封鎖。
- 狀態檔與鎖檔依服務分開，原路的檔案與格式不變：

  | 服務 | 第 2 路狀態 | 開關 | 帳號鎖 |
  |---|---|---|---|
  | Netflix | `lease-trial.json`、`lease-trial.lock`、`state-trial.lock` | `trial.json` | `account.lock` |
  | Disney+ | `lease-disney-trial.json`、`lease-disney-trial.lock`、`state-disney-trial.lock` | `trial-disney.json` | `account-disney.lock` |

- `status` 的第 2 路行以 `trial ` 開頭。Disney+ 以 `disney trial ` 開頭，例如 `disney trial BLOCKED: Quota ...`。巡查列出 2 個服務、2 路的 `BLOCKED` 與 `UNRELEASED`。

### 使用者的 omniplay 程序（lead 決定 107 第 6 項）

- 使用者自己開的 omniplay 程序不算佔用。不是 qa 或 swe 開的程序，都算使用者的。
- qa 開始每一段前用 `pgrep -a omniplay` 檢查。看到使用者的程序時，記下 PID，繼續執行。
- 不停止、不截圖使用者的程序。
- 只有 qa 以外的程序正在播放時才停止，並通知 lead。正在播放的判斷：它的 pane 或 log 有 `license ok`，還沒有 `license released`。
- 使用者播放時，qa 用同一服務的另 1 路，上限照決定 98（每個服務 2 個）。

## 2026-12-14 10:31 租約（lead）

- coordinator 轉達使用者要求：確認 license 是否可取得。
- 10:31 lead 執行 `nfplay probe 81205851`：`movieId 81205851 duration 4431218`，登入有效。
- 10:31:57 `nflease.py grant G7-NET2 qa`（w1A:pD）。只播 1 次：81205851，license ok 後約 10 秒按 q，確認 `license released`，然後 return。
- 成功時，其他 5 次（G7-NET2、G7-NET3、G7-NET 條件 2、rc.1 的 DEF-EXIT-SEGV 2、DEF-CTRLC-UAF 1、2）等使用者答覆再排。
- E123 時 revoke，回報 coordinator。
- 10:3x qa 回報：收到「僅 1 次」之前，已按第一則核准啟動 6 次的腳本。第 1 次（site ok 前 Ctrl-C）已跑完，印 `interrupted before license`，結束碼 130，沒有送出 license 請求。之後 qa 停止腳本。lead 接受：這次沒有取得 license，不影響 E123 的確認。核准的 1 次播放在 300 秒間隔後（約 10:37:20）開始。
- 10:37:42 qa 歸還租約：核准的 1 次播放（81205851）取得 license，按 q 結束，log 有 `license released`。E123 沒有再出現，license 可以取得。其他 5 次驗收等使用者答覆，lead 收到 coordinator 轉達後再 grant。

## 2026-12-14 G7-PLAY 播放申請（lead 審核）

qa 申請 8 次播放，計畫寫在 `handoff/G7-PLAY-qa.md`。lead 的意見：

- 第 1～6、8 次：同意。順序照計畫，每次間隔 310 秒，每次確認 `license released` 才做下一次。
- 第 7 次（REQ-PLAY-092，release 注入失敗）：故意讓 release 失敗，license 會留在伺服器，直到伺服器逾時為止，之後的播放可能回 E123。
  - 排在最後一次。
  - 之後至少 30 分鐘內不排任何播放。
  - 播完後通知 coordinator，請使用者知道帳號的播放名額可能被暫時占住。
- 「關窗」改用 `key=q`：接受。兩者都由 `ui::run` 返回後呼叫 `engine.finish()`，走同一條 release 路徑。G7-PLAY review 已確認這一點。
- REQ-PLAY-080（E123）：要使用者在網頁版占住名額，另外安排。

是否開始，等使用者答覆。之前另外 5 次舊驗收也在等同一個答覆。使用者同意後，lead 執行 `nflease.py grant G7-PLAY qa`。
- pm 補充（issue #21）：下列原本列在 G7 的 Netflix 驗收，併入 G7-PLAY 的同一張租約：DEF-EXIT-SEGV 條件 2、DEF-CTRLC-UAF 條件 1 與 2、Q-VTT-TSMAP。lead 的處理：
  - 盡量併入原本的 8 次，不增加次數。
    - DEF-EXIT-SEGV 條件 2：併入第 1 次（`key=q` 後有 `license released`）。
    - DEF-CTRLC-UAF 條件 1、2：併入第 3 次（SIGINT）。條件內容需要第 2 次 Ctrl-C 時，在第 3 次照做。
    - Q-VTT-TSMAP：第 1 次加 `NFVIEW_SUB_LANG=en`，記錄字幕的 cue 時間。和網頁版對照需要使用者，由 coordinator 安排。
  - 上限：之前等答覆的 5 次舊驗收（G7-NET2、G7-NET3、G7-NET 條件 2）也盡量併入。G7-NET2 的「site ok 前 Ctrl-C」不送 license 請求，不受 300 秒間隔以外的限制。總計最多 10 次 license。
  - 使用者答覆前不 grant。
- rc.1 的 3 項（qa 問 a/b/c）：lead 選 **b 的縮減版**，在同一張租約內用 `nfplay-rc` 播 2 次：
  - 第 1 次：按 q 結束，對應 DEF-EXIT-SEGV 條件 2。
  - 第 2 次：按 2 次 Ctrl-C，同時涵蓋 DEF-CTRLC-UAF 條件 1 的 release 與條件 2。
  - 理由：
    - 選 a 時，rc 報告要用 main 的結果代替，`release.py promote` 的條件（對這個 rc 的 qa 報告）不成立。
    - 選 c 會讓 v0.1.0 正式版等下一個 rc。
  - 排法：放在 G7-PLAY 第 7 次（release 失敗）之前。總計 11 次 license，上限從 10 次改成 11 次。
  - 仍然要等使用者答覆才 grant。
- G7-AV（9c5e9df 已合併）：qa 提議把 REQ-PLAY-101 效能量測與 `edit list` 行併入 G7-PLAY 第 8 次（播放 85 秒，量測 60 秒）。lead 同意，總次數不變（11 次）。口型確認需要使用者。
- 11:32 v0.2.0-rc.1 已出，`~/.local/bin/nfview-rc` 與 `nfplay-rc` 改成指向 v0.2.0-rc.1。lead 更新 Netflix 計畫：
  - G7-PLAY 的 9 次（含 G7-AV 的第 8 次）改用 `~/.local/bin/nfview-rc`，也就是 v0.2.0-rc.1。理由：promote 需要「對這個 rc 的 qa 報告」，用 rc 的執行檔播放，一次就同時完成 G7-PLAY、G7-AV 的驗收與 rc 報告。報告寫 `**版本：** v0.2.0-rc.1`。
  - v0.1.0-rc.1 的 2 次，原本寫 `nfplay-rc`。現在 `nfplay-rc` 指向 v0.2.0-rc.1，所以改用完整路徑 `~/.local/opt/nfplay/v0.1.0-rc.1/nfplay`，不要用 `nfplay-rc`。
  - 總次數仍是 11 次，仍要等使用者答覆才 grant。
- qa 申請把 B1（issue #5）、B2（issue #17）、B3（issue #20）的真實帳號項目併入 G7-PLAY 租約。lead 決定：
  - 同意併入同一張租約，license 次數不變（11 次）。仍然要等使用者答覆才 grant。
  - 執行檔用主 tree 的 `./target/release/nfview`。B1～B3 合併在 v0.2.0 切線之後，不在 v0.2.0-rc.1 裡。
  - 一律經 `tools/nflease.py run -- ...` 執行。理由：catalog 也用同一個帳號的 cookie 與 MSL，經租約執行可以確保不和播放同時進行。
  - catalog 與 browse 不取 license，不受 300 秒間隔限制。和播放之間不用等。
  - 排在 11 次播放之前，先做完：
    1. B1：B0 文件第 7 節 Q2、Q4、Q5、Q7、Q8、Q10、Q12、Q13，用 catalog 指令。每個指令只跑 1 次，結果寫進 `docs/qa/B1.md`。
    2. B2＋B3：browse 加主 tree 的 `tools/headless.sh` 字首，看 REQ-BRW-010、012、020、021、030、040、060。用 headless 截圖和網頁版對照，對照需要使用者時由 coordinator 安排。
  - browse 只瀏覽，不在 browse 裡開始播放。main 的 browse 還沒有播放功能（B3-PLAY 未合併），如果出現播放入口，也不要按。
  - log 與截圖不可含 cookie、金鑰、帶 query 的網址。海報網址的 query 不寫進報告。
  - catalog 請求連續失敗 3 次（例如 401、403、429）就停止，return 租約並通知 lead。不要重試或重新登入。
- qa 申請把 B3-PLAY（issue #32）的真實帳號驗收併入 G7-PLAY 租約（A、B、C 共 5～6 次 license）。lead 決定：同意，縮減成 A、B 兩段，最多 5 次 license。仍然要等使用者答覆才 grant。
  - A（2 次）：照 qa 計畫。「繼續觀看」第 1 部影集 → 詳細頁 → 播 1 集 85 秒（第 10～70 秒量 60 秒）→ Esc → 立刻再播 20 秒 → Q → q。涵蓋 REQ-BRW-022、062。
  - B（最多 3 次）：B 與 C 合併成 1 段，選 1 部電影：
    1. 按播放後在「準備播放…」按 Esc 取消。如果取消時已取得 license，log 要有 release。
    2. 再按播放，播 15 秒後送 1 次 SIGINT 給 nfview。確認 `via=Ctrl-C`、`license released`、結束碼 130。
    - 去掉「電影播 30 秒 → Esc」：它和 A 的 Esc 走同一條路徑（`end_play`），A 已經涵蓋。
    - C 不能用 G7-PLAY 第 3 次代替：那是 play 指令的路徑，browse 的 Ctrl-C 是另一條路徑（B3-PLAY review F1 修的就是這裡）。
  - 同一個 browse 程序內的連續播放不受 300 秒間隔限制（驗收要求「立刻再播」）。A 與 B 之間照 300 秒。
  - 順序：B1～B3 的 catalog 與 browse 之後、G7-PLAY 第 1 次之前。A 先，B 後。
  - 停止條件：任何一次結束後沒有 `license released`，或下一次出現 E123，就停止，return 租約並通知 lead。不要繼續後面的播放。
  - REQ-BRW-062 的 Netflix 對照用 G7-PLAY 第 8 次的數字，不另外播。
  - 總數：G7-PLAY 11 次，加 B3-PLAY 最多 5 次，共最多 16 次。REQ-PLAY-092（release 失敗）仍排在最後，之後 30 分鐘不排播放。
- 12:30 使用者決定（coordinator 轉達）：租約由 lead 核准，不用再等使用者。條件：同一時間 1 個、一定要歸還、lead 可以隨時要求歸還（revoke）。
- 12:2x lead 執行 `nfplay probe 81205851`：`movieId 81205851 duration 4431218`，登入有效。
- 12:28 lead grant G7-PLAY 給 qa（w1A:pD），`--minutes 240`，到 16:28。理由：最多 16 次 license，每次間隔 310 秒，加上播放時間約 2.5 小時，預設 120 分鐘不夠。
- 執行順序（每一項都經 `tools/nflease.py run -- ...`）：
  1. B1～B3 的 catalog 與 browse（不取 license）。catalog 指令盡量放在同一次 `run` 裡（例如 1 個 shell 腳本），避免每次 `run` 之間的 300 秒間隔。
  2. B3-PLAY A 段（2 次），再 B 段（最多 3 次）。
  3. G7-PLAY 第 1～6 次、第 8 次（含 G7-AV），用 `~/.local/bin/nfview-rc`（v0.2.0-rc.1）。
  4. v0.1.0-rc.1 的 2 次，用 `~/.local/opt/nfplay/v0.1.0-rc.1/nfplay`。
  5. G7-PLAY 第 7 次（REQ-PLAY-092，release 失敗）最後。播之前先通知 lead，lead 通知 coordinator 後回覆 qa 才播。播完立刻 return，之後 30 分鐘不排播放。`run` 會回報 `unreleased`，屬預期。
- 停止條件：除了第 7 次以外，任何一次 `unreleased` 或 E123，就停止，return 租約並通知 lead。
- 到 16:28 還沒做完時，先 return，通知 lead 剩下的項目，lead 再 grant。
- 12:29 qa 的 B1 catalog 連續 3 次失敗（`reactContext without authURL or memberapi`），照停止條件 return（`handoff/NETFLIX-B1-qa.md`）。沒有取 license。lead 開 issue #50（DEF-CATALOG-SITE）交 triage 查根因。B1～B3 與 B3-PLAY 等修正合併後再排。
- 12:3x lead 重新 grant G7-PLAY 給 qa，`--minutes 200`，到 15:50。範圍：G7-PLAY 第 1～6、8、9 次與 rc-1、rc-2，第 7 次最後，播之前先通知 lead。順序與停止條件不變。
- 12:46:15 G7-PLAY 第 3 次（s3，SIGINT）`unreleased`，結束碼 130。原因：第 1 次 SIGINT 後，release 還在進行，qa 的腳本照計畫送第 2 次 SIGINT（DEF-CTRLC-UAF 條件 2），程式照設計 `_exit(130)`，不等 release。license 會留在伺服器直到逾時。
  - 根因是 lead 的計畫錯誤：之前把 DEF-CTRLC-UAF 條件 2（release 中第 2 次 Ctrl-C 立刻結束）併進 Netflix 的第 3 次。這個條件本身就會跳過 release，不能用 Netflix 測。
  - lead 決定：
    1. 12:46 起 30 分鐘不播放（到 13:17）。之後繼續第 4 次。第 4 次出現 E123 就停止並 return，lead 再排時間。
    2. 之後所有 Netflix 播放都不送「release 中的第 2 次 SIGINT」。第 1 次 SIGINT 後等 `license released`，最多等 30 秒。
    3. rc-2（s11，v0.1.0-rc.1，原本按 2 次 Ctrl-C）改成只送 1 次 SIGINT，等 `license released`。
    4. DEF-CTRLC-UAF 條件 2（第 2 次 Ctrl-C 立刻結束、沒有 SEGV）改用公開測試內容（Sintel）驗收，main 與 rc 各 1 次。Sintel 不占 Netflix 名額。
  - s3 的條件 1（第 1 次 SIGINT 開始 release、沒有 SEGV）依 log 判定；release 是否完成這次無法判定，第 4 次以後的 SIGINT 項目再看。
  - 更正第 3 點（lead 決定 49）：rc-2 是 nfplay（v0.1.0-rc.1），nfplay 在 release 期間的第 2 次 Ctrl-C 只印提示、release 照常完成，這正是要驗的 DEF-CTRLC-UAF 條件 2。rc-2 照原計畫在 release 期間送第 2 次 SIGINT，確認印出 `finishing license release` 後 release 完成。不送第 3 次。nfview 的播放不送第 2 次。
- 13:2x qa 申請追加（`handoff/DEF-NFVIEW-CTRLC2-qa.md`）。lead 決定：
  1. DEF-NFVIEW-CTRLC2 條件 1：同意加 1 次。主 tree `./target/release/nfview`（d7bffe5 以後），播放中送 1 次 SIGINT，release 期間再送 1 次，不送第 3 次。這次合併後 release 期間的第 2 次只提示，license 會釋放，不違反決定 49。停止條件照 qa 寫的。
  2. DEF-CTRLC-UAF 條件 2（Sintel）：4 次都是 130、沒有 core，接受。main 的提示 `stopping before license` 只在沒有 release 連結的內容（Sintel）出現，Netflix 有 release 連結，不開缺陷。
  3. 租約內的順序（到 15:50；15:50 前做不完就 return，lead 再 grant）：
     1. G7-PLAY 第 4、5、6、8、9 次，rc-1、rc-2。
     2. issue #50 的 `catalog home 3 3`。
     3. DEF-NFVIEW-CTRLC2 的 1 次。
     4. `catalog home` 通過時：B1～B3 的 catalog 與 browse、B3-PLAY A（2 次）與 B（最多 3 次）、B4-WIRE 與 B4-FIX 的真實帳號項目（最多 3 次 license，qa 先在 `handoff/G7-PLAY-qa.md` 寫出步驟再播）。
     5. G7-PLAY 第 7 次（release 失敗）最後，播之前通知 lead。之後 30 分鐘不播。
  4. G7-RETRY 的 REQ-PLAY-085 與 REQ-PLAY-080 需要使用者在網頁版占名額，不在這張租約。lead 另外請 coordinator 安排。
- 13:3x lead 核對 qa 的追加步驟（`handoff/G7-PLAY-qa.md` 最後一段）：同意。
  - b4a 的 `NFVIEW_INJECT_NET_ERR=60:30:msl` 也會擋 MSL 的 release。腳本第 100 秒按 q，在注入結束（第 90 秒）之後，release 不受影響。若 release 失敗（log 有 `license release failed`），照停止條件處理。
  - b4a～b4c 會改變帳號上 81205851 的「繼續觀看」位置（b4c 播到片尾，最後停在約 300 秒）。這是驗收的預期副作用。
- 13:4x qa 申請 DEF-BROWSE-CTRLC 的 Netflix 驗收再加 1 次（bc，`handoff/DEF-NFVIEW-CTRLC2-qa.md` 第 4 節）：同意，排在 b4c 之後、第 7 次之前。
  - 1.5 秒的時間點不一定在 `license ok` 之後。若 `license ok` 之前就取消，這次不算 Netflix 驗收，不重試，qa 回報 lead 後照順序往下做。
  - 到 15:37 還沒開始就不播，和其他項目相同。
- 13:5x coordinator：使用者現在要做 REQ-PLAY-080、085 的 E123 驗收。lead 的安排（用 qa 目前持有的 G7-PLAY 租約，不另外 grant）：
  - 準備：qa 做完目前正在跑的那一項就暫停腳本，不開始下一項，保留租約。準備好 e1、e2 的指令，回覆 lead，等 coordinator 的「使用者已在網頁版播放」才開始。
  - e1（REQ-PLAY-080，v0.2.0 的 rc 報告）：`~/.local/bin/nfview-rc play 81205851`（v0.2.0-rc.1，沒有重試按鈕）。看 E123 畫面的文字與結束碼，畫面出現後約 10 秒按 q。
    - 沒有 E123（方案可同時播 2 個）：照停止條件等 `license released`，回報 coordinator，等使用者再開 1 個播放後重做 e1。
  - e2（REQ-PLAY-080 main ＋ REQ-PLAY-085）：e1 之後照 300 秒間隔，使用者繼續占著名額。主 tree `./target/release/nfview play 81205851`。
    - `NFVIEW_UI_SCRIPT` 從第 30 秒起每 30 秒 `key=enter`，到第 900 秒為止（重試間隔 10 秒，連按不會累積）。使用者還在播放時，每次重試都回 E123，不占名額。
    - 第 1 個 E123 畫面出現後，回報 coordinator（080 的 main 結果）。coordinator 請使用者停掉網頁播放。
    - 下一次重試成功時 log 有 `[play] retry after E123 (attempt n)` 與 `playing after retry`。之後 20 秒送 1 次 SIGINT，等 `license released`（最多 30 秒）。
    - 判定 085：E123 那幾次沒有 release；成功那次 `license ok` 與 `license released` 各 1 次；結束碼 130。
    - 第 900 秒還沒成功：按 q 結束，回報 coordinator 與 lead。
  - 截圖：E123 畫面用 headless 的截圖（不截桌面），存在 qa 自己的目錄，不含帳號資料。
  - e1、e2 做完後，照原順序繼續（catalog home、cc2、B 系列、bc），第 7 次最後。
- 13:3x qa 申請 bt（DEF-BRAND-TEXT，`NFVIEW_INJECT_NET_ERR=0:60:msl`，不取 license）：同意，排在 bc 之後、第 7 次之前。注入從第 0 秒到第 60 秒，第 20 秒按 q 時注入還在，所以沒有 license 要 release；判定 `license ok` 0 次。到 15:37 還沒開始就不跑。
- 15:39 qa return G7-PLAY（15:37 到了，下一項沒有開始）。最後一次播放 15:34:45 結束，`nflease.py status` holder none，沒有新的 unreleased。lead 決定：qa 列出還沒做的項目再申請 1 張租約，lead 照原順序 grant，第 7 次仍排最後（播前通知 lead，之後 30 分鐘不播）。
- 15:4x qa 申請續租（`handoff/G7-PLAY-qa.md` 最後一段）：lead 同意，`grant G7-PLAY w1A:pD --minutes 90`，到 17:10。順序照 qa 的表：B3-PLAY A → B3-PLAY B → b4a～b4c → bc → bt → 第 7 次。最多 10 次 license、8 次 run。到 16:57 還沒開始的項目不播，return，通知 lead。第 7 次播前通知 lead，之後 30 分鐘不播。E123 e1、e2 不在這張租約（決定 52 選做）。B1 搜尋 no results 交 triage（issue #81）。
- 16:0x lead 追加（issue #81 DEF-SEARCH 驗收條件 3，0 次 license）：在目前的 G7-PLAY 租約內，下一個 300 秒間隔中執行主 tree 的 `catalog details 80057281` 與 `catalog seasons 80057281`，都經 `tools/nflease.py run --`。判定：季數 ≥ 4，`details` 與 `seasons` 的季數相同。這個 id 在台灣區不存在時，回報 lead，不再試其他 id。結果貼 issue #81。
  - qa 更正：`nflease.py run` 在 300 秒間隔內一律拒絕（含 catalog）。季數檢查改成 1 次獨立的 run（details 與 seasons 同一次，0 次 license），排在 b3b 之後、b4a 之前（約 15:58）。後面各項延後約 5 分鐘，仍在 16:57 前開始。lead 同意。
- 16:2x qa 第 7 次播前通知（其他項目都做完，6 次 license 都釋放）。lead 已通知 coordinator，核准第 7 次：照 qa 的指令（nfview-rc，`NFVIEW_INJECT_NET_ERR=60:600:msl`，第 70 秒 q）。播完立刻 return，之後 30 分鐘不播，期間 lead 不 grant 新租約。
- 16:30:11 第 7 次結束：結束碼 0，`license ok without license released`。這是第 7 次預期的結果（故意讓 release 失敗），不是缺陷。17:00:11 前不播，lead 不 grant。
- 16:4x lead grant `DEF-SEARCH` 給 qa（50 分鐘）。只做 issue #81 的搜尋驗收：1 次 run，0 次 license。17:00:11 之前不開始。做完立刻 return。
- 17:0x qa return `DEF-SEARCH`（issue #81 搜尋驗收，rc=0，0 次 license）。結果見 issue #81。
- 17:0x qa 申請 `RC-v0.2.0`（`handoff/RC-v0.2.0-qa.md`，rc.2 的 11 次 run、11 次 license）：lead 同意，grant 90 分鐘。照 qa 表的順序，第 7 次最後，播前通知 lead，之後 30 分鐘不播。到期前 13 分鐘還沒開始的項目不播，return，通知 lead。第 8 次的 CPU 只記錄，不判定（量測不經 lowload，決定 53）。
- 17:18 qa return `RC-v0.2.0`：第 1、2 次 PASS（都已 release），第 3 次（17:17:25）真實 E123，沒有取得 license，SIGINT 後結束碼 130。使用者正在試用 rc.2，名額可能被使用者的播放占用。lead 決定：
  1. 17:35 後 qa 申請續租，lead grant 75 分鐘，從第 3 次開始，順序不變。續租的第 1 次又 E123 時停止，return，lead 在 18:00 後再試 1 次。
  2. 第 3 次的 E123 是 rc.2 上的真實 E123：畫面訊息、沒有取得 license，可以當 REQ-PLAY-080 前半段的證據（rc.2）。續租的第 1 次成功取得 license，就是「名額空出後重新執行，10 秒內開始播放」的後半段（記錄從啟動到 `playing title` 的秒數）。qa 寫進 rc.2 報告，是否改判由 pm 決定。
- 17:35 qa 續租 `RC-v0.2.0`（`handoff/RC-v0.2.0-qa.md` 最後一段）：lead 同意，grant 75 分鐘。從第 3 次開始，9 次 run、9 次 license，第 7 次最後（播前通知 lead）。續租第 1 次又 E123 就停止 return，lead 18:00 後再 grant 1 次。
- 18:16:20 `RC-v0.2.0` 在 rc11 步驟結束：結束碼 -2（程序被 SIGINT 結束，沒有自己處理），`license ok without license released`，qa 已 return。這不是計畫中的 unreleased（第 7 次還沒播）。lead 決定：18:46:20 前不播；qa 先寫出 rc11 是哪一項、送訊號的時間點與 log 尾段，lead 判斷是 rc.2 的缺陷還是腳本問題，之後再決定第 7 次與剩下的項目。
- 18:3x lead 決定（qa 問第 7 次與 2 個沒測到的項目要不要另發租約）：先不發。DEF-RC2-SIGINT（issue #86，swe-58）是 v0.2.0 的缺陷，修正後要出 rc.3。`docs/workflow/release.md` 規定「對舊 rc 的判定不算」，在 rc.2 上播的結果之後不能用。等 rc.3 出來，一張租約做：G7-NET2 第 1 項（0 次 license）→ G7-NET 第 2 項 → rc-2（DEF-CTRLC-UAF 條件 2）→ 第 7 次（最後，播前通知 lead）。rc.2 的其他結果能不能沿用到 rc.3，請 pm 決定。
- 18:2x pm 決定 rc.3 可以沿用 rc.2 的結果（`handoff/KICKOFF-pm.md` 最後一節）。lead 核對 rc.3 的 diff（triage commit 992e1ba）：只改 `src/player.rs` 的 `install_signal_handler`、新增 `reclaim_signals`、mpv 啟動函式加 1 行，以及 `src/bin/nfplay.rs` 的 `test_play`。這些函式只有 nfplay 的程式呼叫（`src/netflix.rs:288`、`:320`，`src/bin/nfplay.rs:63`、`:100`）。nfview 不呼叫，`set_license_held` 沒有改。swe-58 的最終 diff 合併前由 review 再確認一次。
- lead grant `RC-v0.2.0` 給 qa（40 分鐘），只播第 7 次（nfview-rc，rc.2）。18:46:20 之前不開始。播前通知 lead，lead 通知 coordinator。播完立刻 return，之後 30 分鐘不播。G7-NET 第 2 項、G7-NET2 第 1 項、rc-2 等 rc.3。
- 18:40 platform 出 `v0.2.0-rc.3`（`0eea37a`，含 DEF-RC2-SIGINT）。`nfview-rc`、`nfplay-rc` 改指向 rc.3。qa 在第 7 次開始前停下，沒有播。
- 18:40:50 lead revoke 後重新 grant `RC-v0.2.0` 給 qa，到 20:00。全部在 rc.3 播，順序：G7-NET2 第 1 項（0 次 license）→ G7-NET 第 2 項 → rc-2（DEF-RC2-SIGINT 驗收條件 3）→ 第 7 次（G7-PLAY、REQ-PLAY-092，預期 unreleased）。
- 第 1 次 run 在 18:46:20 之後開始（rc11 的 unreleased 後 30 分鐘）。run 間隔照 `nflease.py` 的 300 秒。
- 前 3 次任何一次出現非預期的 unreleased 或 E123：停止，立刻 return，通知 lead。第 7 次播前通知 lead，lead 通知 coordinator。第 7 次後 return，30 分鐘不播。
- 18:46～19:08 qa 在 rc.3 播 n2、n9、rc9、rc11 與 sb（主 tree nfview，截圖拒絕）。license 都已釋放，沒有 E123。n9 沒測到，由 pm 判定，不重播。
- 19:08 lead 核准第 7 次（nfview-rc，rc.3），19:13:16 後開始，已通知 coordinator。播完 return，之後 30 分鐘不播。
- 19:14:45 第 7 次（rc.3 nfview-rc，REQ-PLAY-092）結束，exit 0，license 沒有釋放。這是預期結果（注入網路錯誤）。19:44:45 前不播 Netflix。
- 22:47 lead grant `RC-v0.3.0` 給 qa（90 分鐘），照 `handoff/RC-v0.3.0-qa.md`：10 次 run，最多 9 次 license，rc.1 執行檔。沒有預期的 unreleased。停止條件照申請：E123、`LEASE WARN`、`license release failed`、license 沒有釋放、catalog 連續失敗 3 次，出現時停止、return、通知 lead。做完立刻 return。
- 22:48 qa 的腳本第 1 步之前就停止（`lease deadline`），沒有播放，沒有用到 license，qa 已 return。可能原因：租約到期時間 00:17 跨過午夜，腳本把它當成今天的 00:17。lead 重新 grant 90 分鐘，內容不變。qa 改用 epoch 秒數計算到期時間後再開始。
- 23:45 qa return `RC-v0.3.0`：申請的 10 次 run 做到 rc11，歸還時沒有警告。結果等 qa 的報告。
- 23:46 qa 報告 `RC-v0.3.0` 完成（`handoff/RC-v0.3.0-qa.md` 最後一段）：10 次 run，9 次 license 都有 `license released`，沒有 E123、`LEASE WARN`。lead 沒有後續的播放安排。
- 01:20 lead grant `G6-SEEK-FIX2` 給 qa（30 分鐘），照 `handoff/G6-SEEK-FIX2-qa.md`：2 次 run、2 次 license，main 的執行檔（含 a84161e）。停止條件照申請。做完立刻 return。
- 01:29 qa return `G6-SEEK-FIX2`，歸還時沒有警告。結果等 qa 的報告。
- 01:30 qa 報告 `G6-SEEK-FIX2` 完成：2 次都有 `license released`，沒有 E123。Netflix 跳轉都是 `lowres=off reason=notrack`（決定 64 補充 2）。
- 03:52 lead grant `R-UXDATA` 給 qa（30 分鐘，到 04:22），照 issue #138 的 B 部分：網頁版 Chrome（CDP 9336）播 1 集，不經 `nflease.py run`。播完關閉播放頁，回到首頁，再 return。期間不可以有 omniplay 的 Netflix 播放。
- 補記：A 部分（不需要租約）期間，網頁版詳細頁與首頁主打區的預告自動播放，有 `licensedmanifest` 與 `pbo_licenses`。之後在網頁版觀察時，看首頁與詳細頁也要先申請租約。
- 04:00 qa return `R-UXDATA`：網頁版播了第 1 集，倒數結束後自動播放第 2 集約 5 秒才關閉（指示是倒數結束前關閉）。lead 確認時網頁版的分頁不在播放頁。結果等 qa 的報告。
- 08:31 lead grant `DEF-CDM-CERT-BLOCK` 給 qa（15 分鐘，到 08:46）：7ae9ebc 的 build 播 1 部約 90 秒，確認 CDM 改在 `cdm-call` 執行緒呼叫後，Netflix 的 license、播放、release 都正常。用 `nflease.py run`。
- 08:40 qa return `DEF-CDM-CERT-BLOCK`。結果等 qa 的報告。
- 08:41 qa 報告 `DEF-CDM-CERT-BLOCK` 的 Netflix 確認：license ok，播放 89 秒，dropped 0，`license released`。CDM 改在 `cdm-call` 執行緒呼叫後，Netflix 路徑正常。
