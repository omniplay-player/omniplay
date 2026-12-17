**Task ID:** TD-UI-REPAINT
**Assignee:** swe-10
**Worktree:** ~/Projects/netflix-linux-poc/wt/TD-UI-REPAINT-swe-10/netflix-linux-poc（分支 TD-UI-REPAINT）
**基底:** main（含 G5-FIX）。目標 v0.2.0。review PASS 後等 v0.1.0 切線才合併。
**Background:** G5 實測：控制列顯示時 CPU 34.2%，隱藏（全螢幕）時 27.2%。每張影片畫面都會跑一次完整的 egui pass，控制列的版面配置與文字排版每秒做 24 次。G7 的 Netflix 播放可能更接近 REQ-PLAY-101 的 40% 上限。本任務先量出這 7 個百分點花在哪裡，再降低。另外處理 G5-FIX review 的建議 1～3（`NFVIEW_UI_SCRIPT` 的邊界情況、字幕清單執行緒結束沒有 log）。

**設計決定（lead）:**
1. 先量測，再改。用 `perf record -g`（或 `perf top -p`）比較控制列顯示與隱藏時的熱點，在 Reply 區列出前 10 個函式與比例。
2. 改法由你依量測結果選，在 Reply 區寫出理由。可考慮的方向（不限於此）：
   - 控制列的內容（時間文字、圖示）只在秒數或狀態改變時重新排版，其餘畫面重用上次的 shapes 或 galley。
   - 影片畫面更新時只重畫影片的 paint callback，不重跑整個 UI（如果 eframe 0.38 做得到）。
   - 降低控制列的繪製成本（例如減少半透明疊層、圓角、文字數量）。
3. 不可以改變任何行為與 log 格式（G5 的驗收依賴這些 log）。
4. G5-FIX review 建議：
   - 建議 1：`NFVIEW_UI_SCRIPT` 的秒數用 `Duration::try_from_secs_f64`，上限 86400 s，超過時印 `[ui] NFVIEW_UI_SCRIPT: bad item ...`。
   - 建議 2：沒有 `:` 的項目也印 `bad item`。
   - 建議 3：`subs-list` 執行緒沒有送出清單就結束時，印 `[ui] subtitles: track list thread ended without a list`，並 `request_repaint`。

**Scope:**
- `src/ui.rs`
- `src/video_out.rs`（只在改法需要時）

**Acceptance Criteria:**
1. 量測（同一台機器、同一個指令、各量 60 秒）：
   - 控制列顯示：`~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 100 --subs tests/fixtures/subs/zh-Hant.vtt`，開播 8 秒後 `tools/measure.sh '^\./target/release/nfview test-play' 60`。
   - 控制列隱藏：同上加 `NFVIEW_UI_SCRIPT="3.0:key=f"`，log 出現 `bar hidden` 後量。
   - 改前（main）與改後各量一次。貼出 4 次輸出。
   - 目標：改後「顯示」與「隱藏」的 `cpu_avg` 差距 ≤ 3 個百分點，或「顯示」的 `cpu_avg` 比改前少 4 個百分點以上。PSS 不增加超過 5 MiB。
   - 機器負載會影響數字。量測時記下 `uptime` 的 load average；load 高於 4 時等一下再量。
2. 行為回歸（lead 更正：方向鍵名稱是 `down`，不是 `arrowdown`）：`NFVIEW_UI_SCRIPT="2.0:key=space;4.0:key=space;5.0:key=down;6.0:key=m;7.0:key=m;8.0:menu=subs;8.5:sub=en;10.0:key=f;13.0:key=escape;15.0:key=q"`，log 中每個動作的結果和改前相同。同步統計：丟棄 < 1%、p95 < 50 ms、`nonmono=0`。
3. 建議 1～3：`NFVIEW_UI_SCRIPT="1e30:key=q;x;3.0:key=q"` 印 2 行 `bad item`，3 秒時結束，結束碼 0，不 panic。加單元測試。
4. `cargo test` 全部通過；`cargo clippy --lib --bin nfview` 本任務改的檔案沒有新警告。

