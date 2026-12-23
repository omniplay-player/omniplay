# TD-PLAYER-LEASE：播放器自己在沒有租約時拒絕播放

狀態：設計草案，等 lead 決定（決定 151 Q3、170、171）。本文件不含程式。
任務：issue #533。設計者：design-251。

## 0. 摘要

- 現況：只有 hook（`tools/hooks/display_guard.py`）在 agent 執行指令前檢查租約。hook 只做靜態解析，防得了誤用，防不了包裝腳本、alias、`bash -c` 變形。
- 結論（lead 決定 172）：不實作。本文件留作研究紀錄。
- 現有的 `OMNIPLAY_PLAY_ONLY`（DEF-LEASE-SVC-GUARD）只限制「已經有租約的那一次執行」可播哪個服務。沒有設變數時，所有服務都能播。所以 agent 不經 `nflease.py run` 直接執行播放器，播放器不會擋。
- 建議：播放器在 agent 環境下（`CLAUDECODE` 有設），對真實服務的播放要求「這次執行是 `nflease.py run` 的子孫程序」，並在送出任何 Netflix 或 Disney+ 請求前檢查（推薦方案 B）。使用者自己的終端機沒有 `CLAUDECODE`，不受影響。
- 安全上限要先說清楚：agent 和使用者是同一個 OS 帳號。刻意要繞過的 agent 一定繞得過（例如清掉環境變數）。本方案的目標是：擋掉誤用與包裝腳本，讓繞過變成「必須明確做的動作」，並且留下 log 可查。

## 1. 在哪裡檢查（問題 1）

兩處都檢查，用同一個函式：

| 檢查點 | 位置 | 理由 |
|---|---|---|
| 入口 | 現有 `playguard` 的呼叫點：`commands/play.rs` 的 `guard`、`browse.rs` 的 `play_only` 檢查、`trailer.rs`、`commands/mfprobe.rs` | 在讀登入檔、建立網路連線之前拒絕。訊息最清楚 |
| 後盾 | Netflix 的 `fetch_manifest`、`fetch_trailer_manifest`（`src/netflix.rs`）與 `LicenseSteps::license`；Disney+ 對應的 manifest 與 license 函式 | 新增的入口漏掉檢查時，仍然在第一個服務請求前擋下 |

- 不只擋 license：manifest 請求也用帳號的 MSL 與 cookie，也會產生「同一帳號同時使用」的訊號。決定 151 已要求 catalog 也經租約。
- 入口檢查的順序：解析參數 → 租約檢查 → 讀登入檔 → 網路。租約檢查失敗時，不讀登入檔。
- `--fake`（公開測試內容）不是服務，不檢查，與 `playguard` 現況相同。
- 新增 `src/leaseguard.rs`（一個功能一個檔）。`playguard.rs` 保留，`leaseguard` 在它之上加「必須有租約」這一層。lead 實作前先建空檔與 `lib.rs` 清單行。

## 2. 怎麼確認這次執行有租約（問題 2）

### 2.1 三種證明方式

| 方式 | 播放器怎麼驗 | 誰能偽造 |
|---|---|---|
| E. 環境變數 | `OMNIPLAY_PLAY_ONLY` 有設且等於服務 | 任何人，一行 `export` |
| S. 狀態檔加祖先程序 | 讀 `nflease.py` 的狀態檔：有 holder、未過期、服務相符、`running_pid` 是自己的祖先程序 | 要改狀態檔，並且要把播放器掛到 `running_pid` 底下（或偽造 pid） |
| N. S 再加 nonce | `run` 開始時產生 128 位元隨機值，寫進狀態檔，同時放進子程序環境 `OMNIPLAY_LEASE_NONCE`。播放器要兩邊相同 | 要讀狀態檔取得 nonce，再設環境變數 |

### 2.2 現有狀態檔可直接使用的欄位

- Netflix 主路：`lease.json`。Disney+：`lease-disney.json`。第 2 路：`lease-trial.json`、`lease-disney-trial.json`。
- `holder`：`task`、`pane`、`since`、`expires_ts`、`expires`（第 2 路另有 `runs`；home 的租約另有 `machine`、`grant_id`）。
- `running`、`running_pid`：`run` 在 `Popen` 之後寫入（`tools/nflease.py` 的 `c_run`）。第 2 路另有 `running_start`（程序啟動時間，防 pid 重用）。
- `last_end`、`unreleased`、`blocked`。

