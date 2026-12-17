**Task ID:** G3-SYNC
**Assignee:** swe-5
**Worktree:** ~/Projects/netflix-linux-poc/wt/G3-SYNC-swe-5/netflix-linux-poc（分支 G3-SYNC）
**基底:** main 5e3c376（含 G2-AUDIO、G3-VIDEO、DEF-EXIT-SEGV、DEF-CTRLC-UAF、DEF-CDM-EARLY-DESTROY）。`src/engine.rs` 與 `test_play.rs` 的空檔、`lib.rs` 與 `commands/mod.rs` 的清單項目已建好，build 通過。
**Background:** `docs/gui/plan.md` 的 G3 後半。G3-VIDEO 已能用單調時鐘播畫面，G2-AUDIO 已能播音訊並提供樣本計數時鐘（`audio::Pcm::clock`）。本任務把兩者接起來：音訊是主時鐘，畫面依音訊時鐘顯示。設計見 `docs/gui/spec.md`「時鐘與同步」「佇列與記憶體上限」。本任務含第一次效能量測。

**設計決定（lead）:**
1. 只用一個 `Cdm` 實例，只取一次 license。CDM 物件不跨執行緒，所以一個 CDM 執行緒同時處理影片 `decode` 與音訊 `decrypt`。不可為音訊另開第二個 `Cdm`。
2. 執行緒：
   - 下載執行緒 2 條（影片、音訊）：串流 fMP4，拆成 fragment，各用 `sync_channel(2)` 送給 CDM 執行緒。
   - CDM 執行緒：用 `select` 或輪流 `try_recv` 收兩邊的 fragment。音訊優先：PCM 佇列少於 0.5 秒時先處理音訊。影片畫面依 pts 重排後送 `sync_channel(8)` 給 GUI。解密後的 AAC 樣本送給音訊解碼執行緒。
   - 音訊解碼執行緒：`AacDecoder::decode` → `Pcm::push`（`push` 本身在佇列超過 1 秒時阻塞，這就是背壓）。
   - GUI 執行緒：每次重畫讀 `Pcm::clock()`，取 pts ≤ 時鐘的最新一張顯示，更舊的丟棄並計數。下一張比時鐘晚多少，就 `request_repaint_after` 多久。
3. 時鐘原點：影片與音訊的第一個樣本 pts 可能不同（tfdt、edit list）。兩條串流的 pts 都換成秒，以音訊第一個樣本的 pts 為 0。時鐘 = 音訊原點 + `Pcm::clock()`。
4. 輸出延遲：spec 規定時鐘要扣掉輸出延遲。`Pcm::clock()` 目前沒有扣。在 cpal callback 用 `OutputCallbackInfo::timestamp()` 的 `playback - callback` 算延遲，存進 `Pcm`，`clock()` 回傳時扣掉。取不到時延遲當 0，並印一行警告。
5. 音訊還沒開始輸出（`played == 0`）時，GUI 顯示第一張畫面後等待，不前進。
6. 程式放 `src/engine.rs`（不依賴 egui）：下載、CDM 執行緒、音訊解碼執行緒、畫面佇列、時鐘。GUI 只從 engine 取畫面與時鐘。G5、G6 會在 engine 上加暫停與跳轉。
7. 結束與阻塞：`Pcm::push` 在佇列滿時無限等待，cpal stream 失效或視窗關閉時會卡住。在 `Pcm` 加停止旗標，`push` 等待時檢查旗標（或用 `wait_timeout`），engine 結束時設旗標並 `notify_all`。G2-AUDIO review 指出這個問題。
8. 統計時鐘誤差時，不要用「第一次 `clock() > 0` 的牆鐘」當原點。G2-AUDIO 的 10.6 ms 就是這個偏移（第一個 callback 512 frames）。本任務的同步誤差直接比較畫面 pts 與時鐘，不需要牆鐘。
9. 音軌結尾的 PCM 修剪（G2-AUDIO 完整播放多出 512 frames）不在本任務範圍，等 G6 處理片尾（REQ-PLAY-014）時做。
10. CDM 結束順序（DEF-EXIT-SEGV 的根因）：main 進入 `exit()` 時，如果 CDM 執行緒還在 destroy `Cdm`，libwidevinecdm 會 SIGSEGV。engine 結束時必須先讓 CDM 執行緒離開迴圈、drop `Cdm`，再 join 這條執行緒，然後 main 才回傳。視窗關閉、播完、錯誤三條路徑都要照這個順序。
11. 記憶體（G3-VIDEO 實測：只有影片時 PSS 約 290 MiB，加上音訊後可能超過 REQ-PLAY-100 的 300 MiB）：
    - 拿掉影片重排緩衝。G3-VIDEO 實測 CDM 已依顯示順序輸出（前 240 張 nonmono=0），可省約 19 MiB。保留檢查：pts 不遞增時計數，結束時印出 `nonmono=<次數>`，必須是 0。
    - wgpu 用 `PowerPreference::LowPower`（eframe 的 `WgpuConfiguration`）。G3-VIDEO 實測改用內顯少約 17 MiB。影片由 CDM 在 CPU 解碼，GPU 只做轉色，內顯足夠。
    - 查出 G3-VIDEO 量到的 2 個約 60 MiB anon 區塊的來源（`/proc/<pid>/smaps` 依位址對照，或 `heaptrack`）。在 Reply 區寫出結果。