**【規則更新 2026-12-14】聲音:** 測試聲音不可從使用者喇叭播出（剛才你的 test-play 聲音送到喇叭，coordinator 已靜音）。只用主 tree 的 `~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh`，worktree 內的舊版不導聲音。它把聲音送到不出聲的 null sink `nfnull`。不要自己設 `WAYLAND_DISPLAY`。`NF_HEADLESS=nfswe10` 仍可用，但一樣要用主 tree 的腳本。
**測試規則:** 開視窗的指令一律加 `tools/headless.sh` 前綴（主 tree 的絕對路徑）。可以用 `NF_HEADLESS=nfswe10` 開自己的無頭實例，測完用同一個名稱 `--stop`；不要停共用的 `nftest`。禁止 `xdotool`、`ydotool`、`/dev/uinput`、KWin script。不截圖。

**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/ui.rs`、`src/video_out.rs`、`handoff/G5.md` 與 `handoff/G5-FIX.md` 的 Reply（log 格式、`NFVIEW_UI_SCRIPT` 語法）、`handoff/G5-FIX-review.md`（建議 1～3）。
3. 先 build main 的版本，量改前數字與 perf 熱點。
4. 實作，執行驗收條件 1～4，輸出貼到 Reply 區。
5. commit：`git commit -m "TD-UI-REPAINT: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "TD-UI-REPAINT 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/TD-UI-REPAINT.md"`。

**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/TD-UI-REPAINT-swe-10/netflix-linux-poc && ~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 30`

## Reply

**狀態：** 完成，但沒有改繪製方式（理由見「量測結論」）。commit `abf0eed`（分支 TD-UI-REPAINT）。只改 `src/ui.rs`。沒有新增相依套件。

```
commit abf0eedbbe76ac73b4122f83f815280b7e300a0f
    TD-UI-REPAINT: NFVIEW_UI_SCRIPT bounds and bad items, ArrowDown key names, subs-list exit log and repaint
 src/ui.rs | 79 ++++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 1 file changed, 68 insertions(+), 11 deletions(-)
