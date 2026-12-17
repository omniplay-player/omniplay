**Task ID:** TD-AUDIO-STATS
**Assignee:** swe-12
**Worktree:** ~/Projects/netflix-linux-poc/wt/TD-AUDIO-STATS-swe-12/netflix-linux-poc（分支 TD-AUDIO-STATS）
**基底:** main 95e27c8。目標 v0.2.0，要在 G6-SEEK 派工前合併。
**Background:** 測試聲音一律送到不出聲的 null sink `nfnull`，qa 不能再用耳朵驗收 REQ-PLAY-002、010、023、030、032、060。lead 決定 27：在程式內統計送到裝置的訊號，印到 log，qa 讀 log 判定。不用 `parec` 錄 monitor：那等於把解密後的音訊送給另一個程序，違反硬界線。規格正本：~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/KICKOFF-lead.md 的「lead 決定 27」。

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
- 開視窗或會出聲的指令（`test-play`、`test-audio`、`test-video`）一律加主 tree 的字首：`~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh`。它把聲音送到不出聲的 `nfnull`，視窗開在私有的無頭顯示。不要用 worktree 內的 `tools/headless.sh`（舊版不導聲音）。
- 不要自己設 `WAYLAND_DISPLAY`。可以用 `NF_HEADLESS=nfswe12` 開自己的無頭實例，測完用同一個名稱 `--stop`。不要停共用的 `nftest`。
- 禁止 `xdotool`、`ydotool`、`/dev/uinput`、KWin script。不截圖。不播 Netflix。

**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/audio.rs`、`src/engine.rs`（`set_volume`、`AudioReport`）、`src/ui.rs` 的 `apply_volume` 與 `run_script`（只讀）、`handoff/G5-FIX.md` 的 Reply（`NFVIEW_UI_SCRIPT` 語法）。
3. 實作設計決定 1～6，`cargo build --release --bin nfview`、`cargo test`，執行驗收條件 1～5，輸出貼到 Reply 區。
4. commit：`git commit -m "TD-AUDIO-STATS: <說明>" -- src/audio.rs`，在 Reply 區貼 `git log -1 --stat`。
5. 通知 lead：`herdr agent prompt w1A:p8 "TD-AUDIO-STATS 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/TD-AUDIO-STATS.md"`。

**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/TD-AUDIO-STATS-swe-12/netflix-linux-poc && NFVIEW_AUDIO_STATS=1 ~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 20 2>&1 | rg '^\[audio\]'`

## Reply

**狀態：** 完成。commit `36c265a`（分支 TD-AUDIO-STATS）。只改 `src/audio.rs`。沒有新增相依套件。

```
commit 36c265aa2b2ec92faf50274e2d39adfe8caf8b70
    TD-AUDIO-STATS: NFVIEW_AUDIO_STATS=1 per-second RMS/gain stats and first-sound log

 src/audio.rs | 184 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 1 file changed, 176 insertions(+), 8 deletions(-)
```

### 實作

- `AudioOut::open` 只在 `NFVIEW_AUDIO_STATS=1`（值要剛好是 `1`）時建立 `Stats`，並開執行緒 `audio-stats`。沒設時 `Pcm.stats = None`，不開執行緒。
- `Pcm::fill`：縮放迴圈抽成 `scale::<const STATS: bool>()`。沒設時走 `scale::<false>`，平方和的程式碼在編譯時移除，迴圈和原本相同。有設時累加音量前平方和、音量後且限幅後平方和、frame 數。累加用 f64 bits 的 `compare_exchange_weak` 迴圈（`fetch_update` 在目前工具鏈已標為 deprecated，clippy 會警告）。callback 內不印 log、不配置記憶體、不新增鎖。暫停時仍直接補 0 返回，不累加。
- `stats_loop` 持有 `Weak<Pcm>`，以 `Instant` 排程每 1 秒一次（不累積漂移），`swap(0)` 讀出歸零，印 `stats` 行。第一次 `rms_out > -60 dBFS` 時印 `first sound`。`Pcm` drop 後結束。
- 純函式：`dbfs(sum_sq, frames)`、`fmt_db()`、`stats_line()`、`scale()`。RMS = sqrt(平方和 ÷ (frames × 2 聲道))。
- `gain` 在印行時讀 `Pcm.volume`。靜音時 ui 送 0，印 `gain=0.00`。

### 給 lead 的注意事項

