# DEF-DSN-STUTTER：Disney+ 畫面一頓一頓，聲音比畫面快

lead 交接單 `wt/lead-build/triage-dsn-stutter.md`、`-2.md`、`-3.md`，與 DSN-SYNC-1 的補充。triage，2026-12-16。

## 1. 結論

確定：

- 不是主機負載。公開內容在 load 15 到 30 下走同一條 CDM 路徑，掉格都是 0（第 4 節）。
- 不是 HLS 整檔下載擋住解碼。下載與解碼在不同的執行緒，中間是 channel。使用者的 log 中，下載領先播放 16 到 24 秒。
- 不是換 init segment。使用者看的那一集，第 1 個 map 涵蓋 0 到 2501.4 秒。使用者只看到約 365 秒，engine 沒有換過 map，也沒有算過位移（`region_shift` 在第 1 區固定是 0）。
- 不是解密的路徑。Disney+ 與 Netflix 都是 `cenc`，都走 CDM `DecryptAndDecodeFrame`。1920x818 的 Sintel 在 load 30 下也沒有掉格。
- engine 量的同步正常：使用者的 log 中，`sync pts-clock` 多數在 -0.2 到 -0.7 ms，最大 -10.8 ms（56 秒）。

[不確定]：

- 現有的 log 量不到使用者看到的問題。`sync pts-clock` 是 engine 選出畫面那一刻的值（畫面的 pts 減播放時鐘）。畫面上傳到 GPU、繪製、等 vsync、顯示的時間都不在這個值中。所以「畫面落後」與「一頓一頓」如果發生在選出畫面之後，現有的數字看不到。
- 使用者的程序還在執行，所以沒有結束時的報告（`frames: shown dropped`）。Disney+ 的掉格數不知道。
- Disney+ 與 Netflix 的差異還沒有量到。候選原因在第 5 節。要用 DSN-SYNC-1 的量測（第 7 節）與 1 個加量測的小任務（第 6 節）確認。

## 2. 調查範圍