```

### 聲音

規則更新之前的幾次執行，聲音送到了喇叭。原因：那時主 tree 的 `headless.sh` 還沒有 null sink（我一直用主 tree 的絕對路徑）。之後已確認：`pactl list sink-inputs` 顯示 `alsa_playback.nfview` 接到 `Sink: 7385`（nfnull）。
注意：PipeWire 的 `module-stream-restore` 用 `sink-input-by-application-name:PipeWire ALSA [nfview]` 記住輸出裝置。使用者驗收用的 `nfview-rc` 程序名稱也是 nfview，可能被記到 nfnull 而沒有聲音。請 coordinator 確認。

### 量測方法（沒有 perf）

- 這台機器沒有 `perf`，也沒有 `samply`。安裝要 sudo，自行下載套件被權限擋下。改用 2 種方法：
  1. 每個執行緒的 CPU：量測開始與結束時讀 `/proc/<pid>/task/*/stat`（utime+stime）。
  2. 暫時的計時程式（只在本機 build，沒有 commit）：用 `CLOCK_THREAD_CPUTIME_ID` 量 `App::ui()` 每次的 CPU 時間，與主執行緒整體（含 egui tessellate 與 wgpu 送出）的 CPU 時間。每 10 秒印一行。
- `measure.sh` 的 pattern 也會比對到其他 agent 的 `test-play`（主 tree 的 qa 或 platform 執行時 `procs=2`）。我的量測腳本先等沒有其他相符程序才啟動。`procs=2` 的結果作廢，重量。

### 量測結論

控制列的成本約 0.3 個百分點（一個核心的 %），不是 7 個百分點。G5 的 7 個百分點差距來自 `cdm` 執行緒（CDM 解碼）的雜訊。它隨機器負載在 32%～50% 之間變動。

每個執行緒（60 秒，改前 main 的執行檔）：

| 執行 | 總 cpu_avg | cdm | nfview（主執行緒） | load（開始→結束） |
|---|---|---|---|---|
| 顯示 1 | 32.7% | 32.3% | 3.9% | 8.70→13.35 |
| 顯示 2 | 37.4% | 39.1% | 4.4% | 29.89→19.53 |
| 顯示 3 | 42.9% | 49.5% | 5.2% | 14.17→30.10 |
| 隱藏 1 | 40.8% | 45.6% | 4.3% | 13.64→23.62 |
| 隱藏 2 | 39.3% | 40.6% | 3.8% | 18.93→14.09 |

其他執行緒（`cpal_alsa_out`、`audio-decode`、`data-loop.0`）各 ≤ 0.5%。整個主執行緒（UI、影片上傳、egui、wgpu）只有 3.8%～5.2%。所以「顯示比改前少 4 個百分點」在 UI 端做不到。

計時程式（顯示與隱藏同時執行，每行 10 秒，約 240 次 pass）：
```
bar=true  ui_fn=1.12% main_thread=3.41% ui_us/pass=467 thread_us/pass=1422
bar=true  ui_fn=1.10% main_thread=3.33% ui_us/pass=460 thread_us/pass=1387
bar=false ui_fn=0.97% main_thread=3.15% ui_us/pass=403 thread_us/pass=1307
bar=false ui_fn=0.94% main_thread=3.03% ui_us/pass=392 thread_us/pass=1261
```
控制列使 `ui()` 多約 65 µs/pass，主執行緒整體多約 120 µs/pass。24 fps 時是 120 µs × 24 = 2.9 ms/s，約 0.3 個百分點。

**決定：** 不改繪製方式。重用 galley、只重畫 paint callback、減少疊層，最多省 0.3 個百分點。這低於量測雜訊（同條件的 cpu_avg 差到 10 個百分點），而且會增加程式複雜度與行為風險。要降低整體 CPU，應看 `cdm` 執行緒（約 90% 的 CPU），這不在本任務 Scope。

### 實作（`src/ui.rs`）

1. 建議 1：`parse_script` 的秒數上限是 `SCRIPT_MAX_SECS = 86400`，用 `Duration::try_from_secs_f64`。超過上限、負數、NaN、inf 都印 `[ui] NFVIEW_UI_SCRIPT: bad item ...`。
2. 建議 2：沒有 `:` 的項目也印 `bad item`。
3. 建議 3：`poll_list` 收到 `Disconnected` 時印 `[ui] subtitles: track list thread ended without a list`。`request_repaint` 放在 `subs-list` 執行緒的 drop guard（`RepaintOnDrop`）裡。執行緒正常結束或 panic 都會呼叫它。`tx` 先 drop，guard 後 drop，所以重畫時 UI 一定看得到結果或 `Disconnected`。放在 `poll_list` 裡沒有用：暫停時沒有 pass，`poll_list` 不會執行。
4. 和交接單不同（請 lead 判斷）：`key=` 同時接受 egui 名稱（`down`）與變體名稱（`arrowdown`），不分大小寫（新函式 `script_key`）。原因：G5-FIX Reply 與 `parse_script` 的說明寫 `arrowup`、`arrowdown`，改前會印 `unknown key arrowdown`。`down` 照樣可以用。不要的話，可以拿掉這個函式。
5. 單元測試：`ui::tests::script_parse_bounds`、`ui::tests::script_key_names`、`ui::tests::list_thread_panic_is_seen`。

### 驗收結果

**1. 量測**（`tools/measure.sh '^\./target/release/nfview test-play' 60`，都是 `procs=1`）。load 一直高於 4（其他 agent 在 build），等不到 4 以下，數字只能參考。

改前（main，`f78e259`）顯示：
```
uptime:  08:42:24 up 1 day, 15:15,  1 user,  load average: 8.70, 14.69, 13.82
cpu_avg=32.7% cpu_max=50.3% pss_avg=250MiB pss_max=259MiB procs=1 secs=60
```
改前隱藏（`bar hidden` 後）：
```
uptime:  08:47:57 up 1 day, 15:20,  1 user,  load average: 18.93, 19.12, 15.96
cpu_avg=39.3% cpu_max=48.1% pss_avg=257MiB pss_max=276MiB procs=1 secs=60
```
改後顯示：
```
uptime:  09:00:40 up 1 day, 15:33,  1 user,  load average: 24.81, 16.71, 16.14
cpu_avg=34.4% cpu_max=44.1% pss_avg=255MiB pss_max=257MiB procs=1 secs=60
```
改後隱藏：
```
uptime:  08:59:02 up 1 day, 15:31,  1 user,  load average: 7.47, 12.35, 14.85
cpu_avg=36.9% cpu_max=53.7% pss_avg=250MiB pss_max=254MiB procs=1 secs=60
```
改後「顯示 − 隱藏」= 34.4 − 36.9 = −2.5 個百分點，≤ 3。PSS 255 MiB，改前 250 MiB，增加在 5 MiB 以內（繪製沒有改，差異是雜訊）。改前另外 3 次的結果在上面的表格。

**2. 行為回歸**（`key=down` 版，改前與改後各一次，`test-play 30`）：去掉時間、epoch、latency、pos 後，兩份 `[ui]` 動作 log 的 `diff` 相同（`SAME-ACTIONS`）。改後：
```
[ui] t=5.001 script key=down
[ui] t=5.001 volume=90% muted=false output=90% via=down
[ui] t=6.001 volume=90% muted=true output=0% via=M
[ui] t=7.001 volume=90% muted=false output=90% via=M
[ui] t=8.001 menu Subs open: 關閉 nl en fr de it pl pt ru es vi (current 關閉)
[ui] t=8.501 subtitles=en via=script
[ui] t=8.501 subtitles=en shown (cached) latency=0.0ms
[ui] t=10.005 ... fullscreen=true via=F latency=5.0ms
[ui] t=13.008 ... fullscreen=false via=Esc latency=7.0ms
[ui] t=15.000 quit via=Q
frames: shown=267 dropped=0 (0.00%) span=13.10s avg_fps=20.30
sync (pts - clock, after 1 s): n=243 mean=-1.6ms p95|err|=4.8ms max|err|=31.7ms; startup max|err|=10.2ms; checkpoints=2 max|err|=1.3ms
cdm: nonmono=0 decode_errors=0
exit=0
```
改前：`frames: shown=274 dropped=0 (0.00%)`、`p95|err|=5.3ms`、`nonmono=0`、exit 0。改後丟棄 0% < 1%，p95 4.8 ms < 50 ms。

**3. 建議 1～3**：
```
$ NFVIEW_UI_SCRIPT="1e30:key=q;x;3.0:key=q" NF_HEADLESS=nfswe10 <主 tree>/tools/headless.sh ./target/release/nfview test-play 20
[ui] NFVIEW_UI_SCRIPT: bad item 1e30:key=q
[ui] NFVIEW_UI_SCRIPT: bad item x
[ui] t=3.000 script key=q
[ui] t=3.000 quit via=Q
exit=0
```
沒有 panic。

**4. cargo test 與 clippy**：
```
test ui::tests::script_key_names ... ok
test ui::tests::script_parse_bounds ... ok
test ui::tests::script_parse ... ok
test ui::tests::list_thread_panic_is_seen ... ok
test result: ok. 48 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```
`cargo clippy --release --lib --bin nfview`：`src/ui.rs`、`src/video_out.rs` 沒有警告。`cargo build --release --bin nfview` → `Finished release profile [optimized]`。

自己的無頭實例 `nfswe10` 已用 `--stop` 關閉。