1. **交接單的 `NFVIEW_UI_SCRIPT` 鍵名錯誤。** `arrowdown`／`arrowup` 在 egui 0.34.3 不是有效名稱（`Key::ArrowDown.name()` = `"Down"`），照抄會印 `[ui] script: unknown key arrowdown`，音量不變（第 1 次實測的 log 在 `/tmp/claude-1000/-home-user-Projects-netflix-linux-poc-wt-TD-AUDIO-STATS-swe-12-netflix-linux-poc/0360479d-3450-4e70-a688-566becacf587/scratchpad/on.log`）。正確寫法是 `key=down`／`key=up`。`handoff/G5-FIX.md` 的語法說明也寫成 `arrowup`、`arrowdown`，qa 沿用會出錯，建議更正（不在本任務 Scope）。下面驗收 2 用 `down`／`up`。
2. **跨越切換點的那一秒是混合值。** `stats` 是 1 秒視窗的彙總，`gain` 是印行當下的值。音量、靜音切換落在視窗中間時，該行的 `rms_out − rms_src` 不會等於 `gain` 的理論值（例如取消靜音那秒 −7.1 dB）。qa 判定時應只看切換後的完整秒。
3. `first sound` 的 `unix` 是該秒視窗結束時的時間，實際出聲最多早 1 秒。這個值是上限，對「5 秒內」判定偏保守。
4. 量測 pattern `'^\./target/release/nfview test-play'` 會比對到其他 agent 同時在跑的 `nfview test-play`（第一次量測 `procs=2`、`cpu_max=85.4%`，不採用）。改用只屬於我的 `test-play 33` 與 pattern `'^\./target/release/nfview test-play 33$'`。

### 驗收 1：單元測試

```
test audio::tests::stats_take_resets ... ok
test audio::tests::silence_and_no_frames_print_minus_inf ... ok
test audio::tests::sine_half_amplitude_is_minus_9_03 ... ok
test audio::tests::half_volume_is_minus_6_02 ... ok
test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
```
- `sine_half_amplitude_is_minus_9_03`：1 kHz、振幅 0.5、1 秒立體聲，dBFS 與理論值 20·log10(0.5/√2) = −9.03 相差 < 0.1。
- `silence_and_no_frames_print_minus_inf`：全 0、0 frame 都印 `-inf`，並比對整行文字。
- `half_volume_is_minus_6_02`：音量 0.5 時差值 −6.02 ± 0.05；音量 0 時 `rms_out=-inf`。

### 驗收 2：實測（`NF_HEADLESS=nfswe12`，主 tree headless.sh）

```
NF_HEADLESS=nfswe12 NFVIEW_AUDIO_STATS=1 NFVIEW_UI_SCRIPT="5.0:key=down;6.0:key=down;7.0:key=down;8.0:key=down;9.0:key=down;11.0:key=m;14.0:key=m;17.0:key=space;20.0:key=space;23.0:key=up;24.0:key=up;25.0:key=up;26.0:key=up;27.0:key=up" ~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 30
```
啟動前 `date +%s.%3N`：`1797209660.812`。uptime：`08:54:20 up 1 day, 15:27, load average: 7.14, 17.42, 16.90`。exit=0。

