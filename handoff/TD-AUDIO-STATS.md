**Task ID:** TD-AUDIO-STATS
**Assignee:** swe-12
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/TD-AUDIO-STATS-swe-12/netflix-linux-poc（分支 TD-AUDIO-STATS）
**基底:** main 95e27c8。目標 v0.2.0，要在 G6-SEEK 派工前合併。
**Background:** 測試聲音一律送到不出聲的 null sink `nfnull`，qa 不能再用耳朵驗收 REQ-PLAY-002、010、023、030、032、060。lead 決定 27：在程式內統計送到裝置的訊號，印到 log，qa 讀 log 判定。不用 `parec` 錄 monitor：那等於把解密後的音訊送給另一個程序，違反硬界線。規格正本：/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/KICKOFF-lead.md 的「lead 決定 27」。

**設計決定（lead）:**
1. 只在環境變數 `NFVIEW_AUDIO_STATS=1` 時啟用。沒設時，行為、log、效能都和現在相同。
2. `Pcm::fill`（cpal callback）只做累加：
   - 音量前的平方和（`s`）、音量後且限幅後的平方和（`o`）、寫到裝置的 frame 數。
   - 用原子變數（例如 f64 bits 加 CAS 迴圈，或定點整數）。callback 內不印 log、不配置記憶體、不新增鎖。
   - 暫停時 `fill` 直接補 0 並返回，這段不算 frame。
3. `AudioOut::open` 在啟用時開一個執行緒，持有 `Weak<Pcm>`，`Pcm` 被 drop 後結束。每秒讀出累加值、歸零，印一行：
   `[audio] stats t=<Pcm::clock 秒數，小數 3 位> frames=<n> rms_src=<dBFS> rms_out=<dBFS> gain=<目前 volume，小數 2 位> track=-`
   - dBFS = `20·log10(rms)`，小數 1 位。`frames=0` 或 rms 為 0 時印 `-inf`。
   - `track` 固定印 `-`。G6-SEEK 會改成實際播出的音軌語言。
   - 靜音時 `gain=0.00`。`muted` 狀態由 ui 的既有 log（`[ui] ... muted=`）提供，本任務不改 `ui.rs`。
4. 第一次出現 `rms_out > -60 dBFS` 的那一秒，額外印一行：`[audio] first sound unix=<Unix 時間秒數，小數 3 位> t=<Pcm::clock>`。qa 在啟動前記下 `date +%s.%3N`，相減得到啟動到出聲的時間。
5. 只印彙總數字。不輸出樣本，不寫檔，不經管線送出。
6. 計算邏輯寫成純函式（例如輸入平方和與 frame 數，回傳 dBFS 字串），方便單元測試。

**Scope:**
- `src/audio.rs`

需要改 Scope 以外的檔案時，先在 Reply 區寫理由並通知 lead，不要自己改。

**Acceptance Criteria:**
1. 單元測試：
   - 振幅 0.5 的正弦波，RMS 的 dBFS 和理論值 −9.03 相差 < 0.1 dB。
   - 全 0 或 0 frame 時印 `-inf`。
   - 音量 0.5 時，`rms_out − rms_src` = −6.02 dB ± 0.05。
   - `cargo test` 全部通過。
2. 實測，用 `NFVIEW_AUDIO_STATS=1` 加主 tree 的 headless.sh 執行 `test-play 30`，並設 `NFVIEW_UI_SCRIPT="5.0:key=arrowdown;6.0:key=arrowdown;7.0:key=arrowdown;8.0:key=arrowdown;9.0:key=arrowdown;11.0:key=m;14.0:key=m;17.0:key=space;20.0:key=space;23.0:key=arrowup;24.0:key=arrowup;25.0:key=arrowup;26.0:key=arrowup;27.0:key=arrowup"`。貼出完整的 `[audio]` 與 `[ui]` log，並逐項說明：
   - 每秒一行 `stats`（容許 ±1 行）。
   - `first sound` 出現在啟動後 5 秒內。啟動前用 `date +%s.%3N` 記下時間。
   - 音量 50%（5 次 arrowdown）期間，`gain=0.50`，且 `rms_out − rms_src` 在 −6.02 ± 0.5 dB 內。
   - 靜音期間（11～14 秒）`gain=0.00`、`rms_out=-inf`。取消靜音後 `gain=0.50`。
   - 暫停期間（17～20 秒）`frames=0`、`rms_out=-inf`。
   - 恢復到 100% 後 `gain=1.00`，`rms_out` 和 `rms_src` 相差 ≤ 0.1 dB（限幅只在超過 1.0 時才有差）。
3. 沒設 `NFVIEW_AUDIO_STATS` 時的回歸：同一個 `test-play 30` 沒有任何 `[audio] stats` 行。統計行和 main 相同：丟棄 < 1%、p95 < 50 ms、`nonmono=0`、結束碼 0。
4. 效能：`tools/measure.sh '^\./target/release/nfview test-play' 20`，有設與沒設各量一次。`cpu_avg` 差距 ≤ 1 個百分點。量測時記下 `uptime`。
5. `cargo clippy --lib --bin nfview`：`src/audio.rs` 沒有新警告。

**測試規則（必讀）:**
- 開視窗或會出聲的指令（`test-play`、`test-audio`、`test-video`）一律加主 tree 的字首：`/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh`。它把聲音送到不出聲的 `nfnull`，視窗開在私有的無頭顯示。不要用 worktree 內的 `tools/headless.sh`（舊版不導聲音）。
- 不要自己設 `WAYLAND_DISPLAY`。可以用 `NF_HEADLESS=nfswe12` 開自己的無頭實例，測完用同一個名稱 `--stop`。不要停共用的 `nftest`。
- 禁止 `xdotool`、`ydotool`、`/dev/uinput`、KWin script。不截圖。不播 Netflix。

**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/audio.rs`、`src/engine.rs`（`set_volume`、`AudioReport`）、`src/ui.rs` 的 `apply_volume` 與 `run_script`（只讀）、`handoff/G5-FIX.md` 的 Reply（`NFVIEW_UI_SCRIPT` 語法）。
3. 實作設計決定 1～6，`cargo build --release --bin nfview`、`cargo test`，執行驗收條件 1～5，輸出貼到 Reply 區。
4. commit：`git commit -m "TD-AUDIO-STATS: <說明>" -- src/audio.rs`，在 Reply 區貼 `git log -1 --stat`。
5. 通知 lead：`herdr agent prompt w1A:p8 "TD-AUDIO-STATS 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/TD-AUDIO-STATS.md"`。

**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/TD-AUDIO-STATS-swe-12/netflix-linux-poc && NFVIEW_AUDIO_STATS=1 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 20 2>&1 | rg '^\[audio\]'`

## Reply
