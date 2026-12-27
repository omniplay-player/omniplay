# DEF-ATV-LEAD-SHIFT：Apple TV 從頭播時，不加密段接加密段跳過約 10 秒

來源：lead `wt/lead-build/lead-atv-seam.md`。qa 紀錄是 `docs/qa/DEF-MP4-MULTI-TRACK.md` 第 46～49 行（commit 1fc42f7e）。

依據：main 1fc42f7e 的程式，加上 qa 的 5 份 log（第 1、2 步的電影 2 次、第 4 步的 1 集、#1046 從 326 s 開始的 1 次）。沒有播放，沒有申請租約。

## 1. 結論

- 根因在 HLS 的時間位移 `region_shift`（`src/engine.rs:2970`）。第 1 個 discontinuity 區段（region 0）固定不位移，之後的區段都對齊 `EXTINF` 的開始時間。
- Apple TV 開頭的不加密段，tfdt 不是從 0 開始，而是約 10 s。所以 region 0 留在約 10～18 s，region 1 卻對齊到 8 s。時間軸在接點往回跳約 10 s。
- lead 的方向 1 是現象，方向 2 接近（位移的算法前後不一致，但和 init 的 trak 數無關），方向 3 不成立。
- 推論（沒有實測）：接點之後，聲音比畫面晚約 10 s，一直到播放結束。第 3.3 節說明。
- `gain=0.06` 是記下的音量 6%，不是缺陷，不用開任務（第 5 節）。

## 2. 證據

### 2.1 時鐘從約 9.945 s 開始

- 開始時的時鐘是第 1 個音訊樣本的時間（`src/engine.rs:2282`，`audio_origin_us`）。
- 第 1 次播放：`clock started` 之後第 1 行是 `[audio] stats t=10.095 frames=8192`。8192 個樣本是 0.171 s，輸出延遲 21.3 ms。所以時鐘從約 9.945 s 開始。
- 第 4 步的 1 集：`t=10.276 frames=16896`（0.352 s），算出來也是約 9.945 s。
- 音訊 region 1 的 tfdt 是 9.952 s（電影）與 9.904 s（集）。不加密段的音訊 tfdt 約 9.945 s，和 region 1 的開頭差不多。
- 不加密段在 3 份 log 都是同一組檔案（目錄的字尾是 `522610a3d43f` 與 `5d148bc34f68`）。這是各片共用的片頭，和片子本身無關。

### 2.2 接點的時間

- 影片 region 1 的 log：`segment 3 after EXT-X-DISCONTINUITY: EXTINF start 8.008s, tfdt 10.000s, shift -1.992s`。加密段的第 1 張畫格在 8.008 s。
- 不加密段沒有位移，最後 1 張畫格約在 10.0 + 8.0 = 18.0 s。第 1 次 `video late` 在 17.967 s，和這個值相符。
- 時鐘停在 17.974 s。畫格從 8.008 s 追到 17.974 s，共約 9.97 s，約 239 張。其中 200 張丟掉（`dropped=200`），每次重新緩衝後顯示 1 張，共 39 次，合計 239 張。
- `max|err|` 約 9750 ms，比 9.95 s 小一點，因為每次重新緩衝時已經丟掉一部分。

### 2.3 排除的方向

| 方向 | 判斷 | 依據 |
|---|---|---|
| 1. 畫格時間比時鐘早約 8 s | 是現象，實際是約 10 s | 第 2.2 節 |
| 2. 2 種 init 的時間設定不同 | 和 trak 數無關 | 第 4 步的集，region 1 也是不加密段（`map 2/11 ... keys clear`），一樣有 39 次 `video late` 與 `dropped=201` |
| 3. 換成 CDM 解碼要等 IDR 或初始化 | 不成立 | 同上，集的 region 1 不用 CDM。CDM 解碼器建立只用 1.8 ms |

- #1046 從 326 s 開始時沒有這個情況。跳轉把時鐘設在目標時間，播放只用到已對齊的 region 1，`first of region 1 ... shift -1.896s`。

## 3. 根因

### 3.1 程式

`region_shift` 的位移只算 region 0 以外的區段：

```rust
Some(t) if r != r0 && map.timescale > 0 => shift_us(seg.start, t, map.timescale, map.origin),
_ => 0,
```

- region 0 的位移是 0，畫格時間就是 tfdt。
- 其他區段的位移是「`EXTINF` 開始時間減 tfdt」，畫格時間對齊 `EXTINF`。
- region 0 的 tfdt 從 0 開始時，2 種算法的結果相同。Apple TV 的片頭從約 10 s 開始，結果就差約 10 s。

### 3.2 為什麼之後照常播

- 時鐘在接點停住，畫格丟到追上時鐘為止，之後畫格時間和時鐘一致。
- `sync` 只比較畫格時間和時鐘，所以 `p95|err|` 只有 0.4 ms。

### 3.3 推論：聲音與畫面差約 10 s

