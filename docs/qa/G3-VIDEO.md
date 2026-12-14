# QA 報告：G3-VIDEO

- **判定：** FAIL（條件 4 的 PSS 超標）。其他條件 PASS。PSS 超標是已知問題，review 單寫明由 lead 判斷。
- **版本：** main `a963499`（合併 commit `73d150d`）。不是 rc。出 rc 後要用 `nfview-rc` 重測。
- **執行檔：** 主 tree 的 `target/release/nfview`
- **GPU：** NVIDIA GeForce RTX 3080 Laptop GPU
- **日期：** 2026-12-14
- **Netflix 實測：** 不需要。

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. 開視窗播 60 秒 1080p，流暢，顏色正確 | PASS | `video 1920x818`，`dropped=0`。截圖的膚色、紅髮、雪地與天空顏色正常，不偏綠或偏紫 |
| 2. 印出顯示張數、丟棄張數、平均 fps，與 24 的差距小於 1 | PASS | `shown=1441 dropped=0 span=60.00s avg_fps=24.00` |
| 3. 只在有新畫面時重畫 | PASS | 見「條件 3」 |
| 4. CPU 35% 以下，PSS 250 MiB 以下 | FAIL | CPU 平均 30.8%，PASS。PSS 平均 295 MiB，超過 250 MiB |
| 5. 解碼後的畫面不寫檔 | PASS | strace 只看到裝置檔與 shader 快取。見「條件 5」 |

## 條件 1、2、4

`./target/release/nfview test-video 60`，第 10 秒起量測 30 秒：

```
video 1920x818 timescale 12288
shown=1441 dropped=0 span=60.00s avg_fps=24.00
rc=0
cpu_avg=30.8% cpu_max=34.6% pss_avg=295MiB pss_max=299MiB procs=1 secs=30
```

- 量測時，視窗在前景，其他視窗沒有蓋住它。
- 第 40 秒左右，用 `spectacle -b -n -a` 截了 1 張視窗圖。看完後立即刪除。
- swe 的量測是 PSS 289–301 MiB，和本次一致。原因分析見 `handoff/G3-VIDEO.md` 的 Reply：GPU 驅動約 113 MiB，CDM 約 52 MiB。縮小緩衝最多省約 20 MiB，仍高於 250 MiB。要放寬目標，或拿掉重排緩衝，由 lead 決定。

## 條件 3

依程式碼確認。`src/bin/nfview/commands/test_video.rs` 的 `ui()` 做法如下：

- 有排隊的畫面時，用 `request_repaint_after(d)` 排到下一張畫面的時間。
- 佇列空了時，最多 100 ms 重畫 1 次。解碼端送出新畫面時，才喚醒 UI。

實測的 CPU 平均 30.8%，也符合沒有每個 vsync 都重畫。

## 條件 5

用 strace 記錄 `test-video 20`：

```
strace -f -e trace=openat,creat,rename,renameat2 -o v.strace ./target/release/nfview test-video 20
```

結果：`shown=481 dropped=0 span=20.00s avg_fps=24.00`，rc=0。用寫入旗標開啟的路徑：

```
      3 "/dev/dri/renderD128"
      7 "/dev/dri/renderD129"
     31 "/dev/nvidia0"
     57 "/dev/nvidiactl"
      1 "/dev/nvidia-modeset"
      2 "/home/foxdie/.cache/mesa_shader_cache/index"
      1 "/home/foxdie/.cache/nvidia/GLCache/.../cef159b18fa562ea.bin"
      1 "/home/foxdie/.cache/nvidia/GLCache/.../cef159b18fa562ea.toc"
      1 "/home/foxdie/.cache/radv_builtin_shaders/index"
      3 "/proc/self/task/N/comm"
```

只有 GPU 裝置檔、驅動的 shader 快取與執行緒名稱。沒有寫入畫面檔。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:00～17:05
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。load 約 11～13。
- **結論：** 條件 2、5 PASS。條件 1、3 沒有重測。條件 4 只記錄。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 張數與 fps | PASS | `video 1920x818`，`shown=1441 dropped=0 span=60.00s avg_fps=24.00` |
| 4 CPU 與 PSS | 只記錄 | `cpu_avg=31.2%`，`pss_avg=301MiB`。main 報告時 PSS 已超過 250 MiB（FAIL） |
| 5 不寫檔 | PASS | `test-video 20` 的寫入只有裝置檔、`/dev/null`、`/dev/tty`、shader 快取、`/proc/self/task/N/comm` |

- 條件 1（顏色）要截圖，條件 3（重畫）要讀程式碼。解碼與繪製的程式和 main 報告時相同，這次沒有重測。
- 效能數字只記錄，不判定。這次量測沒有經 `tools/lowload.sh`（決定 53）。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