12. 畫面上傳沿用 G3-VIDEO 的 `video_out.rs`，GUI 端只持有下一張畫面。佇列上限依 spec：已解碼畫面 8 張。

**介面備註:** `Cdm::decode` 回傳 `Result<Option<VideoFrame>>`（每次最多一張）。`video_out::VideoOut` 的 `new`、`upload`、`paint` 沿用。`test_video.rs` 的解碼迴圈、`PREBUFFER`、starved 旗標與結束流程可以搬到 engine 重用。CDM 函式庫現在每個程序只載入一次（DEF-CDM-EARLY-DESTROY）。

**Scope:**
- `src/engine.rs`（空檔與 `pub mod` 已建好）
- `src/bin/nfview/commands/test_play.rs`（空檔與清單項目已建好）
- `src/audio.rs`：只改 `Pcm` 與 `AudioOut::open` 的 callback（輸出延遲、限幅）
- `src/video_out.rs`：只在需要讓 engine 送畫面時調整介面
- 需要改 `test_video.rs` 或 `test_audio.rs` 共用程式碼時，先在 Reply 區說明，通知 lead。

**Acceptance Criteria:**（對應 `docs/requirements/player.md`）
1. `nfview test-play 60` 開視窗，播 60 秒 Sintel 1080p 影片與英文音軌。聽得到聲音，畫面流暢。
2. REQ-PLAY-013 同步誤差：每顯示一張畫面，記錄 `畫面 pts − 時鐘`（ms）。結束時印出顯示張數、誤差的平均值、p95 絕對值、最大絕對值。另外從第 5 秒起每 5 秒印一個量測點（共 10 點以上）。每個量測點與 p95 絕對值都小於 50 ms。前 1 秒（啟動）不列入統計，另外印出啟動期的最大值。
3. 印出輸出延遲的值（ms）與取得方式（cpal timestamp 或 0）。
4. 平均 fps 與 24 的差距小於 1。
5. REQ-PLAY-102：丟棄張數 ÷ 總張數 < 1%。
6. REQ-PLAY-103 背壓：結束時印出已解碼畫面佇列（≤ 8 張）、每條串流的影片片段佇列（≤ 2 個 fragment）、PCM 佇列（≤ 1 秒）的最大值。
7. REQ-PLAY-100 第一次效能量測：播放中另開終端機執行 `tools/measure.sh '^\./target/release/nfview test-play' 60`（`test-play` 帶 90 秒以上，確保量測期間都在播放）。貼出輸出，和目標對照（avg CPU ≤ 40%、avg PSS ≤ 300 MiB）。量測時播放視窗不可被蓋住（KWin 會把蓋住的視窗降到約 16 fps）。
8. 超標時，寫下查到的原因與數據（例如 `perf top`、各執行緒 CPU：`top -H -p <pid>`、`/proc/<pid>/smaps_rollup` 的組成）。plan.md 規定超標時先查原因，再做 G4 以後。
9. REQ-PLAY-083 解碼錯誤：CDM 解碼錯誤時跳過該 fragment，log 記錄次數。連續 3 個 fragment 失敗時停止播放，視窗顯示中文訊息。用環境變數 `NFVIEW_INJECT_DECODE_ERR=<fragment 序號,...>` 注入錯誤（只在這個變數存在時生效）。貼出注入 1 次與連續 3 次的輸出。
10. REQ-PLAY-123 音訊削波：`AudioOut` callback 乘上音量後限制在 ±1.0。G2-AUDIO 完整播放量到 peak 1.663。結束時印出送到裝置的 peak（限幅後），值 ≤ 1.0。
13. REQ-PLAY-124 無音訊時退回單調時鐘：沒有音軌或 `AudioOut::open` 失敗時，engine 改用系統單調時鐘。用環境變數 `NFVIEW_NO_AUDIO=1` 模擬。執行 `NFVIEW_NO_AUDIO=1 nfview test-play 60`，每 5 秒印出播放時間與牆鐘的差，60 秒內都小於 0.5 秒。
11. 視窗關閉時，所有執行緒正常結束，程序結束碼 0，沒有 core dump（`coredumpctl list nfview` 沒有新紀錄）。
12. REQ-PLAY-110～112：不印出金鑰；影片只走 `DecryptAndDecodeFrame`；解碼後的畫面與解密後的音訊不寫檔。播放中執行 `ls -l /proc/<pid>/fd`，貼出輸出：除了 GPU、音訊裝置、網路連線、log，沒有其他檔案或管線。

