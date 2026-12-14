# QA 報告：G3-SYNC

- **判定：** PASS（條件 1 的聲音與影音對齊待人工確認）
- **版本：** main `ae3e91a`（合併 commit `622323e`）。不是 rc。出 rc 後要用 `nfview-rc` 重測。測試期間 main 前進到 `f087c58`，只改了 `docs/releases/next.md` 與 `tasks/backlog.md`，執行檔相同。
- **執行檔：** 主 tree 的 `target/release/nfview`（04:43:28 build）
- **GPU：** AMD Radeon Graphics (RADV RENOIR)，Vulkan。程式預設選低耗電 GPU。
- **日期：** 2026-12-14
- **Netflix 實測：** 不需要。

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. 開視窗播影片與英文音軌，有聲音，畫面流暢 | PASS（聲音待人耳確認） | 2401 張，丟 0 張。送到裝置的 peak 是 1.000，不是靜音 |
| 2. REQ-PLAY-013 同步誤差：量測點與 p95 都小於 50 ms | PASS | 20 個量測點的最大值 0.6 ms。p95 0.5 ms，最大 1.7 ms。啟動期最大 3.3 ms |
| 3. 印出輸出延遲與取得方式 | PASS | `output latency=31.9ms (cpal timestamp)` |
| 4. 平均 fps 與 24 的差距小於 1 | PASS | `avg_fps=23.99` |
| 5. REQ-PLAY-102 丟棄率小於 1% | PASS | `dropped=0 (0.00%)` |
| 6. REQ-PLAY-103 背壓 | PASS | `frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s`，都沒有超過上限 |
| 7. REQ-PLAY-100 效能：CPU 40% 以下，PSS 300 MiB 以下 | PASS | `cpu_avg=27.5%`，`pss_avg=278MiB` |
| 8. 超標時查原因 | 不適用 | 沒有超標。仍附上執行緒 CPU 與記憶體組成 |
| 9. REQ-PLAY-083 解碼錯誤 | PASS | 注入 1 次：跳過，播完，rc=0。連續 3 次：停止播放，視窗顯示中文訊息 |
| 10. REQ-PLAY-123 削波 | PASS | `peak sent to device=1.000 (limited to 1.0)` |
| 11. 視窗關閉時正常結束，沒有 core | PASS | 播完自動關窗 3 次，rc 都是 0。主 tree `nfview` 的 core 數在測試前後都是 0 |
| 12. REQ-PLAY-110～112 不寫檔、沒有其他管線 | PASS | 見「條件 12」 |
| 13. REQ-PLAY-124 無音訊時用單調時鐘 | PASS | 12 個量測點的 `diff` 最大 0.001 s，條件是小於 0.5 s |

## 條件 1～8、10、11：`nfview test-play 100`

rc=0。stdout：

```
sync t=5.0s pts-clock=-0.5ms
sync t=10.0s pts-clock=-0.4ms
sync t=15.0s pts-clock=-0.6ms
sync t=20.0s pts-clock=-0.4ms
（t=25.0s 到 t=100.0s 的 16 點都是 -0.4ms）
frames: shown=2401 dropped=0 (0.00%) span=100.04s avg_fps=23.99
sync (pts - clock, after 1 s): n=2377 mean=-0.4ms p95|err|=0.5ms max|err|=1.7ms; startup max|err|=3.3ms; checkpoints=20 max|err|=0.6ms
clock: audio; output latency=31.9ms (cpal timestamp)
audio: peak sent to device=1.000 (limited to 1.0)
queues max: frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s
cdm: nonmono=0 decode_errors=0
```

stderr：

```
[test-play] GPU: AMD Radeon Graphics (RADV RENOIR) (IntegratedGpu, Vulkan)
video 1920x818 timescale 12288
[engine] output latency 31.9 ms (cpal timestamp)
```

第 15 秒起量 60 秒：

```
cpu_avg=27.5% cpu_max=33.7% pss_avg=278MiB pss_max=280MiB procs=1 secs=60
```

量測結束時的 `/proc/<pid>/smaps_rollup`：

```
Rss:              363828 kB
Pss:              287022 kB
Pss_Anon:         204716 kB
Pss_File:          82219 kB
Pss_Shmem:            87 kB
```

第 10 秒的 `top -H`：主執行緒 `nfview` 9.9%，5 個 `cdm` 執行緒各 5.0%，其他執行緒 0%。

量測時，播放視窗在前景，其他視窗沒有蓋住它。

`pts-clock` 只反映重畫延遲，量不到時鐘原點的錯誤（例如 AAC priming）。影音是否對齊要用眼睛與耳朵確認。

## 條件 9：解碼錯誤

注入 1 次：`NFVIEW_INJECT_DECODE_ERR=3 nfview test-play 20`，rc=0。

```
[engine] video fragment 3: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped (decode errors=1, in a row=1)
...
frames: shown=385 dropped=0 (0.00%) span=20.04s avg_fps=19.17
cdm: nonmono=0 decode_errors=1
```