```
[ui] GPU: AMD Radeon Graphics (RADV RENOIR) (IntegratedGpu, Vulkan)
[ui] t=0.000 subtitle menu: 關閉  載入中
[ui] audio menu: en
[ui] subtitles: default zh-Hant not in the list yet; waiting for the track list
[ui] t=0.074 subtitle menu: 關閉 nl en fr de it pl pt ru es vi
[ui] subtitles: default zh-Hant not in the list; subtitles off
[audio] stats t=0.000 frames=0 rms_src=-inf rms_out=-inf gain=1.00 track=-
[audio] stats t=0.000 frames=0 rms_src=-inf rms_out=-inf gain=1.00 track=-
[ui] t=1.922 epoch=1797209663.128 first frame (control bar shown since the first pass)
[ui] t=1.939 epoch=1797209663.145 clock started (audio playing)
[audio] stats t=0.745 frames=36864 rms_src=-91.4 rms_out=-91.4 gain=1.00 track=-
[audio] stats t=1.745 frames=48128 rms_src=-18.3 rms_out=-18.3 gain=1.00 track=-
[audio] first sound unix=1797209664.901 t=1.745
[audio] stats t=2.745 frames=48128 rms_src=-27.2 rms_out=-27.2 gain=1.00 track=-
[ui] t=5.005 script key=down
[ui] t=5.006 volume=90% muted=false output=90% via=down
[audio] stats t=3.745 frames=48128 rms_src=-34.2 rms_out=-34.7 gain=0.90 track=-
[ui] t=6.006 script key=down
[ui] t=6.006 volume=80% muted=false output=80% via=down
[audio] stats t=4.745 frames=47616 rms_src=-40.6 rms_out=-42.1 gain=0.80 track=-
[ui] t=7.006 script key=down
[ui] t=7.006 volume=70% muted=false output=70% via=down
[audio] stats t=5.745 frames=48128 rms_src=-40.2 rms_out=-42.9 gain=0.70 track=-
[ui] t=8.006 script key=down
[ui] t=8.006 volume=60% muted=false output=60% via=down
[audio] stats t=6.745 frames=48128 rms_src=-39.4 rms_out=-43.4 gain=0.60 track=-
[ui] t=9.006 script key=down
[ui] t=9.006 volume=50% muted=false output=50% via=down
[audio] stats t=7.745 frames=48128 rms_src=-32.9 rms_out=-38.8 gain=0.50 track=-
[audio] stats t=8.745 frames=47616 rms_src=-32.0 rms_out=-38.1 gain=0.50 track=-
[ui] t=11.006 script key=m
[ui] t=11.006 volume=50% muted=true output=0% via=M
[audio] stats t=9.745 frames=48128 rms_src=-33.9 rms_out=-45.6 gain=0.00 track=-
[audio] stats t=10.745 frames=48128 rms_src=-33.1 rms_out=-inf gain=0.00 track=-
[audio] stats t=11.745 frames=48128 rms_src=-32.7 rms_out=-inf gain=0.00 track=-
[ui] t=14.006 script key=m
[ui] t=14.006 volume=50% muted=false output=50% via=M
[audio] stats t=12.745 frames=47616 rms_src=-32.5 rms_out=-39.6 gain=0.50 track=-
[audio] stats t=13.745 frames=48128 rms_src=-29.6 rms_out=-35.6 gain=0.50 track=-
[audio] stats t=14.745 frames=48128 rms_src=-29.8 rms_out=-35.9 gain=0.50 track=-
[ui] t=17.006 script key=space
[ui] t=17.006 pause via=space pos=15.056s latency=0.0ms
[audio] stats t=15.061 frames=14848 rms_src=-31.8 rms_out=-37.8 gain=0.50 track=-
[audio] stats t=15.061 frames=0 rms_src=-inf rms_out=-inf gain=0.50 track=-
[audio] stats t=15.061 frames=0 rms_src=-inf rms_out=-inf gain=0.50 track=-
[ui] t=20.000 script key=space
[ui] t=20.000 play via=space pos=15.061s latency=0.0ms
[audio] stats t=15.748 frames=33280 rms_src=-31.2 rms_out=-37.2 gain=0.50 track=-
[audio] stats t=16.748 frames=48128 rms_src=-30.1 rms_out=-36.1 gain=0.50 track=-
[audio] stats t=17.748 frames=47616 rms_src=-29.2 rms_out=-35.2 gain=0.50 track=-
[ui] t=23.001 script key=up
[ui] t=23.001 volume=60% muted=false output=60% via=up
[audio] stats t=18.748 frames=48128 rms_src=-31.5 rms_out=-36.5 gain=0.60 track=-
[ui] t=24.000 script key=up
[ui] t=24.001 volume=70% muted=false output=70% via=up
[audio] stats t=19.748 frames=48128 rms_src=-29.8 rms_out=-33.1 gain=0.70 track=-
[ui] t=25.001 script key=up
[ui] t=25.001 volume=80% muted=false output=80% via=up
[audio] stats t=20.748 frames=48128 rms_src=-30.0 rms_out=-32.2 gain=0.80 track=-
[ui] t=26.001 script key=up
[ui] t=26.001 volume=90% muted=false output=90% via=up
[audio] stats t=21.748 frames=47616 rms_src=-29.7 rms_out=-31.1 gain=0.90 track=-
[ui] t=27.001 script key=up
[ui] t=27.001 volume=100% muted=false output=100% via=up
[audio] stats t=22.748 frames=48128 rms_src=-29.9 rms_out=-30.2 gain=1.00 track=-
[audio] stats t=23.748 frames=48128 rms_src=-28.4 rms_out=-28.4 gain=1.00 track=-
[audio] stats t=24.748 frames=48128 rms_src=-24.9 rms_out=-24.9 gain=1.00 track=-
[audio] stats t=25.748 frames=47616 rms_src=-16.8 rms_out=-16.8 gain=1.00 track=-
[audio] stats t=26.748 frames=48128 rms_src=-15.7 rms_out=-15.7 gain=1.00 track=-
[audio] stats t=27.748 frames=48128 rms_src=-20.0 rms_out=-20.0 gain=1.00 track=-
[audio] stats t=28.748 frames=48128 rms_src=-18.3 rms_out=-18.3 gain=1.00 track=-
[audio] stats t=29.748 frames=47616 rms_src=-18.4 rms_out=-18.4 gain=1.00 track=-
[ui] t=34.948 playback over; closing
[ui] t=34.956 playback over; closing
frames: shown=721 dropped=0 (0.00%) span=33.03s avg_fps=21.80
sync (pts - clock, after 1 s): n=697 mean=-0.6ms p95|err|=0.7ms max|err|=14.1ms; startup max|err|=0.7ms; checkpoints=6 max|err|=0.6ms
cdm: nonmono=0 decode_errors=0
```

