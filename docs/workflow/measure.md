# 量測與判定規則

本文件整理既有的量測工具用法與判定規則，給 qa、platform、swe 量測時查閱。本文件不新增規則。規則的正本是每列的出處。出處互相矛盾或找不到時，列在最後的「待決定」一節。

選項與輸出欄位以腳本為準。腳本改了，以腳本為準，再更新本文件。

## 1. 工具

### 1.1 `tools/measure.sh`：CPU 與記憶體

用法：`tools/measure.sh <pgrep -f pattern> [seconds]`。`seconds` 預設 60。

- pattern 用 `^` 開頭，例如 `'^\./target/release/nfview test-play'`（`AGENTS.md`「執行紀律」）。
- 開始時沒有符合的程序：印 `no process matches: <pattern>`，結束碼 1。
- 每秒取樣 1 次。第 i 次取樣排在開始時間加 i 秒，不累積延遲。
- CPU 只算前後 2 次取樣都存在的同一個程序（PID 加 starttime）。程序中途結束不會算出負值。

輸出 1 行，欄位順序固定：

`cpu_avg=<x>% cpu_max=<x>% pss_avg=<n>MiB pss_max=<n>MiB procs=<n> secs=<n> elapsed=<x> samples=<n> partial=<0|1>`

| 欄位 | 意思 |
|---|---|
| `cpu_avg`、`cpu_max` | 有效取樣的 CPU 平均與最大值。單核 = 100%。 |
| `pss_avg`、`pss_max` | 有效取樣的 PSS 總和的平均與最大值，單位 MiB。 |
| `procs` | 量測結束時符合 pattern 的程序數。 |
| `secs` | 要求的秒數（第 2 個參數）。 |
| `elapsed` | 實際經過的秒數，1 位小數。 |
| `samples` | 有效取樣數。 |
| `partial` | `1` 表示有取樣找不到符合的程序。這種取樣不算進平均與最大值。 |

### 1.2 `tools/regress.sh`：Sintel 回歸

用法：`tools/regress.sh [--bin <nfview path>] [--out <result file>] [--base <base file>]`

| 選項 | 意思 |
|---|---|
| `--bin` | 要測的 nfview。預設是主 tree 的 `./target/release/nfview`。測 rc 時用 `~/.local/bin/nfview-rc`。 |
| `--out` | 結果檔。預設是目前目錄的 `regress-<UTC time>.txt`。原始輸出寫到 `<out>.log`。 |
| `--base` | 之前的結果檔。每個比較欄位印 `PASS` 或 `DIFF`，最後印 `summary pass=<n> diff=<n>`。 |

- 依序執行 3 個指令，不並行：`test-play 30`、`test-audio 20`、`test-index video`。
- 3 個指令都經主 tree 的 `tools/headless.sh` 執行。
- 開始時 1 分鐘 load ≥ 4，只印警告 `regress: WARNING load_start=...`，照常執行。
- 結束碼 2：任一指令失敗（結束碼不是 0）。參數錯誤、`--bin` 不可執行、讀不到 `--base`、找不到主 tree 的 `tools/headless.sh` 也是 2。
- 結束碼 1：指令都成功，但 `--base` 有 `DIFF`。
- 結束碼 0：其他情況。

結果檔一行一個 `<name>=<value>`。輸出沒有該值時寫 `missing`。比較時 `missing` 一律是 `DIFF`。

| 欄位 | 和 `--base` 比較的規則 |
|---|---|
| `bin`、`commit`、`load_start`、`load_end` | 只記錄 |
| `play.exit` | 完全相同 |
| `play.frames` | 和 base 相差 ≤ base 的 2% |
| `play.dropped_pct` | ≤ base + 0.5，而且 < 1。腳本註明 REQ-PLAY-112，丟棄畫面的需求是 REQ-PLAY-102（見第 7 節） |
| `play.p95_err_ms` | ≤ base + 10，而且 < 50 |
| `play.nonmono` | 完全相同 |
| `audio.exit`、`audio.samples`、`audio.peak`、`audio.rms` | 完全相同 |
| `audio.diff_ms` | 和 base 相差 ≤ 5 |
| `audio.clock_max_ms` | 只記錄（時間誤差） |
| `index.exit`、`index.fragments`、`index.duration` | 完全相同 |
| `index.tfdt`、`index.range_requests`、`index.range_206` | 完全相同 |

### 1.3 `tools/lowload.sh`：等低負載再執行

用法：`tools/lowload.sh [--max N] [--hold SECS] [--wait SECS] [--lock FILE|--no-lock] -- <command...>`