目前主路沒有 `running_start`。方案 S 與 N 需要新增（見 2.4）。

### 2.3 結論

- 方案 E 防不了任何事：現況就是它。
- 方案 S 的偽造要求「寫狀態檔」。這個動作會和 `flock` 的 `update()` 衝突，`status` 會顯示出不對的 holder，巡查看得到。agent 要這樣做必須是刻意的。
- 方案 N 比 S 多一道：agent 要讀狀態檔才拿得到 nonce。對同一個 OS 帳號，這道門的實際價值低（讀檔不需要權限），但可以擋住「照抄舊指令列」和「log 外洩 nonce 之後重用」的情況，因為 nonce 每次 `run` 重新產生。
- 本設計不用簽章（HMAC）。金鑰必須放在 agent 讀得到的檔案，簽章不增加安全性，只增加複雜度。

### 2.4 `nflease.py run` 要改的地方

- `c_run` 與 `run_trial` 在 `Popen` 之前產生 nonce。
- `Popen` 之後，和 `running_pid` 一起寫入 `running_nonce`、`running_start`（主路新增）。
- 環境變數：除了現有 `OMNIPLAY_PLAY_ONLY`，加 `OMNIPLAY_LEASE_NONCE`。
- `run` 結束時，`fin()` 清掉 `running_nonce`。
- 狀態檔位置由 `NF_LEASE_DIR` 決定，沒設時用 `~/.local/state/nfplay`（程式用 `Path.home()`，文件與程式都不寫死家目錄）。播放器用同一個規則找檔案：先看 `NF_LEASE_DIR`，沒有就用 `$HOME/.local/state/nfplay`（Windows 用 `Path.home()` 等價的 `USERPROFILE`）。
- 播放器只讀這些狀態檔，不讀 `~/.config/omniplay/` 下任何登入檔。

## 3. 使用者與 agent 的分辨（問題 3）

| 做法 | 說明 | 評價 |
|---|---|---|
| a. 環境變數 `CLAUDECODE=1` | Claude Code 對它啟動的 Bash 與子程序設定。使用者自己的終端機沒有 | 推薦。分辨的是「這個程序是不是 agent 啟動的」，正是要擋的對象 |
| b. `HERDR_PANE_ID` | herdr pane 都有。使用者自己也常在 herdr pane 裡操作 | 不用。會誤擋使用者 |
| c. 有沒有 TTY | agent 的 Bash 沒有 TTY | 不用。`headless.sh`、`run` 的管道、使用者的背景工作都會混淆 |
| d. 使用者專用執行檔（另一個 build 或 `omniplay-dev` 的路徑） | 看執行檔路徑 | 不用。agent 也會呼叫 `omniplay-rc`，路徑不穩定 |
| e. 所有人都要租約，使用者也要 | 簡單 | 違反本題限制：使用者自己播放不能被擋 |

規則：

- `CLAUDECODE` 有設且非空，並且播放目標是真實服務（Netflix 或 Disney+）：要求租約證明（方案 S 或 N）。
- 其他情況：行為不變（使用者的 `omniplay-dev browse` 照常播）。
- `OMNIPLAY_PLAY_ONLY` 的行為不變：有設就限制服務。

已知限制：

- agent 可以 `env -u CLAUDECODE` 後再執行。這是刻意繞過，hook 的字串比對也看得到 `CLAUDECODE` 字樣（可加進 hook 的拒絕清單，見第 6 節）。
- 其他 agent 工具（非 Claude Code）不一定設 `CLAUDECODE`。本專案的 agent 都是 Claude Code，所以可行。[待確認] lead 在 swe 與 qa 的 pane 執行 `env`，確認有 `CLAUDECODE`。Windows（win-lead）也要確認。
- 使用者在 agent 的對話裡請 agent 啟動 `omniplay-dev browse`（例如 `USER-BROWSE`、`USER-DSN` 任務）：agent 啟動的程序有 `CLAUDECODE`，方案 B 會要求租約。這會擋住使用者自己的播放，並占住唯一的 1 張租約。這是方案 B 的根本問題，和決定 169 的本意不符。讓使用者路徑免檢查的標記（例如另一個環境變數），agent 也能設，沒有防繞過的效果。本文件原本把這點寫成「行為正確」，已更正。