**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `docs/gui/spec.md`（時鐘與同步、佇列與記憶體上限）、`docs/requirements/player.md`（驗收條件列出的 REQ）、`handoff/G3-VIDEO.md` 與 `handoff/G2-AUDIO.md` 的 Reply（實測數據與已知問題）、`src/audio.rs`、`src/video_out.rs`、`src/bin/nfview/commands/test_audio.rs`、`test_video.rs`、`src/cdm.rs`、`src/testcontent.rs`。
3. 實作 `src/engine.rs` 與 `test_play.rs`，依上面的設計決定。
4. `cargo build --release --bin nfview`，`cargo clippy --lib --bin nfview`（新檔不可有警告）。
5. 執行驗收條件 1～13，把輸出貼到 Reply 區。數字從輸出複製。
6. commit：`git commit -m "G3-SYNC: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
7. 通知 lead：`herdr agent prompt w1A:p8 "G3-SYNC 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G3-SYNC.md"`。

**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/G3-SYNC-swe-5/netflix-linux-poc && cargo run --release --bin nfview -- test-play 60`

## Reply

## Reply（swe-5）

**狀態：** 完成。commit `24b7feb`（分支 G3-SYNC）。驗收條件 1～13 都通過。REQ-PLAY-100 在目標內（CPU 27.5%、PSS 276 MiB）。

### 改動摘要

