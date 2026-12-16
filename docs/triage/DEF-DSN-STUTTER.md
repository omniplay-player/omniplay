# DEF-DSN-STUTTER：Disney+ 畫面一頓一頓，聲音比畫面快

lead 交接單 `wt/lead-build/triage-dsn-stutter.md`、`-2.md`、`-3.md`，與 DSN-SYNC-1 的補充。triage，2026-12-16。

## 1. 結論

更新（第 11 節）：主因很可能是 HLS 分段中只解碼第 1 組 `moof`。Disney+ 只顯示 37.7% 的格，同步正常。下面第 1 到 10 節是排除過程。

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

## 10. 補充 3：同一個版本，第 2 次播放同步（2026-12-16）

使用者回報第 2 次播放同步。2 次都是 c77e354。比對 pane `w1A:pBD` 的輸出（過濾後讀取）：

| 條件 | 第 1 次（不同步，PID 30612，16:29） | 第 2 次（同步，PID 9663，16:36:39） |
|---|---|---|
| 片子 | `entity-3f1e307c-…`，1280x720，23.976 fps | 同一集，同一個 variant |
| 字幕 | zh-Hant | zh-Hant |
| 視窗 | 全螢幕與視窗來回切換 10 次。152 秒之後停在視窗（1920x1052 或 1280x720） | 1.5 秒進入全螢幕（1920x1080），之後沒有切換 |
| 音軌 | 323.4 秒切到 Korean | 594.1 秒切到 Korean |
| seek | 沒有 | 開始時 3 次 |
| `sync pts-clock` | 多數 -0.2 到 -0.7 ms，最大 -10.8 ms | 273 筆，超過 2 ms 的 9 筆，最大 -12.6 ms |
| `video late` | 0 行 | 0 行 |
| underrun | 約 6 分鐘內 1 行 | 約 26 分鐘內 3 行 |
| load | 13.21（16:36） | 11.77、13.22、14.45（17:03）。16:52 起 qa 也播 2 路 Disney+ |

判斷：

- 2 次只差在視窗模式。片子、幀率、字幕、音軌、load 都相近。engine 的數字（`pts-clock`、`video late`、underrun）2 次也相近。
- 所以差異在選出畫面之後，engine 量不到的部分。這符合第 5 節的候選原因 1。全螢幕時，合成器可以直接把視窗送到螢幕。視窗模式要先經合成器合成，多 1 次排程。全螢幕與視窗的切換也會重建繪製的表面 **[不確定]**。
- 候選原因 2（23.976 fps 的節奏）與 3（composition offset）在 2 次相同。它們不能解釋第 2 次同步。可能性降低。
- 仍是推論，沒有量到。

下一步：

1. lead 轉 coordinator 問使用者 2 個問題：
   - 不同步、一頓一頓時，是不是視窗模式。
   - 全螢幕時有沒有發生。
2. TD-AV-TRACE 的驗證加 1 項：同一段公開內容，視窗模式與全螢幕各 60 秒，比較 `gap_max` 與 `late_max`。
3. DSN-SYNC-1 重跑時，第 1 次與第 2 次都在視窗模式播放（不按 `f`），另加 1 次全螢幕（`NFVIEW_UI_SCRIPT` 開頭加 `2:key=f`）。這需要 TD-AV-TRACE 合併後才有意義。

## 11. 補充 4：格數只有 37.7%（DSN-SYNC-1 第 1 次）

### 11.1 事實

- qa 的第 1 次（`docs/qa/DSN-SYNC-1.md`，d5ec06b）：`frames: shown=2700 dropped=0 (0.00%) span=298.45s avg_fps=9.04`。
- 內容是 23.976 fps。298.45 秒有約 7155 格。顯示的只有 37.7%，`dropped` 是 0。
- 同步正常：`sync (pts - clock, after 1 s): n=2676 mean=-0.4ms p95|err|=0.5ms`。53 個檢查點都在 ±3 ms 內，沒有隨時間變大。
- 使用者回報：第 2 次影音同步，但畫面仍一頓一頓。和 qa 的數字一致：同步正常，格數不足。
- 公開內容沒有這個問題：Angel One 60 秒 `shown=1500`，Sintel 60 秒 `shown=1440`。
- `dropped` 只計 UI 選格時丟掉的格。`dropped=0` 表示缺的格從來沒有到 UI。

### 11.2 根因

確定（程式）：

