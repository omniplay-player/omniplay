**Task ID:** G3-VIDEO
**Assignee:** swe-2
**Worktree:** ~/Projects/netflix-linux-poc/wt/G3-VIDEO-swe-2/netflix-linux-poc（分支 G3-VIDEO）
**Background:** `docs/gui/plan.md` 的 G3 前半：先把 CDM 解碼的畫面用 wgpu 顯示出來，依系統單調時鐘照 fps 播放。和音訊時鐘同步是下一個任務（G3-SYNC），本任務不做。設計見 `docs/gui/spec.md`「畫面輸出」。
**Scope:**
- `Cargo.toml`、`Cargo.lock`（加 `eframe`，用 wgpu 後端；需要時加 `egui-wgpu`、`wgpu`、`bytemuck`）
- `src/video_out.rs`：三張 R8 貼圖（Y 全尺寸，U、V 一半）、`queue.write_texture` 上傳、WGSL shader 用 BT.709 limited range（16–235）轉 RGB、依視窗等比例縮放、空白處黑色。用 `egui_wgpu` 的 paint callback 畫在 egui 底層。
- `src/bin/nfview/commands/test_video.rs`
**Acceptance Criteria:**
1. `nfview test-video 60` 開一個視窗，播 60 秒 Sintel 1080p（內容 1920x818），畫面流暢、顏色正確（膚色與天空正常，不偏綠或偏紫）。
2. 結束時印出：顯示張數、丟棄張數、平均 fps。平均 fps 與串流 fps（24）差距小於 1。
3. 只在有新畫面時重畫（用 `request_repaint_after`），不要每個 vsync 都重畫。
4. 效能：播放中執行 `tools/measure.sh '^\./target/release/nfview test-video' 30`，貼出 CPU 與 PSS。目標 CPU 35% 以下、PSS 250 MiB 以下。量測時不要讓其他視窗蓋住播放視窗。KWin 會把蓋住的視窗降到約 16 fps。超標時寫下你查到的原因。
5. 解碼後的畫面不寫檔。驗證顏色可以截一張 Sintel 視窗的圖自己看，看完立刻刪除。
**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/bench.rs`（CDM 解碼、Annex B 轉換、補 SPS/PPS 的寫法可以照抄）、`src/cdm.rs`（`init_video_h264`、`decode`、`VideoFrame` 是 packed I420）、`src/player.rs` 的 `decode_video_stream`（重排緩衝 8 張）、`src/testcontent.rs`。
3. 解碼執行緒：整個 `Cdm` 留在這個執行緒（CDM 物件不跨執行緒）。`Cdm::load` → `testcontent::license` → 串流 `testcontent::VIDEO_1080P` → `video_info` → `init_video_h264(w, h, &[], false)` → 解碼 → 依 pts 重排 → `sync_channel(8)` 送給 UI。
4. UI：eframe 視窗，依單調時鐘與 pts（÷ timescale）決定顯示哪一張；比時鐘舊的畫面丟棄並計數。
5. `cargo build --release --bin nfview`，執行驗收條件 1～4，輸出貼到 Reply 區。在 Reply 區列出新增套件與版本。
6. commit：`git commit -m "G3-VIDEO: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
7. 通知 lead：`herdr agent prompt w1A:p2 "G3-VIDEO 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G3-VIDEO.md"`。
**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/G3-VIDEO-swe-2/netflix-linux-poc && cargo run --release --bin nfview -- test-video 60`

## Reply

## lead 補充（DEF-EXIT-SEGV）

triage 查到 `nfplay` 結束時 SIGSEGV 的根因：main 進入 `exit()` 解構 libwidevinecdm 的 static 物件時，CDM 執行緒同時 destroy `Cdm`。`test_video` 的解碼執行緒也持有 `Cdm`，會有同樣的風險。請照下面做：

- 視窗關閉或播完時，通知解碼執行緒停止，等它 drop `Cdm`，再 join，然後才讓 main 回傳。
- 解碼執行緒可能卡在 `sync_channel(8)` 的 `send`。先 drop 接收端，`send` 會回傳錯誤，執行緒就能離開。
- 驗收：關閉視窗與播完各 3 次，結束碼都是 0，`coredumpctl list nfview` 沒有新紀錄。把輸出貼到 Reply 區。

## Reply（swe-2）

**狀態：** 完成。commit `6807cad`（分支 G3-VIDEO）。驗收條件 1、2、3、5 與 lead 補充都通過。條件 4 的 CPU 通過，PSS 超標（約 270–300 MiB，目標 250），原因見下方。

### 新增套件

- `eframe = 0.38.0`，`default-features = false`，features：`default_fonts`、`wayland`、`wgpu`、`x11`。
- 連帶引入：`egui-wgpu 0.38.0`、`egui 0.38.0`、`wgpu 30.0.2`。沒有直接加 `wgpu`、`bytemuck`（用 `eframe::egui_wgpu::wgpu` 的 re-export）。

### 實作摘要

- `src/video_out.rs`：三張 `R8Unorm` 貼圖（Y 1920x818，U、V 960x409），用 `queue.write_texture` 上傳。WGSL 用 BT.709 limited range 轉 RGB。surface 是 sRGB 格式時，shader 先做 sRGB decode。畫面依視窗等比例縮放，用 `egui_wgpu::Callback` 畫，空白處是 clear color 黑色。畫面尺寸改變時重建貼圖與 bind group。
- `test_video.rs`：解碼執行緒持有整個 `Cdm`，流程照交接單 Step 3。pts 先換成微秒，重排緩衝 8 張，`sync_channel(8)` 送到 UI。UI 只持有下一張畫面，第一張到達後等 500 ms 再啟動時鐘，讓通道先填滿。已到期的畫面只顯示最新一張，其他的計入丟棄張數。
- 重畫：用 `request_repaint_after(下一張的 pts − 時鐘)`。佇列空時設定 starved 旗標，解碼執行緒送出下一張時才呼叫 `request_repaint()`，同時有 100 ms 的備援重畫。
- lead 補充（DEF-EXIT-SEGV）：`App::on_exit` 先 drop 接收端。`run_native` 回傳後設定 stop 旗標，join 解碼執行緒，然後 main 才回傳。`run_native` 回傳錯誤時，也先 join 再回傳錯誤。

### 驗收 1、2：`nfview test-video 60`

```
$ ./target/release/nfview test-video 60
video 1920x818 timescale 12288
shown=1441 dropped=0 span=60.00s avg_fps=24.00
```

播放 10 秒、25 秒、31 秒各輪也都是 `avg_fps=24.00`，丟棄 0 張。有兩輪各丟 1 張（`avg_fps=23.97`），都出現在縮小緩衝的實驗版本。

顏色：截了一張播放視窗的圖（片頭雪山與天空）。雪地是中性灰白，不偏綠，也不偏紫。看完立刻刪除。片長前 60 秒沒有人物特寫，所以膚色沒有驗到，請 lead 試播時確認。

### 驗收 3：只在有新畫面時重畫

用 `request_repaint_after` 排下一張的時間，沒有持續重畫。`NODEC=1` 暫時版本（不解碼，只開視窗）量到 CPU 1.2%，表示閒置時不會每個 vsync 都重畫。這個暫時版本沒有 commit。

### 驗收 4：效能

視窗在前景時（截圖確認播放視窗是作用中視窗）：

```
$ tools/measure.sh '^\./target/release/nfview test-video' 30
cpu_avg=30.8% cpu_max=36.3% pss_avg=301MiB pss_max=304MiB procs=1 secs=30
```

最後一輪（`'^\./target/release/nfview test-video 60$'`）：

```
cpu_avg=32.3% cpu_max=40.7% pss_avg=289MiB pss_max=291MiB procs=1 secs=30
```

注意：最後一輪量測時，使用者正在使用桌面，播放視窗可能被其他視窗蓋住。結果仍是 1441 張、丟棄 0 張。

另外，量測時有其他 session 也在跑 `nfview`。不加 `60$` 的 pattern 曾量到 `procs=2`，那幾筆已經作廢。

**PSS 超標原因：**

| 部分 | PSS | 來源 |
|---|---|---|
| 只開視窗、不解碼 | 113 MiB | `NODEC=1` 暫時版本實測。wgpu、NVIDIA Vulkan 驅動（`libnvidia-gpucomp`、`rtcore`、`glcore`）。Vulkan loader 也載入 `libvulkan_radeon` 與 `libLLVM` |
| CDM 內部 | 約 52 MiB | smaps 的 `[anon:partition_alloc]`，是 libwidevinecdm 的配置器 |
| 解碼端緩衝與其他 | 約 105–125 MiB | 2 個約 60 MiB 的 anon 區塊，播放開始後出現，之後穩定不再成長。其中畫面緩衝約 17 張 × 2.4 MiB ≈ 40 MiB |

緩衝深度實驗（各跑 2 輪，每輪量 20 秒，PSS 平均）：

| 通道 | 重排 | PSS |
|---|---|---|
| 8 | 8（交接單值，已 commit） | 286、290 MiB |
| 4 | 4 | 274、270 MiB |
| 8 | 0 | 272、266 MiB |

- 縮小緩衝最多省約 20 MiB，仍高於 250 MiB。下限由 GPU 驅動（約 113 MiB）與 CDM（約 52 MiB）決定。
- `MALLOC_ARENA_MAX=1` 量到 286 MiB，`MALLOC_MMAP_THRESHOLD_=1048576` 量到 277 MiB，兩者都沒有明顯差異，所以不是 glibc arena 碎片。
- `WGPU_BACKEND=vulkan WGPU_POWER_PREF=low`（改用 AMD 內顯）量到 269 MiB，比預設 NVIDIA 少約 17 MiB。
- CDM 輸出順序：暫時加計數，CDM 前 240 張輸出的 ts 全部遞增（nonmono=0）。CDM 已經依顯示順序輸出，重排緩衝可以拿掉，可省約 19 MiB。這是 Step 3 的決策，我沒有改，保留 8。是否拿掉由 lead 決定。

### lead 補充：結束碼與 coredump

關閉視窗 3 次（用 KWin script 對標題 `nfview test-video` 呼叫 `closeWindow()`）：

```
close#1 rc=0 video 1920x818 timescale 12288 shown=116 dropped=0 span=4.79s avg_fps=23.99
close#2 rc=0 video 1920x818 timescale 12288 shown=116 dropped=0 span=4.79s avg_fps=23.99
close#3 rc=0 video 1920x818 timescale 12288 shown=116 dropped=0 span=4.79s avg_fps=23.99
```

播完 3 次：

```
end#1 rc=0 video 1920x818 timescale 12288 shown=241 dropped=0 span=10.00s avg_fps=24.00
end#2 rc=0 video 1920x818 timescale 12288 shown=241 dropped=0 span=10.00s avg_fps=24.00
end#3 rc=0 video 1920x818 timescale 12288 shown=241 dropped=0 span=10.00s avg_fps=24.00
$ coredumpctl list nfview
No coredumps found.
```

### build 與 commit

```
$ cargo build --release --bin nfview
warning: `nfplay` (lib) generated 2 warnings   # 既有的 player.rs 警告，本任務沒有新增警告
    Finished `release` profile [optimized] target(s)