- 音訊不照時間排進佇列。`Pcm::push_at`（`src/audio.rs:478`）只在換音軌時用 `at_us`，其他時候都接在佇列後面。
- 所以接點之後，聲音照順序接著播 region 1 的開頭（8.056 s）。這時時鐘已在約 18 s。
- 畫面跟著時鐘，播的是約 18 s 的內容。聲音播的是約 8 s 的內容。2 者差約 9.95 s，一直到結束。
- 進度列與回報的播放位置用時鐘，也會多約 10 s。
- qa 用無頭顯示與無聲的輸出，聽不到這個差。這項沒有實測，修正後的驗收要確認。

### 3.4 同一原因的其他情形（推論，沒有實測）

- 跳轉到前 8 s：時鐘設在目標（例如 0 s），片頭的畫格在約 10 s，畫面停住約 10 s，聲音照常播。
- 其他服務：region 0 的 tfdt 從 0 開始時，結果不變。目前只看到 Apple TV 的片頭不是 0。

## 4. 修正（需 lead：改到 HLS 的時間處理）

### 4.1 `src/engine.rs` 的 `region_shift`

1. 播放清單有 `EXT-X-DISCONTINUITY` 時，region 0 也算位移。條件改成：

```rust
Some(t) if (r != r0 || h.has_discontinuity()) && map.timescale > 0 => shift_us(seg.start, t, map.timescale, map.origin),
```

2. `HlsSegs` 加 `has_discontinuity()`：任一分段的 `discontinuity` 是 true。
3. 沒有 discontinuity 的播放清單不變，位移照舊是 0。
4. region 0 位移不到 0.5 s 時（`SHIFT_MIN_US`），`shift_us` 照舊回 0。所以 region 0 的 tfdt 從 0 開始的服務不受影響。
5. region 0 的第 1 個分段也印 1 行 log，寫法同其他區段：`[engine] hls video segment 1 first of region 0: EXTINF start 0.000s, tfdt 10.000s, shift -10.000s`。

修正後，片頭在 0～8 s，region 1 從 8 s 接上。開始時的時鐘是 0。聲音與畫面的時間一致。

### 4.2 不採用的做法

- 其他區段改對齊 region 0（全部加約 10 s）：進度列、跳轉表與 `EXTINF` 不一致。從 326 s 開始時也要另外加位移。
- 在接點讓聲音跳過約 10 s：只處理現象，進度列與跳轉仍然錯。

### 4.3 請 lead 判斷

- 字幕：Apple TV 字幕的時間對 `EXTINF` 還是對 tfdt。region 1 已經對齊 `EXTINF`，修正只改片頭的 8 s。
- Disney+ 等其他用 HLS 的服務：region 0 的 tfdt 不是 0 時，時間軸會改成從 0 開始。需要確認沒有服務依賴 region 0 的原始時間。

## 5. `gain=0.06` 的來源

- `[audio] stats` 的 `gain` 是播放器的音量（`p.volume`，`src/audio.rs:357`）。
- 3 次播放的 log 都有 `[ui] volume restored=6 muted=false` 與 `output=6% via=restore`。
- 這是上次播放記下的音量（REQ-PLAY-034，所有服務共用，`src/ui.rs:1268`）。和 Apple TV 的音訊處理無關。
- `peak` 約 0.024 是乘上 0.06 之後的值，所以低。
- 不是缺陷，不用開任務。要聽到正常音量時，播放前把音量調回 100%。

## 6. 測試

### 6.1 單元測試（`src/engine.rs`）

1. `region_shift_cases` 加 1 例：有 discontinuity 的播放清單，region 0 的 tfdt 是 10 s（timescale 1000，`Some(10_000)`），回 `-10_000_000`。同一 region 的下一個分段用同一個值。
2. 加 1 例：沒有 discontinuity 的播放清單，region 0 的 tfdt 是 10 s，回 0。
3. 原本的 case 9（`region_shift(&h, 0, Some(123), ...)` 回 0）照舊通過，因為 123 ms 小於 0.5 s。
4. `multimap_server` 加 1 個變體：s1 的 tfdt 是 10000。`job_messages` 是 `Frag(1, shift -10000000)`，s2 與 s3 照舊是 `shift 4000000`。

### 6.2 實測（qa，要 Apple TV 租約）

從頭播禁谷 30 s，用 `NFVIEW_AUDIO_STATS=1`：

1. log 有 `segment 1 first of region 0`，`shift` 約 -10 s。
2. 沒有 `video late at 17.9`。
3. `dropped` 小於 10。
4. `clock started` 之後第 1 行 `[audio] stats` 的 `t` 小於 1.0。
5. `sync` 的 `max|err|` 小於 100 ms。
6. 從 326 s 開始播 20 s：結果和 #1046 相同。

## 7. 分類

- 改 HLS 的時間處理，不改 CDM、license、登入、身分與租約。硬界線不變。
- lead 要求改到時間處理時標「需 lead」，所以標「需 lead」。
- 主要檔案：`src/engine.rs`（`region_shift`、`HlsSegs` 與測試）。