| 選項 | 預設 | 意思 |
|---|---|---|
| `--max` | 4 | load 門檻。值是 `/proc/loadavg` 第 1 欄（1 分鐘 load）。 |
| `--hold` | 30 | load 連續低於 `--max` 這麼多秒後，才執行指令。 |
| `--wait` | 3600 | 超過這麼多秒還沒開始，就放棄。等鎖的時間也算在內。 |
| `--lock` | `/home/foxdie/.cache/nfperf.lock` | 等 load 前先用 flock 取得這個鎖。同一時間只有 1 個量測。 |
| `--no-lock` | 無 | 不取鎖。 |

- 等待：每秒取樣 1 次。有 1 次 ≥ `--max`，就重新計時。
- 逾時：不執行指令。stderr 印 `timeout waited=<s> load=<x>`，結束碼 124。
- 鎖錯誤：stderr 印 `lowload: lock error rc=<n|open> lock=<file>`，結束碼 2。
- 執行中每秒取樣 load，取樣到指令結束為止。指令的結束碼原樣傳回。
- 指令結束後，stderr 印 1 行：

`lowload: load_start=<x> load_end=<x> load_max=<x> lowload=<1|0> waited=<s>`

| 欄位 | 意思 |
|---|---|
| `load_start`、`load_end` | 指令開始與結束時的 1 分鐘 load。 |
| `load_max` | 執行中取樣的最大值。 |
| `lowload` | `1` 表示執行中每次取樣都 < `--max`。`0` 表示有取樣 ≥ `--max`。 |
| `waited` | 指令開始前等了幾秒（含等鎖）。 |

- 已知限制：1 分鐘 load 是指數平均，會落後實際負載。開始時 load 低，不代表機器閒置。
- 已知限制：在終端機前景執行時，`kill -INT <lowload PID>` 不會轉給指令。要停止時，對整個群組送 INT（`kill -INT -- -<pgid>`），或送 TERM。

### 1.4 `tools/headless.sh`：無頭顯示

用法：

- `tools/headless.sh <command...>`：在私有的無頭 KWin 顯示執行指令。例如 `tools/headless.sh ./target/release/nfview test-video 60`。
- `tools/headless.sh --stop`：停止無頭 compositor。
- `NF_HEADLESS_X11=1 tools/headless.sh <command...>`：以 X11 client（XWayland）執行。

說明：

- 顯示是 KWin virtual backend，1920x1080，有自己的 D-Bus session。socket 名稱是 `$NF_HEADLESS`，預設 `nftest`，X11 模式預設 `nftest-x11`。
- 畫面仍用 GPU 繪製。第一次使用時啟動，之後共用同一個。
- 聲音送到不出聲的 PipeWire null sink `nfnull`。stream 名稱是 `nf-headless`。
- 腳本用 `exec` 執行指令。量測的 pattern 照指令本身寫，例如 `'^\./target/release/nfview test-play'`。
- KWin 啟動失敗：印 `HEADLESS FAIL kwin did not start, see <log>`。log 在 `$XDG_RUNTIME_DIR/<socket>.kwin.log`。
- X11 模式找不到 Xwayland 的 DISPLAY：印 `HEADLESS FAIL no Xwayland display for <socket> ...`。例如同一個 socket 先用非 X11 模式啟動。訊息提示用 `NF_HEADLESS=<socket> tools/headless.sh --stop` 停止。

## 2. 共通規則

| 規則 | 出處 |
|---|---|
| 開視窗或出聲音的指令一律加主 tree 的 `tools/headless.sh` 字首。不可用 worktree 內的舊版，不可自己設定 `WAYLAND_DISPLAY`。 | `AGENTS.md`「硬界線」、`docs/requirements/player.md` 條目格式 |
| 不可錄 `nfnull` 的 monitor。聲音的判定讀 `NFVIEW_AUDIO_STATS=1` 的 `[audio] stats` 行。 | lead 決定 27、`docs/requirements/player.md` 條目格式 |
| 效能量測用 `tools/measure.sh`，pattern 用 `^` 開頭。 | `AGENTS.md`「執行紀律」 |
| 數字從指令輸出複製，不估計。 | `AGENTS.md`「執行紀律」 |
| Netflix 的量測只由 qa 執行，先向 lead 申請租約，用 `tools/nflease.py run -- ...` 播放。 | `AGENTS.md`「硬界線」 |
| 開發測試只用 Sintel 等公開測試內容。 | `AGENTS.md`「硬界線」 |

## 3. 效能（CPU、PSS）