## 4. home（Windows）與本機（Linux）的差異（問題 4）

| 項目 | 本機（Linux，lead 的機器） | home（Windows） |
|---|---|---|
| 租約的紀錄 | 狀態檔 `lease*.json`，含 `holder`、`running_pid`。這是唯一的 holder 紀錄 | 沒有 holder。只有一張票 `ticket-<服務>.json` |
| 票的欄位 | 無 | `grant_id`、`service`、`task`、`pane`、`expires_ts`、`max_seconds`、`state`（`ready`、`running`、`ended`、`revoked`、`returned`）、`result` |
| 播放器驗什麼 | holder 未過期、`running_pid` 是祖先、nonce 相符 | 票 `state=running`、未過期、`running_pid` 是祖先、nonce 相符 |
| 祖先程序檢查 | 讀 `/proc/<pid>/stat` 往上走（`running_start` 對 `starttime`） | 用 Toolhelp 取得父程序鏈。`nflease.py` 在 home 用 Job Object 啟動播放，Job 也可以當證明（播放器查自己是否在該 Job 內）。[待實作時選一個] |
| 新欄位 | `running_nonce`、主路 `running_start` | ticket 新增 `running_pid`、`running_start`、`running_nonce`。`receive` 寫入的欄位不變，`run` 在 home 啟動後寫入 |
| 時鐘 | 單機 | `receive` 已檢查兩台時鐘差不超過 30 秒（`SKEW`）。播放器用 home 本機時間比對 `expires_ts` |
| 路徑 | `NF_LEASE_DIR` 或 `~/.local/state/nfplay` | 同樣的規則，`Path.home()` 在 Windows 指向使用者目錄 |

- 兩邊用同一個 `leaseguard` 函式，差別只在「讀哪個檔、哪個欄位」。函式的輸入是已解析的紀錄與祖先程序清單，方便單元測試。
- home 的 `lost()` 規則（`running` 但包裝程序已不在）仍然有效：包裝程序不在，票變成 `ended`，播放器驗證失敗。
- 第 2 路（trial）：播放器依 `OMNIPLAY_PLAY_ONLY` 的服務，兩個狀態檔（主路、第 2 路）都找，任一個證明成立即可。

## 5. 沒有租約時的行為（問題 5）

- 訊息（stderr，一行）：`[play] refused service=<服務> reason=no-lease`。`reason` 有 `no-lease`、`expired`、`not-descendant`、`nonce-mismatch`、`state-unreadable`。
- 給使用者的畫面（browse）：沿用 `Refused::message` 的位置，文字改成「無法播放：這個 agent 工作階段沒有播放租約。」
- 結束碼：新增專用值（建議 77，和 `UNKNOWN_EXIT`、130 不同）。qa 與 `nflease.py` 可以區分「被擋」與「播放失敗」。[待決定] lead 選碼。
- 不送任何 Netflix 或 Disney+ 請求。這包含：不讀登入檔（cookie、MSL 金鑰）、不連 manifest、不連 license、不連 catalog。
- 狀態檔讀不到、壞掉、版本不對：一律拒絕（fail closed），`reason=state-unreadable`。只有「不是 agent 環境」才放行。
- `play --fake` 不受影響。

## 6. 對現有 hook 與 `nflease.py run` 的影響（問題 6）

### `nflease.py run`

- 保留所有現有檢查（pane、鎖、300 秒間隔、到期、unreleased 偵測）。
- 新增：產生 nonce、寫 `running_nonce` 與 `running_start`、設 `OMNIPLAY_LEASE_NONCE`。
- `OMNIPLAY_PLAY_ONLY` 保留。`leaseguard` 用它決定要找哪個服務的狀態檔。
- 播放器版本比 `nflease.py` 舊或新時：舊播放器忽略 nonce（行為同現況）；新播放器遇到舊 `nflease.py`（沒有 nonce）在 agent 環境下拒絕，錯誤訊息要寫「更新 tools/nflease.py」。