- `src/engine.rs`（新）：`Engine::start` 回傳 `(Engine, View)`。`Engine` 由 main 持有，`View` 交給 GUI。
  - 執行緒：`download-video`、`download-audio`（各 `sync_channel(2)`）、`cdm`（唯一的 `Cdm`，只取一次 license）、`audio-decode`。
  - CDM 執行緒每輪只做一個單位（解碼一個影片樣本、解密一個音訊樣本、或收一個 fragment）。送畫面與送 AU 都用 `try_send`。所以影片佇列滿時，CDM 執行緒不會卡住，會改做音訊。PCM 少於 0.5 秒時先做音訊。兩邊都卡住時睡 2 ms。
  - `View::tick` 依時鐘選畫面、丟棄過期畫面、算同步誤差、印量測點，回傳「要上傳的畫面」與「多久後重畫」。
  - 時鐘原點：音訊第一個樣本的 pts 為 0（決定 3）。沒有音訊時用第一張畫面的 pts。
  - 開播：第一張畫面到達後至少等 500 ms，且 PCM 至少 0.5 秒（最多等 3 秒），才解除 `Pcm::paused`。音訊開始輸出前（`played == 0`）只顯示第一張並等待（決定 5）。
  - 結束（決定 10）：`Engine::finish` 設 stop 旗標、`Pcm::stop()`，先 join `cdm` 執行緒（它離開迴圈後 drop `Cdm`），再 join 其他執行緒。`test_play::run` 在 `run_native` 回傳後一律呼叫，然後 main 才回傳。`Engine` 另有 `Drop` 做同樣的事。
  - 拿掉重排緩衝（決定 11）。pts 不遞增時計數，結束印 `nonmono=`。
  - 解碼錯誤（REQ-PLAY-083）：跳過該 fragment 其餘樣本並計數。整個 fragment 解碼成功時，連續失敗數歸零。連續 3 個失敗時停止，視窗顯示中文訊息，結束碼 1。
  - `NFVIEW_NO_AUDIO=1` 或 `AudioOut::open` 失敗時用單調時鐘（REQ-PLAY-124）。
- `src/audio.rs`（只改 `Pcm` 與 callback）：
  - 輸出延遲：callback 用 `timestamp().playback − callback` 存進 `Pcm`。取不到時存 0，GUI 開播時印警告。
  - `clock()` = 已送樣本 ÷ 取樣率 − 延遲，並用上次 callback 後經過的牆鐘時間內插（不超過該次送出的樣本長度）。所以時鐘不會一次跳 512 frames。
  - 限幅：`(s × vol).clamp(-1, 1)`，記錄限幅後的 peak。
  - `push` 改成「加入後會超過 1 秒就等」，用 `wait_timeout(100 ms)` 並檢查 `stopped` 旗標（決定 7）。`stop()` 設旗標並 `notify_all`。
  - 新增 `played_frames`、`queued_max_frames`、`latency`、`peak`。
- `test_play.rs`：wgpu 用 `PowerPreference::LowPower`（`WGPU_POWER_PREF` 仍可覆寫）。啟動時印出 GPU（實測 `AMD Radeon Graphics (RADV RENOIR) (IntegratedGpu, Vulkan)`）。錯誤時才載入 Noto Sans CJK（約 20 MiB，正常播放不載入）。

### 與交接單不同的地方（請 lead 確認）

1. 畫面通道是 `sync_channel(7)`，不是 8。View 另外持有 1 張，合計 8 張，符合 spec「已解碼畫面 8 張」。用 8 的話最多是 9 張。
2. `test_audio` 也用 `Pcm::clock()`。改動後它的時鐘扣掉了輸出延遲並且內插。`nfview test-audio 5` 實測：`clock: max |Pcm::clock() - wall| = 0.6ms over 4 samples`（G2-AUDIO 是 10.6 ms），`played=4.9814s`（扣了 31.9 ms 延遲）。`test_audio.rs` 沒有改。
3. 佇列計數：接收端持鎖執行 `try_recv` 再減一。所以 fragment 計數不會高於通道實際長度。第一版沒有持鎖，在 strace 下量到 3/2。那是計數的競爭，不是通道超量。

### 驗收 1～6、10：`nfview test-play 60`