| 規則 | 出處 |
|---|---|
| 測試內容 1080p 播放：`tools/measure.sh '^\./target/release/nfview test-play' 60`。`cpu_avg` ≤ 40%，`pss_avg` ≤ 300 MiB。 | REQ-PLAY-100 |
| `test-play` 帶 90 秒以上，讓量測期間都在播放。 | REQ-PLAY-100 |
| Netflix 1080p 播放：`tools/measure.sh '^\./target/release/nfview play' 60`。上限同 REQ-PLAY-100。 | REQ-PLAY-101 |
| 從瀏覽進入播放：`tools/measure.sh '^\./target/release/nfview browse' 60`。上限同 REQ-PLAY-101。 | REQ-BRW-062 |
| CPU 以單核 = 100% 計。 | `docs/requirements/player.md` 第 11 節 |
| `partial=1`：量測中程序已結束。平均值只算程序還在的取樣。 | `docs/test-reports/DEF-MEASURE.md`、issue #67 pm 留言 |

## 4. 負載

| 規則 | 出處 |
|---|---|
| 研究任務的量測在 load < 4 時執行。 | lead 紀錄 2026-12-14「派工佇列」（`handoff/KICKOFF-lead.md`） |
| 量測等到 load 真的低才執行。`tools/lowload.sh` 的預設門檻是 `--max 4`。 | lead 決定 51、`tools/lowload.sh` 說明 |
| G6-SEEK 條件 1、12 的重測在 load < 4 時執行。 | `tasks/backlog.md` G6-SEEK 列（pm 判定） |
| 量測一律經 `tools/lowload.sh` 執行。 | lead 決定 51 |
| `lowload=0` 的結果不採用。 | lead 決定 51、`tools/lowload.sh` 說明 |
| 量測共用鎖 `/home/foxdie/.cache/nfperf.lock`，同一時間只量 1 個。 | lead 紀錄 2026-12-14「派工佇列」、`tools/lowload.sh` 預設 `--lock` |
| 拿著 `nfperf.lock` 量測時，其他 swe 不可開始 `cargo build`。 | lead 決定 51 |
| 一直等不到低負載時，lead 通知 coordinator，請使用者安排低負載時段。 | lead 決定 51 |
| 停止 lowload 時先送 TERM。不可對群組直接送 KILL。 | issue #73 lead 留言（R1～R3） |
| 中斷的量測不採用。 | issue #73 lead 留言（R1～R3） |
| lowload 不在終端機前景時，對腳本的群組送 TERM，取樣會停止。之後的時間不在 `lowload=` 的範圍內。 | issue #73 lead 留言、PR #74 review R1 |
| 其他情況下，取樣持續到指令結束，`lowload=` 涵蓋整段執行時間。 | `tools/lowload.sh` 說明 |
| qa 早期用 load < 8 的門檻。load 16～21 的量測，pm 判定不成立，以 load < 4 的重測為準。 | `tasks/backlog.md` G6-SEEK 列、`docs/qa/G6-SEEK.md` |
| `tools/regress.sh` 開始時 load ≥ 4 只印警告。高負載可能讓 `play.p95_err_ms` 超過規則。 | `tools/regress.sh` 說明 |

## 5. 跳轉時間

| 規則 | 出處 |
|---|---|
| 播放中跳轉看 `[seek]` 行的 `resume_ms`。 | pm 決定（`handoff/KICKOFF-pm.md`，回覆 lead 決定 35）、`docs/requirements/player.md` 條目格式 |
| 目標在 fragment 開頭：`resume_ms` ≤ 1000。 | pm 決定（`handoff/KICKOFF-pm.md`） |
| 其他目標：`resume_ms` ≤ 3000。 | pm 決定（`handoff/KICKOFF-pm.md`） |
| Sintel 的 fragment 開頭是 4 秒的整數倍。 | `docs/requirements/player.md` 條目格式 |
| 每次跳轉都記錄 `resume_ms`。報告列出全部數值與最大值。 | pm 決定（`handoff/KICKOFF-pm.md`） |
| 暫停中跳轉看 `frame_ms`（從跳轉到交出第一張目標畫面）。上限和 `resume_ms` 相同。 | lead 決定 39（`tasks/backlog.md` G6-SEEK 列）、REQ-PLAY-023 |
| 暫停中的 `resume_ms` 包含暫停時間，不用來判定。 | REQ-PLAY-023 |
| 用在 REQ-PLAY-020（進度條 10 個位置，至少 3 個 fragment 開頭）、021（左右鍵各 10 次）、023（暫停中跳轉）。 | REQ-PLAY-020、021、023 |
| G7 用 Netflix 實測時，qa 另外記錄 `resume_ms`。結果超過 3000 ms 時再檢討。 | pm 決定（`handoff/KICKOFF-pm.md`） |

### 5.1 `superseded=1` 的行（`test-seek`）

`superseded=1` 表示事件還沒完成，下一個跳轉或切換音軌就來了。「完成」包括恢復播放後 2 s 的同步取樣。