### hook（`tools/hooks/display_guard.py`）

| 檢查 | 建議 | 理由 |
|---|---|---|
| 播放指令沒有 `nflease.py run` 就擋（`under_lease`、`lease_before`） | 保留 | 更早、更清楚的訊息，也是第一道防線。播放器的檢查是第二道 |
| 服務判斷（`lease_service`，DEF-HOOK-SVC） | 保留，不再擴充 | 判斷不出服務時一律拒絕，這個規則仍然有用。播放器端用 `OMNIPLAY_PLAY_ONLY` 與目標比對，不依賴它 |
| 反引號、`$(...)`、here-string 一律拒絕（DEF-HOOK-BACKTICK） | 播放器端驗證上線並由 qa 確認後，可以放寬 | 這條規則的目的是防繞過。繞過現在由播放器擋，不必再靠拒絕合法寫法 |
| alias、函式改名（已知缺口） | 不需要再列為缺口 | 播放器自己檢查，改名沒有用 |
| 新增：指令含 `CLAUDECODE` 字樣的 `env -u`、`unset`、`export CLAUDECODE=` | 擋下 | 針對本方案的繞過手法，成本低 |
| 新增：指令讀或寫 `~/.local/state/nfplay/` 的狀態檔 | 擋下（`nflease.py` 本身除外） | 擋住偽造狀態檔 |

建議順序：先上播放器檢查與新增的 hook 規則，一版之後再放寬反引號規則。

## 7. 方案比較與推薦（問題 7）

| | A. 環境變數反向（agent 環境一定要有 `OMNIPLAY_PLAY_ONLY`） | B. 狀態檔、祖先程序、nonce（推薦） | C. 租約代理程序（常駐 daemon，播放器向它要許可） |
|---|---|---|---|
| 怎麼證明 | 環境變數存在 | 狀態檔的 holder 加 `run` 的子孫程序加 nonce | 播放器用 Unix socket（Windows 用具名管道）向 daemon 要一次性許可 |
| 偽造成本 | 一行 `export` | 要改狀態檔，或讓程序掛在別人的 `running_pid` 底下 | 要連上 daemon。同一個 OS 帳號也連得上，但要明確寫程式 |
| 防得了的情況 | 誤用 | 誤用、包裝腳本、alias、`bash -c` | 同 B，另外可以做「一次許可一次播放」 |
| 防不了的情況 | 刻意繞過 | 同一個 OS 帳號的刻意偽造 | 同一個 OS 帳號的刻意連線 |
| 複雜度 | 低（約 20 行） | 中。`nflease.py` 加欄位；播放器新增一個模組，約 200 行，含 Windows 的祖先檢查 | 高。常駐程序、崩潰與重啟、兩個平台的 IPC、home 要另一套 |
| 對使用者的影響 | 無（使用者沒有 `CLAUDECODE`） | 無 | 要先啟動 daemon，增加故障點 |
| 對現有流程的影響 | 無 | `nflease.py run` 多寫 3 個欄位。home 的 `receive` 與 `run` 多寫欄位 | `nflease.py` 要大改 |

推薦 B。理由：

1. 它擋住問題真正出現的情況：不經 `run` 的直接執行與包裝腳本。A 做不到。
2. 它重用現有的狀態檔與 `run` 的鎖，不增加常駐程序。C 的額外安全性在同一個 OS 帳號下不成立。
3. 偽造 B 需要明確寫入狀態檔，hook 可以擋，`status` 與巡查看得到不一致，事後可查。
4. 對使用者沒有影響：判斷依據是 `CLAUDECODE`，使用者的終端機沒有。

不做的事：不做簽章、不做 daemon、不限制 `play --fake`。真正阻止刻意攻擊要靠不同的 OS 帳號或沙箱，不在本任務範圍。

## 8. 測試方法：不播 Netflix 的情況下怎麼驗（問題 8）

不需要真實帳號、不需要租約、不需要網路。