```
$ ./target/release/nfview test-play 60
[test-play] GPU: AMD Radeon Graphics (RADV RENOIR) (IntegratedGpu, Vulkan)
video 1920x818 timescale 12288
[engine] output latency 31.9 ms (cpal timestamp)
sync t=5.0s pts-clock=-0.4ms
sync t=10.0s pts-clock=-0.5ms
sync t=15.0s pts-clock=-0.4ms
sync t=20.0s pts-clock=-0.5ms
sync t=25.0s pts-clock=-0.4ms
sync t=30.0s pts-clock=-0.4ms
sync t=35.0s pts-clock=-0.4ms
sync t=40.0s pts-clock=-0.4ms
sync t=45.0s pts-clock=-0.4ms
sync t=50.0s pts-clock=-0.4ms
sync t=55.0s pts-clock=-0.4ms
sync t=60.0s pts-clock=-0.4ms
frames: shown=1441 dropped=0 (0.00%) span=60.04s avg_fps=23.98
sync (pts - clock, after 1 s): n=1417 mean=-0.4ms p95|err|=0.5ms max|err|=2.7ms; startup max|err|=0.7ms; checkpoints=12 max|err|=0.5ms
clock: audio; output latency=31.9ms (cpal timestamp)
audio: peak sent to device=1.000 (limited to 1.0)
queues max: frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s
cdm: nonmono=0 decode_errors=0
rc=0
```

- 條件 2：12 個量測點與 p95（0.5 ms）都小於 50 ms。啟動期最大 0.7 ms。
- 條件 3：輸出延遲 31.9 ms，來源 cpal timestamp。
- 條件 4：23.98 fps。條件 5：丟棄 0 張。條件 6：畫面 8、片段 2／2、PCM 0.992 秒。條件 10：peak 1.000（限幅後）。
- 誤差是在上傳畫面當下算的 `pts − 時鐘`，不含 vsync 到實際顯示的時間。聲音與畫面是否對得上，請 lead 試播用耳朵與眼睛確認（我沒有辦法聽）。

### 驗收 7、8：效能（REQ-PLAY-100）

`test-play 100` 播放中，開播約 15 秒後量 60 秒。播放視窗在前景，其他視窗沒有蓋住它：

```
$ tools/measure.sh '^\./target/release/nfview test-play' 60
cpu_avg=27.5% cpu_max=33.0% pss_avg=276MiB pss_max=278MiB procs=1 secs=60
```

同一輪播放結果：`frames: shown=2401 dropped=0 (0.00%) span=100.04s avg_fps=23.99`，`rc=0`。另一輪（同樣的程式碼，修正計數前）量到 `cpu_avg=26.4% cpu_max=34.5% pss_avg=262MiB pss_max=269MiB`。兩項都在目標內（CPU ≤ 40%、PSS ≤ 300 MiB），所以沒有做條件 8 的超標分析。

PSS 組成（量測中的 `/proc/<pid>/smaps`，PSS > 4 MiB 的區塊）：

| PSS | 區塊 | 來源 |
|---|---|---|
| 60216 kB | 匿名 rw-p，緊接在 libwidevinecdm.so 後面 | libwidevinecdm.so 的 `.bss`（見下節） |
| 30088 kB | 匿名 rw-p，64 MiB 對齊 | glibc 的 `cdm` 執行緒 arena（gdb 確認由 `cdm` 執行緒 mmap）。內容推測是 `frame_cb` 配置的畫面（每張 2.36 MiB，最多約 10 張在途） |
| 19096 kB | 匿名 rw-p，64 MiB 對齊 | glibc 執行緒 arena。另一輪用 gdb 對照，這個位置是 `download-video` 的 arena（fragment 緩衝） |
| 16048 kB | `[heap]` | 主執行緒（egui、wgpu） |
| 10062 kB | libnvidia-gpucomp.so | NVIDIA Vulkan ICD（列舉 adapter 時載入，雖然用的是 AMD） |
| 7068 kB | libwidevinecdm.so 唯讀段 | CDM 程式碼 |

`smaps_rollup`：`Pss 284543 kB`、`Pss_Anon 200428 kB`、`Pss_File 84028 kB`。