- HLS 的每個分段當成 1 個片段（`Frag`）。`FragRx::feed`（c77e354 的 `src/engine.rs` 2276 到 2311 行）找到第 1 個 `moof` 就回傳片段，之後收到的位元組只附加到同一個緩衝區。
- 解碼端用 `frag.buf.samples(frag.moof_end, …)` 取樣本（2717 行影片、2974 行音訊）。`mp4::fragment_samples_with` 只讀這 1 個 `moof` 中的 `trun`（`src/mp4.rs` 264 行起）。
- 所以 1 個分段檔中如果有多組 `moof` 加 `mdat`，只有第 1 組的樣本送進 CDM。其他組的樣本不解碼，也不計入任何統計。
- DASH（Netflix、Sintel）用 `sidx` 的索引，每個片段只有 1 個 `moof`，不受影響。這就是 Disney+ 與 Netflix 的差異。

推論（數字吻合，結構沒有直接看到）**[不確定]**：

- Disney+ 的影片分段是 8.008 秒（192 格）。顯示的格數是每段約 72.4 格（2700 格 ÷ 298.45 秒 × 8.008 秒）。
- 如果每段由多組 `moof` 加 `mdat` 組成，第 1 組 72 格（3.003 秒，1 個 GOP），只顯示第 1 組時是 72 ÷ 192 = 37.5%。觀察值是 37.7%。
- 畫面的表現：每 8 秒播約 3 秒，之後停在最後 1 格約 5 秒，再跳到下一段。下一格的 pts 在未來，所以不觸發 `video late`。選出的格都準時，所以 `pts-clock` 正常。
- 音訊沒有缺：使用者沒有回報聲音中斷，PCM 的時鐘也正常。推論音訊分段每段只有 1 個 `moof`。修正仍要同時處理音訊。

### 11.3 和前面各節的關係

- 第 5 節的候選原因 1 到 3 都不是主因。第 10 節的視窗模式只可能影響同步的感受，不影響格數。
- 「不同步」的感受：畫面停住約 5 秒時，嘴型和聲音對不上。第 2 次也有同樣的格數問題，但使用者在全螢幕下判斷為同步。

### 11.4 修正方式（交 lead 派工）

範圍：`src/engine.rs`（含測試）。必要時 `src/mp4.rs`。

1. `FragRx::feed` 在回傳第 1 個片段之後，繼續找同一個分段中的下一個 `moof`。每找到 1 個完整的 `moof`，回傳 1 個新的 `Frag`。新的 `Frag` 共用同一個緩衝區，記錄這個 `moof` 的起點。
2. `samples` 依 `moof` 的起點計算 `data_offset`。`trun` 中 `data_offset` 的基準是這個 `moof` 的開頭。
3. 同一個分段的各組依序送給解碼端（`Msg::Frag`）。`seq` 照舊用分段編號。`[engine] hls … segment` 的 log 加組數，例如 `moofs=3`。
4. 時間位移（`region_shift`）照舊以分段的第 1 組計算。同一個分段的其他組用同一個位移。
5. seek 照舊從分段開頭開始。

不在範圍內：DASH 的路徑不改。

### 11.5 測試案例

1. `FragRx` 收到 1 個分段，內容是 `styp`、`moof`、`mdat`、`moof`、`mdat`、`moof`、`mdat`：依序回傳 3 個 `Frag`。每個的樣本數和各自的 `trun` 相同。
2. 同上，資料分成很多小塊送入（每塊 7 位元組）：結果和第 1 項相同。
3. 第 2 組的 `trun` `data_offset` 指向第 2 組的 `mdat`：取出的樣本位元組正確。
4. 只有 1 組的分段（Angel One 的格式）：行為和現在相同。
5. engine 的流程測試：3 組、每組 4 格的分段，`frames: shown=12`。
6. 音訊分段有 2 組：PCM 的長度是 2 組的總和。
7. 用公開內容回歸：`test-hls cenc 60` 仍是 `shown=1500`，`test-play 60` 仍是 `shown=1440`。

### 11.6 確認方式

- 修正的 log 會印每段的組數。合併後，qa 用 DSN-SYNC-1 第 1 次的條件重跑：
  - 預期 `avg_fps` 約 23.9，`dropped` 接近 0，log 的組數大於 1。
  - 組數是 1，且格數仍不足時，本節的推論不成立，triage 重新查。
- 修正前想先確認結構：另做 1 個只加 log 的小改動（印每段 `moof` 的個數）。結構資料只是 box 的種類與個數，不含內容。