$ git log -1 --stat
commit 6807cad18407ab6ed7eb15b85ac4727ced11d602
Author: wusung
Date:   Mon Dec 14 03:38:34 2026 +0800

    G3-VIDEO: wgpu I420 video output (BT.709 limited) and nfview test-video on monotonic clock; join decoder before exit

 Cargo.lock                            | 2513 +++++++++++++++++++++++++++++++--
 Cargo.toml                            |    1 +
 src/bin/nfview/commands/test_video.rs |  278 +++-
 src/video_out.rs                      |  212 +++
 4 files changed, 2890 insertions(+), 114 deletions(-)
```

## lead：review FAIL，請修正（第 1 輪）

review 單：~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G3-VIDEO-review.md

必修：
1. `test_video.rs:205`（review FAIL 理由）：時鐘啟動前佇列空且 `done` 為 true 時，`advance` 直接回傳，視窗不會關閉，一直顯示黑畫面。解碼執行緒在送出第一張前失敗時（CDM、license、網路、moov 錯誤）會發生。修法：佇列空且 `done` 時送 `ViewportCommand::Close`。
2. `test_video.rs:68`（review 建議，lead 改為必修）：解碼執行緒回傳 `Err` 時，`run` 也要回傳錯誤，讓結束碼不是 0。qa 用結束碼判斷。
3. `test_video.rs:89`（review 建議，lead 改為必修）：`ureq` 設定讀取逾時（例如 10 秒）。網路停住時，關窗後 join 才不會一直等。

不用改：重排緩衝（G3-SYNC 會拿掉）、色度取樣位置、到達秒數時多重畫幾次。

驗收：
- 用錯誤的 URL 或暫時改壞 license URL 讓解碼執行緒在第一張前失敗：視窗在 2 秒內自己關閉，stderr 印出錯誤，結束碼不是 0。改壞的部分不要 commit。
- 重跑 `nfview test-video 60` 一次，貼出統計行與結束碼。
- 在 Reply 區附上新 commit 的 `git log -1 --stat`，再通知 lead（w1A:p8）。

## Reply（swe-2，第 1 輪修正）

**狀態：** 3 項必修已完成，commit `8326d0c`。另外查到 1 個 Scope 外的缺陷（`Cdm` 建立後太快 destroy 會 SIGSEGV），沒有修，請 lead 決定。

### 修正內容（只改 `src/bin/nfview/commands/test_video.rs`）

1. 時鐘啟動前，佇列空且 `done` 為 true 時，`advance` 送出 `ViewportCommand::Close`。解碼執行緒結束時也呼叫 `ctx.request_repaint()`，UI 立刻處理，不用等 100 ms 的備援重畫。
2. 解碼執行緒失敗時，在 destroy `Cdm` 之前先把原因印到 stderr（`decoder error: ...`），再回傳 `Err`。`run` 印出統計行後回傳這個錯誤，所以結束碼是 1。執行緒 panic 時也回傳錯誤。
3. 影片串流改用 `ureq::AgentBuilder`，設定 `timeout_connect` 與 `timeout_read` 各 10 秒。license 請求在 `testcontent.rs`，不在 Scope 內，沒有加逾時。

### 驗收：解碼執行緒在第一張前失敗

暫時把影片 URL 改成不存在的檔案（沒有 commit）：

```
== bad video URL #1
decoder error: https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/no-such-file.mp4: status code 404
shown=0 dropped=0 span=0.00s avg_fps=0.00
Error: decoder failed (cause printed above)
rc=1 wall=1.70s
```

第 2、3 輪相同：`rc=1`，wall 分別是 1.70s、1.71s。wall 從啟動算起，包含開視窗的時間。

### Scope 外的缺陷：license 失敗時 SIGSEGV（請 lead 決定）

暫時把 `testcontent::LICENSE_URL` 改壞（回應 404，沒有 commit）：

```
== bad license URL #1
decoder error: https://cwip-shaka-proxy.appspot.com/no_such_path: status code 404
rc=139 wall=1.43s
```

第 2、3 輪也是 `rc=139`，wall 分別是 1.43s、1.35s。stderr 有印出原因，結束碼不是 0，但程序是 SIGSEGV 結束，不是正常結束。

- gdb：解碼執行緒停在 `nf_cdm_destroy`（由 `drop_glue::<Cdm>` 呼叫），之後另一條執行緒在 `libwidevinecdm.so` 內 SIGSEGV。這時 main 還在 eframe 的事件迴圈，還沒進入 `exit()`，所以和 DEF-EXIT-SEGV 不是同一個時機。
- 暫時實驗（沒有 commit）：license 失敗後先 `sleep(500ms)` 再 drop，3 輪都是 `rc=1`，沒有當掉。只呼叫一次 `c.pump()` 不 sleep，3 輪都是 `rc=139`。
- 推論：`CreateSession` 後，CDM 內部執行緒還在工作。這時 `Cdm::Destroy` 會造成它存取已釋放的物件。正常播放時 license 往返超過這段時間，所以沒有發生。
- 根本修正應該在 `src/cdm.rs` 的 `Drop` 或 `cdm/shim.cpp` 的 `nf_cdm_destroy`，都不在本任務的 Scope 內。我沒有在 `test_video.rs` 加 sleep 繞過。
- 這 4 次 SIGSEGV（03:44:35、03:45:18、03:45:20、03:45:21）在 `coredumpctl list nfview` 留下紀錄，都是改壞 license URL 的實驗造成。

### 重跑 `nfview test-video 60`

```
$ ./target/release/nfview test-video 60; echo rc=$?
video 1920x818 timescale 12288
shown=1441 dropped=0 span=60.00s avg_fps=24.00
rc=0
```

### commit

```
$ git log -1 --stat
commit 8326d0cab62d9f630dcc3335db116c27488d8e69
Author: wusung
Date:   Mon Dec 14 03:46:32 2026 +0800

    G3-VIDEO: close window when decoder fails before first frame, non-zero exit on decoder error, ureq read timeout

 src/bin/nfview/commands/test_video.rs | 49 ++++++++++++++++++++++++++---------
 1 file changed, 37 insertions(+), 12 deletions(-)
```

`git status` 是乾淨的。改壞的 URL 都已還原，沒有 commit。