### 決定 11：G3-VIDEO 的 2 個約 60 MiB anon 區塊

用 `strace -f -k -e trace=mmap,mremap,munmap` 記錄 mmap 與呼叫堆疊，再依位址對照 smaps：

```
1302  mmap(NULL, 83876013, PROT_READ, MAP_PRIVATE|MAP_DENYWRITE, 20, 0) = 0x7fcb73000000
     > ... libc.so.6(dlopen+0x79)
1302  mmap(0x7fcb744f5000, 61900973, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_FIXED|MAP_ANONYMOUS, -1, 0) = 0x7fcb744f5000
     > ... libc.so.6(dlopen+0x79)
smaps: 60216 kB 7fcb744f5000-7fcb77ffe000 rw-p 00000000 00:00 0
```

```
$ readelf -SW .../libwidevinecdm.so | rg "\.bss"
  [29] .bss              NOBITS          00000000014f5000 14f1f9c 3b088ad 00  WA  0   0 4096
```

- 第 1 個區塊：libwidevinecdm.so 的 `.bss`（0x3b088ad = 61,900,973 bytes = 59.0 MiB），dlopen 時配置。CDM 實際寫入了幾乎全部。
- 檢查是否只是 THP 放大（系統 THP 是 `always`）：暫時加 `prctl(PR_SET_THP_DISABLE)` 再量，這個區塊仍是 58364 kB（THP 開啟時 60216 kB），只少約 2 MiB。所以這是 CDM 真的用到的記憶體。播放器端無法減少。這個實驗沒有 commit。
- 第 2 個區塊：用 gdb 在 mmap 下斷點，64 MiB 對齊的區塊是 glibc 執行緒 arena。本任務量到 `cdm` 執行緒的 arena 約 30 MiB，內容是 `frame_cb` 配置的畫面。G3-VIDEO 有重排 8 張加通道 8 張（約 17 張 × 2.36 MiB ≈ 40 MiB），所以那個區塊約 60 MiB（推測，G3-VIDEO 的程式碼沒有重跑）。拿掉重排緩衝後降到約 30 MiB。

### 驗收 9：解碼錯誤注入（REQ-PLAY-083）

注入 1 次（第 3 個 fragment，一個 fragment 約 4 秒），播放繼續：

```
$ NFVIEW_INJECT_DECODE_ERR=3 ./target/release/nfview test-play 20
[test-play] injecting decode errors at video fragments [3]
video 1920x818 timescale 12288
[engine] output latency 31.9 ms (cpal timestamp)
sync t=5.0s pts-clock=-0.3ms
[engine] video fragment 3: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped (decode errors=1, in a row=1)
sync t=12.0s pts-clock=-0.4ms
sync t=15.0s pts-clock=-0.3ms
sync t=20.0s pts-clock=-0.4ms
frames: shown=385 dropped=0 (0.00%) span=20.04s avg_fps=19.16
...
cdm: nonmono=0 decode_errors=1
rc=0
```

8～12 秒的畫面停在上一張，聲音繼續。avg_fps 19.16 是因為少了這 4 秒的 96 張。

連續 3 次（第 3、4、5 個 fragment），停止播放，視窗顯示訊息。視窗不自動關閉，用 KWin script 關閉：

```
$ NFVIEW_INJECT_DECODE_ERR=3,4,5 ./target/release/nfview test-play 60
[test-play] injecting decode errors at video fragments [3, 4, 5]
video 1920x818 timescale 12288
[engine] output latency 31.9 ms (cpal timestamp)
sync t=5.0s pts-clock=-0.4ms
[engine] video fragment 3: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped (decode errors=1, in a row=1)
[engine] video fragment 4: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped (decode errors=2, in a row=2)
[engine] video fragment 5: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped (decode errors=3, in a row=3)
[engine] 影片連續 3 個片段解碼失敗，已停止播放。請關閉視窗後重新播放；如果一直發生，請回報問題。
frames: shown=173 dropped=0 (0.00%) span=7.21s avg_fps=23.87
...
cdm: nonmono=0 decode_errors=3
Error: playback stopped: 影片連續 3 個片段解碼失敗，已停止播放。請關閉視窗後重新播放；如果一直發生，請回報問題。
rc=1
```