## 12. 補充 5：關掉字幕後仍一頓一頓（2026-12-16）

- 使用者在 c77e354 的播放中按 `C` 關掉字幕，畫面仍一頓一頓。
- 判斷：字幕繪製不是主因。這和第 11 節一致：缺的格在解碼之前就不見了，和 UI 繪製的內容無關。
- 修正任務是 DEF-DSN-MULTIMOOF（lead 已登錄，等名額派工）。範圍與測試照第 11.4、11.5 節。

## 13. 補充 6：各種條件都一頓一頓（2026-12-16）

- 使用者確認：關字幕、視窗模式、全螢幕，Disney+ 都一頓一頓。同一台機器播 Netflix 不頓。
- 判斷：和第 11 節的根因一致。字幕、視窗模式都不是原因。

### 13.1 23.976 fps 在 60 Hz 的節奏（低優先）

- 23.976 fps 在 60 Hz 的螢幕上，每格輪流顯示 2 次或 3 次更新（約 33 ms 與 50 ms 交替）。每秒約 24 格，動作連續，只有輕微的不平均。
- 第 11 節的問題是每 8 秒停約 5 秒（每秒約 9 格）。這比節奏的不平均明顯很多。使用者看到的「一頓一頓」主要是第 11 節。
- Netflix 的片如果也是 23.976 fps，節奏的影響和 Disney+ 相同。Netflix 不頓，所以節奏不是 2 者的差異。

### 13.2 使用者剛看的 Netflix 片的幀率

- 沒有資料。現有的 log（`pbd-r.txt`、`pBD.txt`、`pBD2.txt`、第 10 節讀的 pane 輸出）只有 Netflix 的登入與目錄，沒有 Netflix 的播放紀錄。
- engine 的 log 也不印幀率，只印 timescale（`video 1280x720 timescale 48000`）。
- 建議：DEF-DSN-MULTIMOOF 或之後的小任務，在 `video <寬>x<高> timescale` 這一行加幀率。幀率用第 1 個片段的樣本時間長度計算。之後 2 個服務的幀率都能從 log 取得。

## 14. 補充 7：每隔幾秒頓 1 次（2026-12-16）

使用者說：不是一直頓，是每隔幾秒頓 1 次。間隔還在估。

### 14.1 第 11 節的預測

| 項目 | 預測 |
|---|---|
| 間隔 | 每 8.008 秒 1 次（1 個影片分段） |
| 每次的長度 | 停約 5 秒（第 1 組 3.003 秒之後到下一段開頭），之後跳到下一段 |
| 聲音 | 不中斷 |

- 間隔約 8 秒，且每次停住數秒：和第 11 節一致。
- 間隔約 8 秒，但每次只停很短（例如 1 格到 0.5 秒）：間隔一致，長度不一致。這時第 11 節的組數推論要修正（例如第 1 組之後的組較短）。修正後的 log 會印每段的組數，可以確認。
- 建議 lead 轉 coordinator 再問 1 項：每次「頓」是停住幾秒，還是只跳一下。

### 14.2 間隔明顯不同時（例如 1 到 2 秒）要查的項目

下面是預先從程式看的結果，都要用量測確認 **[不確定]**：

| 項目 | 程式的現況 | 預期的間隔 |
|---|---|---|
| 影片 8.008 秒與音訊 8.000 秒的分段邊界 | 影片與音訊是不同的執行緒與 channel，時間各自來自 `tfdt`。邊界不互相等待 | 若有影響，約 8 秒 1 次，2 軌的邊界每段錯開 8 ms |
| 新分段送進解碼時的停頓 | 整檔 GET。樣本的位元組還沒到時，`decode_next` 回傳 false，等下一輪。下載領先 16 到 24 秒，正常時不會等 | 每段 1 次，約 8 秒 |
| 時鐘修正造成跳格或重複格 | `clock_at` 只往前，不倒退。往前跳時只顯示最新的格，其餘計入 `dropped`。qa 的 `dropped=0`，所以沒有跳格 | 不會造成週期性的頓 |
| progress heartbeat（30 秒） | 送出在 `disney-progress` 執行緒。UI 的 `observe` 只送 channel，不等待 | 若有影響，約 30 秒 1 次 |

- 間隔約 30 秒時，先查 heartbeat。
- 間隔約 1 到 2 秒時，上表都不符合。要 TD-AV-TRACE 的每秒 `gap_max` 找出停頓的時間點。