跳過 1 個 fragment，少了 96 張畫面，所以這次的 fps 是 19.17。播放繼續到結束。

連續 3 次：`NFVIEW_INJECT_DECODE_ERR=3,4,5 nfview test-play 40`。

```
[engine] video fragment 3: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped (decode errors=1, in a row=1)
[engine] video fragment 4: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped (decode errors=2, in a row=2)
[engine] video fragment 5: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped (decode errors=3, in a row=3)
[engine] 影片連續 3 個片段解碼失敗，已停止播放。請關閉視窗後重新播放；如果一直發生，請回報問題。
```

截圖結果：視窗停在最後一張畫面，中央有半透明黑底的白字訊息，內容和 stderr 相同。中文沒有方框。截圖看完後已刪除。

視窗會保持開啟，等使用者關閉。這個環境是 Wayland，qa 不能用工具點視窗的關閉鈕，所以用 SIGTERM 結束（rc=143）。手動關閉錯誤視窗後的結束碼沒有測。

## 條件 12：`ls -l /proc/<pid>/fd`（第 10 秒）

類別整理（完整輸出 64 行）：

| 類別 | fd |
|---|---|
| stdin、stdout、stderr | 0 → `/dev/null`，1、2 → qa 的 log 檔 |
| GPU | `/dev/nvidia0`、`/dev/nvidiactl`、`/dev/nvidia-modeset`、`/dev/dri/renderD128`、`/dev/dri/renderD129`、`/dmabuf:`、`syncobj_file` |
| GPU 驅動 shader 快取 | `~/.cache/nvidia/GLCache/.../cef159b18fa562ea.toc`、`.bin` |
| 音訊（PipeWire） | 6 個 `/memfd:pipewire-memfd (deleted)` |
| 視窗（Wayland） | `/memfd:smithay-client-toolkit (deleted)` |
| socket | 6 個（PipeWire、Wayland、HTTPS 下載） |
| 程序內部 | `eventfd`、`eventpoll`、`timerfd`、`/dev/urandom` |
| pipe | fd 14（讀）與 fd 21（寫）是同一條 `pipe:[45443421]` |

- 沒有開啟一般檔案寫入影片或音訊。
- pipe 的兩端都在本程序內，是程式庫的事件喚醒用途，不連到其他程序。
- shader 快取是 NVIDIA 驅動自己開的，和 G3-VIDEO 的 strace 結果相同。

## 條件 13：`NFVIEW_NO_AUDIO=1 nfview test-play 60`

rc=0。

```
[engine] audio off (NFVIEW_NO_AUDIO); using the monotonic clock
mono t=5.0s play=5.000s wall=5.000s diff=-0.000s pts-clock=-0.4ms
（t=10.0s 到 t=45.0s 的 diff 都是 -0.000s）
mono t=50.0s play=50.000s wall=50.001s diff=-0.001s pts-clock=-0.6ms
mono t=55.0s play=55.000s wall=55.001s diff=-0.001s pts-clock=-0.6ms
mono t=60.0s play=60.000s wall=60.000s diff=-0.000s pts-clock=-0.5ms
frames: shown=1441 dropped=0 (0.00%) span=60.00s avg_fps=24.00
clock: monotonic (no audio); max|play - wall| at checkpoints=0.001s
queues max: frames=8/8 video_frag=2/2 audio_frag=0/2 pcm=n/a/1s
```

## core dump

```
head=f087c58 cores_before=0 04:44:27
cores_after=0 04:47:48
```

只計算主 tree `target/release/nfview` 路徑的項目。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:12～17:17
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。load 約 11～13。
- **結論：** 條件 2～6、9～11、13 PASS。條件 7 只記錄。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 同步誤差 < 50 ms | PASS | `test-play 100`：19 個量測點最大 0.9 ms，`p95|err|=0.6ms`，最大 12.3 ms |
| 3 輸出延遲 | PASS | `output latency=21.3ms (cpal timestamp)` |
| 4、5 fps 與丟棄 | PASS | `shown=2400 dropped=0 (0.00%)`，`avg_fps=23.87` |
| 6 背壓 | PASS | `frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s` |
| 7 CPU 與 PSS | 只記錄 | `cpu_avg=28.3%`，`pss_avg=318MiB` |
| 9 解碼錯誤 | PASS | 注入 1 次：跳過片段，rc=0。連續 3 次：停止播放，印中文訊息，rc=1 |
| 10 削波 | PASS | `peak sent to device=1.000 (limited to 1.0)` |
| 11 沒有 core | PASS | core 數在測試前後都是 0 |
| 13 無音訊用單調時鐘 | PASS | 11 個量測點的 `diff` 最大 0.000 s |

- 效能數字只記錄，不判定。這次量測沒有經 `tools/lowload.sh`（決定 53）。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