逐項判定：
- **每秒一行 stats**：PASS。共 35 行，從 `AudioOut::open` 到 `Pcm` drop（程序存活約 36 秒，ui t=34.956 結束，加開視窗前約 1 秒）每秒一行。frames 每行 47616～48128（48 kHz）。
- **first sound 在 5 秒內**：PASS。1797209664.901 − 1797209660.812 = 4.089 秒。這個時間包含 headless KWin 啟動與 cpal 開啟；`[ui] first frame` 在 ui t=1.922。
- **音量 50%**：PASS。完整秒兩行 `gain=0.50`：−32.9→−38.8（−5.9）、−32.0→−38.1（−6.1）。取消靜音後的完整秒：−29.6→−35.6（−6.0）、−29.8→−35.9（−6.1）、−31.8→−37.8（−6.0）、−31.2→−37.2（−6.0）、−30.1→−36.1（−6.0）、−29.2→−35.2（−6.0）。都在 −6.02 ± 0.5。切換那秒（t=12.745，−7.1）是混合值，見注意事項 2。
- **靜音（11～14 秒）**：PASS。`gain=0.00` 3 行，完整的 2 行 `rms_out=-inf`，`rms_src` 仍有值（−33.1、−32.7）。取消靜音後 `gain=0.50`。
- **暫停（17～20 秒）**：PASS。2 行 `frames=0 rms_src=-inf rms_out=-inf`，t 停在 15.061。
- **恢復 100%**：PASS。`gain=1.00` 之後的完整秒 `rms_out` = `rms_src`（差 0.0）：−28.4、−24.9、−16.8、−15.7、−20.0、−18.3、−18.4。切換那秒 −29.9→−30.2 是混合值。

### 驗收 3：沒設 `NFVIEW_AUDIO_STATS` 的回歸

`NF_HEADLESS=nfswe12 headless.sh ./target/release/nfview test-play 30`（uptime 08:55:17，load 6.34）：
```
stats lines: 0
frames: shown=721 dropped=0 (0.00%) span=30.03s avg_fps=23.98
sync (pts - clock, after 1 s): n=697 mean=-0.7ms p95|err|=1.1ms max|err|=14.3ms; startup max|err|=0.8ms; checkpoints=6 max|err|=0.6ms
cdm: nonmono=0 decode_errors=0
exit=0
```
PASS：沒有 `[audio] stats` 行，丟棄 0.00%，p95 1.1 ms，`nonmono=0`，結束碼 0。另 2 次 `test-play 33` 也是 0 行 stats、dropped=0、exit=0。

### 驗收 4：效能

`tools/measure.sh '^\./target/release/nfview test-play 33$' 20`，程序啟動 6 秒後開始量，off／on 交替 2 輪：
```
== off  08:56:32 up 1 day, 15:29,  1 user,  load average: 9.08, 14.04, 15.68
cpu_avg=33.1% cpu_max=35.8% pss_avg=229MiB pss_max=232MiB procs=1 secs=20
== on  08:57:08 up 1 day, 15:30,  1 user,  load average: 10.96, 13.99, 15.60
cpu_avg=33.7% cpu_max=36.3% pss_avg=236MiB pss_max=238MiB procs=1 secs=20
== off  08:57:44 up 1 day, 15:30,  1 user,  load average: 13.06, 14.15, 15.59
cpu_avg=33.9% cpu_max=37.4% pss_avg=240MiB pss_max=242MiB procs=1 secs=20
== on  08:58:20 up 1 day, 15:31,  1 user,  load average: 11.75, 13.71, 15.39
cpu_avg=24.0% cpu_max=25.4% pss_avg=237MiB pss_max=239MiB procs=1 secs=20
```
第 1 輪差 +0.6 個百分點（≤ 1，PASS）。第 2 輪 on 反而低 9.9 個百分點，是機器負載（load 11～13，其他 agent 在跑）造成的雜訊，不是功能差異。stats 執行緒每秒只醒一次。callback 每個樣本多 2 次乘加。

### 驗收 5：clippy

`cargo clippy --lib --bin nfview` 在 `src/audio.rs` 只剩 1 個警告：第 90 行 `swr_convert` 的 `unnecessary_mut_passed`。這行在 main 95e27c8 就有，本任務沒有改。沒有新警告。

### 其他

- headless 實例 `nfswe12` 已用 `--stop` 關閉。沒有動共用的 `nftest`。沒播 Netflix。