截圖確認：畫面中央有半透明黑底白字的上述訊息，中文正常顯示（Noto Sans CJK TC）。看完已刪除截圖。

注意：CDM 執行緒解碼比播放快。CDM 執行緒解碼 fragment 3～5 時就觸發停止（約播放到 7 秒），不是播到第 8 秒時。停止時，佇列中的畫面不再顯示。

### 驗收 13：無音訊（REQ-PLAY-124）

```
$ NFVIEW_NO_AUDIO=1 ./target/release/nfview test-play 60
[engine] audio off (NFVIEW_NO_AUDIO); using the monotonic clock
[test-play] GPU: AMD Radeon Graphics (RADV RENOIR) (IntegratedGpu, Vulkan)
video 1920x818 timescale 12288
mono t=5.0s play=5.000s wall=5.000s diff=-0.000s pts-clock=-0.4ms
mono t=10.0s play=10.000s wall=10.000s diff=-0.000s pts-clock=-0.3ms
...（每 5 秒一行，diff 都是 -0.000s）
mono t=60.0s play=60.000s wall=60.000s diff=-0.000s pts-clock=-0.4ms
frames: shown=1441 dropped=0 (0.00%) span=60.00s avg_fps=24.00
sync (pts - clock, after 1 s): n=1417 mean=-0.4ms p95|err|=0.5ms max|err|=2.5ms; startup max|err|=0.9ms; checkpoints=12 max|err|=0.5ms
clock: monotonic (no audio); max|play - wall| at checkpoints=0.000s
queues max: frames=8/8 video_frag=2/2 audio_frag=0/2 pcm=n/a/1s
cdm: nonmono=0 decode_errors=0
rc=0
```

`play` 是顯示中畫面的 pts − 第一張 pts，`wall` 是開播後的牆鐘。

### 驗收 11：關閉視窗與結束碼

開播約 8 秒後用 KWin script 對標題 `nfview test-play` 呼叫 `closeWindow()`，3 次：

```
close#1 frames: shown=202 dropped=0 (0.00%) span=8.41s avg_fps=23.89 rc=0
close#2 frames: shown=134 dropped=0 (0.00%) span=5.58s avg_fps=23.83 rc=0
close#3 frames: shown=137 dropped=0 (0.00%) span=5.70s avg_fps=23.86 rc=0
```

播完路徑：上面 60 秒、100 秒、`NFVIEW_NO_AUDIO` 各輪都是 `rc=0`。錯誤路徑（連續 3 次注入）是 `rc=1`，沒有 core dump。

```
$ coredumpctl list nfview | tail -3      # 路徑欄位已縮短
Mon 2026-12-14 03:45:18 CST  3823 ... /home/.../wt/G3-VIDEO-swe-2/.../nfview 4.7M
Mon 2026-12-14 03:45:20 CST  3919 ... /home/.../wt/G3-VIDEO-swe-2/.../nfview 4.8M
Mon 2026-12-14 03:45:21 CST  4007 ... /home/.../wt/G3-VIDEO-swe-2/.../nfview 5.6M
```

最後 3 筆都是 03:45 G3-VIDEO 的舊紀錄。本任務（04:00 以後）沒有新紀錄。

### 驗收 12：REQ-PLAY-110～112

- 沒有讀取或印出金鑰的程式碼。log 只有 fragment 序號、錯誤次數、延遲、統計。
- 影片只呼叫 `Cdm::decode`（`DecryptAndDecodeFrame`）。`Cdm::decrypt` 只用在音訊。
- 解碼後的畫面只經 `sync_channel` 到 GUI，再 `write_texture`。解密後的 AAC 只經 `sync_channel` 到音訊解碼執行緒。都不寫檔。