- 沒有播 Disney+ 或 Netflix，沒有讀 `~/.config/omniplay/`，沒有動使用者的程序（PID 30612）。
- log：`pbd-r.txt`（541 行）、`pBD2.txt`（79 行），過濾後讀取。
- 程式：c77e354（使用者的版本）的 `src/engine.rs`、`src/ui.rs`，與 main 的 `src/audio.rs`、`src/mp4.rs`。
- 量測：c77e354 的執行檔 `~/.local/opt/omniplay-dev/c77e354/omniplay`，公開內容，主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`。

## 3. 使用者 log 的事實

| 項目 | 值 |
|---|---|
| 影片 | 1280x720 `avc1.64001f`，`cenc`，timescale 48000 |
| 幀率 | 23.976 fps。影片分段 `EXTINF` 8.008 秒（192 格） |
| 音訊分段 | `EXTINF` 8.000 秒，`keys clear` |
| edit list | 影片與音訊都沒有（`edit list video none`、`edit list audio none`） |
| 輸出延遲 | 31.9 ms（cpal timestamp），只在開始時印 1 次 |
| 輸出裝置 | 預設 sink 是類比輸出（`alsa_output.pci-0000_06_00.6.analog-stereo`），不是藍牙 |
| `sync pts-clock` | 多數 -0.2 到 -0.7 ms。超過 2 ms 的：56.1 s -10.8、60.0 s -7.1、65.0 s -2.0、300.0 s -3.0、320.4 s -4.2 |
| 掉格、重新緩衝 | 沒有 `video late` 行。結束報告沒有（程序還在執行） |
| 音訊 | 1 行 `[audio] A buffer underrun or overrun occurred.`（約 272 秒） |
| 切音軌 | 323.4 s 切到 Korean，`old track plays on`，新音軌 1000 ms 後聽到 |
| 字幕 | zh-Hant 顯示中 |
| 視窗 | 播放中切換全螢幕 10 次以上 |

## 4. 公開內容的量測

c77e354 的執行檔。數字從指令輸出複製。load 是 `/proc/loadavg` 的第 1 個值（開始／結束）。

| 內容 | 路徑 | load | 結果 |
|---|---|---|---|
| Angel One `HLS_CENC` 768x576，60 秒 | HLS、CDM、`cenc` | 15.32／16.15 | `frames: shown=1500 dropped=0 (0.00%)`；`sync … n=1475 mean=-0.4ms p95\|err\|=0.9ms max\|err\|=19.2ms` |
| Sintel 1920x818，60 秒 | DASH、CDM | 16.15／30.57 | `frames: shown=1440 dropped=0 (0.00%)`；`sync … n=1416 mean=-0.6ms p95\|err\|=1.0ms max\|err\|=15.3ms`；1 行 underrun |
| Angel One，20 秒切到 fr，60 秒 | HLS、CDM | 15.79／19.22 | `shown=1487 dropped=0`；`sync … n=1462 mean=-0.5ms p95\|err\|=1.7ms max\|err\|=12.5ms`；`audio switch gap 512 ms` |
| Angel One，30 秒切到 fr | HLS、CDM | 15.8 起 | 切換 `resume_ms=1000`；checkpoint `mean=-0.3ms max\|err\|=0.7ms` |

低負載的基準：D1-HLS 測試報告的 Angel One 60 秒是 `shown=1500 dropped=0`。

判斷：

- 主機 load 15 到 30 時，CDM 解碼 1920x818 也跟得上。負載不是掉格的原因。
- Sintel 也有 1 行 underrun，所以 underrun 不是 Disney+ 才有的現象。

## 5. Disney+ 和 Netflix 的差異（交接單 2 的 5 個問題）

| 問題 | 結果 |
|---|---|
| 1. 整檔下載擋住管線 | 不會。fetcher 與解碼在不同執行緒，經 `Msg::Frag` 的 channel。`queues max: video_frag=2/2` 在公開內容也一樣 |
| 2. 解密 | 2 者都是 `cenc`，同一個 `decode_sample`。每格的解碼時間現在沒有 log。公開內容的 1920x818 不掉格，所以 720p 的解碼時間不是瓶頸 |
| 3. 換 init segment | 使用者看的範圍沒有換 map（第 1 節）。和卡頓無關 |
| 4. 幀率與輸出節奏 | Disney+ 是 23.976 fps。24 fps 左右的內容在 60 Hz 的螢幕上，本來就是 2、3 次更新交替（3:2）。Netflix 的內容如果是 25 或 30 fps，節奏比較平均。使用者看的 Netflix 片名的幀率不知道 **[不確定]** |
| 5. 音訊與時鐘 | 時鐘＝送進裝置的樣本數減 cpal 回報的延遲（`src/audio.rs` 531 行）。Netflix 用同一個時鐘。切音軌在使用者發現問題之後才發生（323 秒），不是起因 |

候選原因（依可能性排序，都是 **[不確定]**）：

1. **選出畫面之後的延遲。** UI 每一輪先選畫面（`tick`），再上傳、繪製字幕與控制列、等 vsync。這段時間不在 `pts-clock` 中。這一輪太慢時，畫面比 pts 晚顯示，聲音就比畫面快。下一輪又要補，畫面就一頓一頓。使用者的情況有 zh-Hant 字幕、全螢幕 1920x1080、多次切換全螢幕。
2. **23.976 fps 的節奏。** 見上表第 4 項。這會讓畫面不平順，但不會讓聲音比畫面快。
3. **影片的 composition offset。** 沒有 edit list，影片第 1 格的 pts 可能大於 0（B 格）。這會讓畫面固定晚 1 到 2 格（約 42 到 83 ms），不會隨時間變大。

## 6. 要加的量測（建議另開 1 個小任務）

現有的 log 量不到候選原因 1。建議加 1 個環境變數 `NFVIEW_AV_TRACE=1`，每秒印 1 行：

```
[av] t=<秒> shown=<格數> dropped=<格數> gap_max=<ms> pass_max=<ms> late_max=<ms> pts_clock=<ms>
```

| 欄位 | 意思 |
|---|---|
| `shown`、`dropped` | 這 1 秒內上傳的格數、丟掉的格數 |
| `gap_max` | 連續 2 次上傳之間最長的牆上時間。一頓一頓時，這個值會超過 2 格的時間（83 ms） |
| `pass_max` | 最長 1 輪 UI 的時間（`eframe::Frame::info().cpu_usage`） |
| `late_max` | 上傳那一刻的時鐘減畫面的 pts，最大值。這是畫面實際落後的量 |
| `pts_clock` | 現有的值，選出畫面時的 pts 減時鐘 |

- 範圍：`src/ui.rs`（`pass` 中上傳畫面的位置）。不改播放行為。只印數字，不印畫面內容。
- 用公開內容驗證：Angel One，開字幕（`--sub-lang en`）、全螢幕，在 load 15 以上執行 60 秒。
- 合併後，DSN-SYNC-1 的 qa 量測加 `NFVIEW_AV_TRACE=1` 再跑 1 次。

## 7. DSN-SYNC-1 的量測

腳本與 qa 的步驟：`docs/triage/DSN-SYNC-1/README.md`、`docs/triage/DSN-SYNC-1/avsync.sh`。

- 用現在的 c77e354 就可以跑。可以得到：Disney+ 的掉格數、整段的同步統計、`pts-clock` 隨時間的變化、換 map 時的位移、切音軌的時間、PipeWire 的延遲設定。
- 第 6 節的量測合併前，量不到「選出畫面之後」的延遲。結果出來後，triage 依數字判定根因。

## 8. 交接單 3 的問題

1. **時鐘的來源：** 送進裝置的樣本數，減 cpal 回報的輸出延遲，用牆上時間內插（`src/audio.rs` 531 到 547 行）。cpal 經 PipeWire 的 ALSA 外掛，延遲含 PipeWire 的緩衝。裝置本身的延遲不一定包含 **[不確定]**。使用者用類比輸出，裝置延遲小。Netflix 用同一個時鐘。`sync pts-clock` 量的是選出畫面時的 pts 減這個時鐘，量不到畫面顯示的延遲。
2. **切音軌後的位移：** 新音軌從切換點之後的分段開始，用自己的 `tfdt`。公開內容切換後 2 秒內 `sync_p95_2s=1.1ms`。使用者的切換也是 `old track plays on`，沒有重複或跳過的紀錄。Netflix 與 Disney+ 共用 `Shared` 的切音軌程式。
3. **換 map 的位移：** 影片與音訊用同一個函式（`region_shift`），各自依自己的 `tfdt`。每一區只算 1 次，不累加。差距小於 0.5 秒時，位移用 0。某一區的 `tfdt` 和 `EXTINF` 差 0.1 到 0.5 秒時，影音各自偏移，最大差約 1 秒。這只發生在第 2 區之後（這一集是 2501.4 秒之後）。DSN-SYNC-1 第 1 次播 300 秒到不了。要量時，qa 用 seek 跳到 2495 秒（`DSN-SYNC-1/README.md` 第 3 節的第 3 次）。
4. **和卡頓的關係：** 時鐘只往前（`clock_at` 取最大值），不會倒退，所以不會因為時鐘跳回而重複格。時鐘往前跳時，`tick` 只顯示最新的畫面，其他的算 `dropped`。

## 9. 播放時要不要限制 build

不需要。load 30 時公開內容也不掉格。量測時仍照 `tools/lowload.sh` 記錄 load，判讀時附上。