1. **單元測試（Rust）**：`leaseguard` 的檢查函式是純函式，輸入是環境、狀態紀錄、祖先程序 pid 清單。案例：
   - 不是 agent 環境 → 放行。
   - agent 環境，目標是 `--fake` → 放行。
   - agent 環境，沒有狀態檔 → `no-lease`。
   - holder 已到期 → `expired`。
   - `running_pid` 不在祖先清單 → `not-descendant`。
   - nonce 不同 → `nonce-mismatch`。
   - 服務不同（Disney+ 租約播 Netflix） → 拒絕。
   - 狀態檔壞掉 → `state-unreadable`。
   - 第 2 路證明成立 → 放行。
   - home 的票 `state=ready`（還沒開始）→ 拒絕；`running` 且祖先相符 → 放行。
2. **`tools/test_nflease.py`**：用暫時的 `NF_LEASE_DIR`，寫入假的 holder（現有測試已這樣做），執行 `nflease.py run -- <測試指令>`。測試指令印出 `OMNIPLAY_LEASE_NONCE` 與讀回的狀態檔欄位，檢查兩者相同、`run` 結束後 `running_nonce` 被清除。
3. **整合測試（不連網）**：新增一個小指令 `omniplay lease-check <服務>`，只呼叫 `leaseguard` 並以結束碼回報，不做任何網路。測試腳本設 `CLAUDECODE=1`、暫時 `NF_LEASE_DIR`：
   - 直接執行 → 結束碼 77，stderr 有 `[play] refused`。
   - 經 `nflease.py run -- ... lease-check netflix`（假 holder、假 pane） → 結束碼 0。
   - 包一層 `bash -c`、包裝腳本 → 仍然是 0（子孫程序），而不經 `run` 的包裝仍然是 77。
4. **「沒有請求」的驗證**：用暫時的 `HOME`（沒有登入檔）執行 `omniplay play <Netflix id>`，設 `CLAUDECODE=1`。檢查：stderr 是 `refused`，而不是「沒有登入」。順序證明租約檢查在讀登入檔之前。再用 `unshare -n`（無網路）執行，結果相同。
5. **hook 測試**：`tools/hooks/test_hooks_io.py` 加案例（`env -u CLAUDECODE`、寫狀態檔）。
6. **qa 驗收（實作後，0 次 license）**：qa 在自己的 pane 不經租約執行 `omniplay play <id>`，確認被拒、沒有 `play request` 行；經 `run` 才進入登入流程。真實播放仍只有 qa 在租約下做一次，用來確認正常路徑沒有被擋。

## 9. 實作範圍估計與風險

- 檔案：`src/leaseguard.rs`（新）、`src/lib.rs`（1 行）、5 個入口呼叫點、`netflix.rs` 與 Disney+ 的後盾、`tools/nflease.py`、`tools/hooks/display_guard.py`、`tools/test_nflease.py`、`tools/hooks/test_hooks_io.py`、`docs/usage.md`、`handoff/NETFLIX-SESSION.md`（規則更新）。
- 風險：
  - `CLAUDECODE` 在 Windows 或某些 agent 啟動方式沒有設：播放器不擋，退回現況。先確認再實作。
  - 祖先程序檢查在 Windows 較複雜：實作時用 Job Object 或 Toolhelp，要有單元測試。
  - 播放器與 `nflease.py` 版本不同步：用錯誤訊息引導，不靜默放行。
- 待 lead 決定：結束碼、是否做 `lease-check` 指令、home 的證明用父程序鏈還是 Job Object、反引號規則何時放寬。

## 10. lead 決定 172：不實作

- 結論：TD-PLAYER-LEASE 不實作。本文件留作研究紀錄。
- 理由：
  - 使用者現在的播放程序是 agent 依使用者要求啟動的，環境有 `CLAUDECODE=1`。方案 B 會讓使用者自己的播放也要租約，占住唯一的 1 張租約（第 3 節最後一點）。
  - 讓使用者路徑免檢查的標記，agent 也能設。沒有防繞過的效果。
- 現況照舊：hook（`tools/hooks/display_guard.py`）繼續防誤用。`OMNIPLAY_PLAY_ONLY`（DEF-LEASE-SVC-GUARD）照舊。