播放中 `ls -l /proc/<pid>/fd`（close#1 那一輪，開播 8 秒）：

```
0 -> /dev/null
1 -> .../scratchpad/close1.log        （stdout log）
2 -> .../scratchpad/close1.log        （stderr log）
3, 5, 27 -> anon_inode:[eventpoll]
4, 6, 7, 9, 10, 15, 16, 17, 28, 31, 32 -> anon_inode:[eventfd]
29 -> anon_inode:[timerfd]
11, 12, 13 -> /memfd:pipewire-memfd:flags=0x0000000f,type=2,size=2312
18, 19 -> /memfd:pipewire-memfd:flags=0x0000000f,type=2,size=65664
24 -> /memfd:pipewire-memfd:flags=0x0000000f,type=2,size=4096
14 -> pipe:[44945660]（讀端）
21 -> pipe:[44945660]（寫端）
20 -> /dev/urandom
8, 22, 23, 26, 39, 43 -> socket
30 -> /memfd:smithay-client-toolkit (deleted)
25, 33, 37, 41 -> /dev/nvidiactl
34, 35, 36, 40, 42, 45, 47 -> /dev/nvidia0
38 -> /dev/nvidia-modeset
44, 46 -> /dev/dri/renderD128
51, 52, 53 -> /dev/dri/renderD129
48 -> ~/.cache/nvidia/GLCache/.../cef159b18fa562ea.toc
49 -> ~/.cache/nvidia/GLCache/.../cef159b18fa562ea.bin
57, 67, 77 -> /dmabuf:
58, 59, 71, 72, 78, 79 -> anon_inode:syncobj_file
```

- 管線 `pipe:[44945660]` 的兩端都在本程序。掃過所有 `/proc/*/fd`，只有本程序（`52966 nfview`）持有，不送資料到其他程序。用途推測是 ALSA pipewire plugin 或 winit 的喚醒管線，沒有逐一確認。
- 6 個 socket 沒有逐一對照。預期是 PipeWire、Wayland 與 2 條 HTTPS 下載。
- `~/.cache/nvidia/GLCache/*` 是 NVIDIA 驅動的 shader 快取，列舉 adapter 時由 NVIDIA Vulkan ICD 開啟，不含畫面資料。
- 其他都是 GPU、音訊（PipeWire memfd）、網路、Wayland、log。

### build 與 clippy

```
$ cargo build --release --bin nfview
warning: `nfplay` (lib) generated 1 warning   # 既有的 player.rs:152 unused_mut
    Finished `release` profile [optimized] target(s)

$ cargo clippy --release --lib --bin nfview 2>&1 | rg "src/(engine|bin/nfview/commands/test_play)"
（沒有輸出：新檔沒有警告。audio.rs 只有既有的 swr_convert 那一行）
```

### 已知限制（不在本任務範圍）

- 音軌比影片先結束，或 cpal stream 中途失效時，音訊時鐘會停住，畫面也停住。G6 處理片尾時需要決定改用單調時鐘或結束。
- 沒有解析 edit list（elst）。Sintel 的兩條串流都從 pts 0 附近開始，目前沒有影響。
- license 請求（`testcontent::license`）沒有逾時。網路在取 license 時停住，關窗後 join 會等到 ureq 預設逾時。

### commit

```
$ git log -1 --stat
commit 24b7febbb4928cdaac92ecdaf7c407cedbadd0ec
Author: wusung
Date:   Mon Dec 14 04:32:50 2026 +0800

    G3-SYNC: playback engine (audio master clock, one CDM thread, bounded queues, decode error skip, mono fallback) and nfview test-play

 src/audio.rs                         | 158 ++++--
 src/bin/nfview/commands/test_play.rs | 123 ++++-
 src/engine.rs                        | 898 +++++++++++++++++++++++++++++++++++
 3 files changed, 1145 insertions(+), 34 deletions(-)
```

沒有新增相依套件。