| 類別 | 辨識 | 判定 | 出處 |
|---|---|---|---|
| A | `resume_ms` 有數字 | `resume_ms` 計入時間判定，上限同上 | lead 決定 47 第 1 點 |
| A | 同上 | `sync_p95_2s` 不計入同步條件 | lead 決定 47 第 2 點 |
| B | `resume_ms=-` | 不計入時間判定 | lead 決定 47 第 3 點 |
| B | 到下一個事件的腳本間隔 ≥ 該目標的上限 | FAIL | lead 決定 47 第 3 點 |
| B | 到下一個事件的腳本間隔 < 該目標的上限 | 記為「無法量測」，報告列出筆數 | lead 決定 47 第 3 點 |
| B | B 類筆數 > 該次總筆數的 20% | 整次量測不成立。調整腳本間隔後重跑 | lead 決定 47 第 4 點 |

- 報告照常列出 `superseded=1` 的行，標示 A 類或 B 類（lead 決定 47「報告」）。
- 適用 G6-SEEK 條件 1、2，與之後所有用 `test-seek` 判定時間的條件（lead 決定 47）。

## 6. 聲音統計（`[audio] stats`）

| 規則 | 出處 |
|---|---|
| 設 `NFVIEW_AUDIO_STATS=1`。播放器每秒印 1 行 `[audio] stats`，欄位有 `frames`、`rms_src`、`rms_out`、`gain`、`track`。 | lead 決定 27、30、`docs/requirements/player.md` 條目格式 |
| stats 行沒有 `muted=` 欄位。靜音狀態看 `[ui]` 行的 `muted=true` 或 `muted=false`。 | lead 決定 30 |
| 音量、靜音、暫停、播放、跳轉、切換音軌之後的第一行 stats 是混合值，略過不判。 | lead 決定 30、`docs/requirements/player.md` 條目格式 |
| 驗收條件中的「每一行」從事件後第二行算起。 | lead 決定 30、`docs/requirements/player.md` 條目格式 |
| 暫停中跳轉後，到恢復播放前（略過第一行），每一行 `frames=0` 或 `rms_out` ≤ -90 dBFS。 | lead 決定 30、REQ-PLAY-023 |

## 7. 待決定

以下項目的出處沒有寫明，或規則互相不一致。由 lead 與 pm 決定。

1. `partial=1` 的效能量測能不能用來判定 REQ-PLAY-100、101、REQ-BRW-062。出處只說明平均值只算程序還在的取樣（`docs/test-reports/DEF-MEASURE.md`），沒有說採用或不採用。
2. `lowload.sh` 與 `measure.sh` 的組合方式。`measure.sh` 開始時目標程序必須已經在執行。`lowload.sh` 至少先等 `--hold` 30 秒，等鎖與等 load 的時間不固定。如果先啟動 nfview 再執行 `lowload.sh -- measure.sh`，nfview 可能在量測開始前或量測中結束。出處沒有規定 nfview 的啟動方式。例如 nfview 是否和 `measure.sh` 寫在同一個指令裡，交給 `lowload.sh` 執行。出處也沒有規定播放時間要比量測秒數多幾秒。`docs/test-reports/B3-PLAY.md` 寫「播放時間要比量測秒數多 15 s 以上」，那是舊版 `measure.sh` 的注意事項。
3. lead 決定 47 的 A 類、B 類規則只寫 `test-seek` 的 `superseded=1`。`test-seek` 另外會印 `pending=1`，表示程式結束時事件還沒完成（`src/bin/nfview/commands/test_seek.rs`）。`pending=1` 的行沒有判定規則。`[ui] ... seek done` 行（G6-UI、REQ-PLAY-020、021 的 UI 操作）也會印 `superseded`，格式是單字 `superseded`，不是 `superseded=1`。這些行是否套用同一套規則，出處沒有寫明。
4. 舊的派工單（例如 `handoff/G3-SYNC.md`、`handoff/G3-VIDEO.md`）要求量測時其他視窗不可蓋住播放視窗（KWin 會降到約 16 fps）。現在一律用 `tools/headless.sh`，這條是否還需要，出處沒有寫明。
5. `tools/regress.sh` 的 `play.dropped_pct` 註明 REQ-PLAY-112。REQ-PLAY-112 是解碼後的畫面與解密後的音訊只留在本程序記憶體中。丟棄畫面 < 1% 是 REQ-PLAY-102（`docs/requirements/player.md` 第 11 節）。REQ-PLAY-102 播放 60 秒，`regress.sh` 只跑 `test-play 30`。是否開單改腳本，由 lead 決定。
6. qa 與 platform 的判定量測是否一律在 load < 4 執行，可不可以改 `lowload.sh` 的 `--max`。出處只對研究任務與 G6-SEEK 重測寫了 load < 4。
