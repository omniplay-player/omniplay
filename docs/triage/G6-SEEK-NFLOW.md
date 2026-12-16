# G6-SEEK-NFLOW 第 1 步：查證

lead 交接單 `wt/lead-build/triage-g6-seek-nflow.md`。triage，2026-12-17，main da26c1a。

範圍：只查程式、文件、qa 報告，並用 Sintel 重現。沒有播 Netflix 或 Disney+。沒有申請租約，也沒有送帳號請求。

## 1. 結論

**判定：可做。** 第 2 項有不確定之處，但程式已有防護，所以可以先實作，再由 qa 實測確認。

| 項目 | 結果 | 根據 |
|---|---|---|
| 1. manifest 的低解析度軌 | 很可能有，而且不用另外宣告 | omniplay 的 manifest 請求已經宣告 480p 以下的 H.264 profile。`nfsource` 只取 1 條最高的軌，其他軌都丟掉（第 2 節） |
| 2. 低解析度軌的 key | **[不確定]** 很可能在同一個 license 中 | Netflix license 一律有 2 把 usable key。網頁版播放中會自動換解析度，而且不另外請求 license。`lowres_after_license` 已經會檢查。沒有 key 時就關閉方案 A，記錄 `reason=nokey`，不請求 license（第 3 節） |
| 3. 解碼器的重新初始化 | 要重新初始化。現有程式已經處理，和來源無關 | `configure` 先 `deinit_video` 再 `init_video_h264`。Sintel 實測 3.5～7.6 ms（第 4 節） |
| 4. 暫停中跳轉停在 480p | Sintel 可以重現。原因和修正方向見第 5 節 | qa 報告與本次重現 |

- 方案 A 只用在 Sintel。低解析度軌只來自 `testcontent::video_alternates`，它只對 Sintel 1080p 的網址回傳 480p 軌。Disney+ 和 Netflix 都是 `notrack`。所以沒有「Disney+ 的做法」可以參考。不過切換程式本身（`init_action`、`switch_to`、`configure`、`lowres_fragment`）和來源無關，Netflix 可以直接用。
- 修正交接單在第 6 節。要用 Netflix 實測的項目在第 7 節，由 qa 執行。

## 2. manifest 的低解析度軌

- `msl::Msl::manifest`（`src/msl.rs` 466 到 474 行）已經宣告這些 H.264 profile：`playready-h264mpl30-dash`、`mpl31`、`mpl40`、`hpl22`、`hpl30`、`hpl31`、`hpl40`，與 3 個 `-prk-qc`。清單來自 Kodi 外掛的固定部分（`docs/player/msl.md` 8.3 節）。`mpl30`、`hpl30` 是 SD 等級（Level 3.0，最高約 720x576）。
- 所以服務回傳的 `video_tracks[0].streams[]` 很可能已經有 1080p 以下的串流。`nfsource::video`（`src/nfsource.rs` 158 行）只取最高的 `(res_h, bitrate)` 那 1 條，其他都丟掉。`Source` 只有 1 個 `video`，`Engine::start` 又只向 `testcontent::video_alternates` 要低解析度軌，所以 Netflix 是 `notrack`。
- 結論：**不用改 manifest 請求，也不用宣告不同的裝置能力**（決定 56）。只要 `nfsource` 留下較低的串流，交給 engine。
- **[不確定]** 實際的串流高度沒有記錄（log 不印串流清單）。修正會加 1 行 log（第 6 節），qa 實測時讀這一行。

## 3. 低解析度軌的 key

現有的紀錄：

| 紀錄 | 內容 |
|---|---|
| `docs/qa/G7-PLAY.md`、`G7-NET2.md`、`G7-NET3.md`、`M3.md`、`NF-LEASE-TRIAL.md`、`DEF-CDM-CERT-BLOCK.md` | 每次都是 `license ok: 2 usable key(s)` |
| `docs/player/plan.md` M5 | 「Netflix 的影片金鑰（480p 與 1080p 都一樣）不允許 CDM 只解密」。表示 M5 曾用 480p 與 1080p 解碼成功，但沒有記錄是不是同一個 license |

判讀：

- 音訊不加密的情況下，2 把 key 很可能是 2 個解析度等級的影片 key（例如 SD 與 HD）。網頁版在播放中會依頻寬自動換解析度，不另外請求 license。所以同一個 license 很可能含所有可選串流的 key。**[不確定]** 要用實測確認。
- 不管結果如何，現有程式已經符合決定 54、55：
  - `lowres_start` 從低解析度檔的 `tenc` 取 KID（`src/engine.rs` 741 行）。
  - license 套用後，`lowres_after_license`（764 行）檢查這個 KID 是不是 `KEY_USABLE`。不是時，方案 A 關閉，每次跳轉記錄 `seek lowres=off reason=nokey`，改用主檔。
  - `lowres_check`（727 行）不接受加密方式不同的檔，也不接受不加密的檔（`clear`、`scheme`）。
  - 整個流程不另外請求 license，也不印 key。
- 所以 key 不在 license 中時，結果就是「功能自動關閉」，不會違反限制。實作前不需要另外觀察。

## 4. 解碼器的重新初始化

要重新初始化。現有程式已經處理，和來源無關：

- 換檔時，`init_action`（`src/engine.rs`）回傳 `Drain`。`VideoTrack::step` 先把舊檔的畫面全部取出（`decode(None)`），再呼叫 `configure`。
- `configure`（2703 行）先 `deinit_video`，再用新檔的寬高 `init_video_h264`，並換成新檔的 SPS、PPS、`trex`、edit list。
- `lowres_fragment`（2202 行）要求低解析度片段和主檔片段的時間範圍完全相同，否則記錄 `reason=unaligned`，改用主檔。

Sintel 實測（main da26c1a，`test-seek`，暫時的 `HOME` 與 `XDG_*`，`tools/headless.sh`）：

```
[engine] video decoder 854x364 (low-resolution file, generation 1) in 6.2 ms
[engine] video decoder 1920x818 (main file, generation 1) in 3.5 ms
[engine] video decoder 854x364 (low-resolution file, generation 2) in 7.6 ms
```

Netflix 要注意的差異：

- 主檔是 `hpl40`（High profile），低解析度檔可能是 `mpl30`（Main profile）。`configure` 每次都從新檔的 `avcC` 取 SPS、PPS，所以 profile 不同也可以。**[不確定]** CDM 的實際結果要用實測確認。
- Netflix 的片段加密資訊在 PIFF `uuid` box 中。`mp4::fragment_samples` 已經支援，主檔現在就用這個路徑。
- Netflix 各解析度的片段邊界是否對齊：網頁版會在片段邊界換解析度，所以很可能對齊。**[不確定]** 沒有對齊時，`unaligned` 防護會讓方案 A 關閉。

## 5. 暫停中跳轉停在 480p

### 5.1 重現（Sintel）

指令：

```
HOME=<暫時> XDG_CONFIG_HOME=<暫時> XDG_DATA_HOME=<暫時> XDG_CACHE_HOME=<暫時> \
  tools/headless.sh <scratchpad>/omniplay test-seek '3:pause;4:seek=400;12:play;18:seek=96;22:quit'
```

log（節錄）：

```
[seek] t=4.038 action=seek=400 pos=0.800
[engine] seek lowres=on generation 1: fragment 101 from the 364p file, then the main file
[engine] seek first frame pts=400.000s (target 400.000s) after 501 ms
[seek] t=12.013 action=play pos=400.000
[engine] video decoder 1920x818 (main file, generation 1) in 3.5 ms
[engine] seek lowres end generation 1: back to 1920x818 at pts=404.000s, 11687.1 ms after the seek
```

- 暫停中的 8 秒（4.038 到 12.013 秒），畫面一直是 854x364 的第 1 張。
- 恢復播放後，低解析度片段的 4 秒（400 到 404 秒）照樣播完，才回到 1920x818。
- qa 的 G6-SEEK-FIX2 報告也有同樣的紀錄（切回時間 7712.8 ms，含暫停時間）。

### 5.2 原因

- 方案 A 的設計是「跳轉後第 1 個片段用低解析度檔，下一個片段才回到主檔」。播放中跳轉時，低解析度只持續 1 個片段（Sintel 4 秒），使用者幾乎看不到。
- 暫停中跳轉時，View 只顯示目標位置的第 1 張畫面，然後停住。這張畫面一定來自低解析度檔。主檔的片段要等低解析度片段播完才會用到，所以暫停期間不會換成 1080p。
- 這是設計的結果，不是競爭或時間的問題。

### 5.3 修正方向（建議做法：暫停中再取 1 次主檔畫面）

1. `Req` 加 1 個欄位，例如 `main_only_g: u64`：這個影片世代不用方案 A。
2. `download_job` 判斷方案 A 時，`g == main_only_g` 的世代視為關閉（記錄 `seek lowres=off reason=refine generation N`）。
3. 下載執行緒用了方案 A 時，記下這個世代（例如 `Shared::lowres_g`）。
4. `View::tick_buffering`：條件是暫停中、已顯示跳轉的第 1 張畫面、這個世代用了方案 A。符合時只把影片世代加 1，目標不變。`main_only_g` 設成新世代。音訊世代不變，所以已經準備好的 PCM 保留。
5. 新世代的第 1 張畫面（主檔，目標位置）取代原本的畫面。`[seek]` 的 `frame_ms` 仍然是低解析度畫面的時間，不改。新增 1 行 log：`seek refine generation N: 1920x818 at pts=… after … ms`。
6. 主檔畫面出現前就恢復播放時，照一般跳轉的 Buffering 處理：等主檔的第 1 張畫面與音訊。

不建議的做法：暫停中跳轉一律不用方案 A。這樣較簡單，但暫停中的 `frame_ms` 會回到改善前（主檔片段 1.7～2.0 MB，`docs/qa/G6-SEEK-FIX2.md`），REQ-PLAY-023 的改善就沒有了。

## 6. 修正交接單：G6-SEEK-NFLOW 實作

**Scope:** `src/nfsource.rs`、`src/engine.rs`、`src/testcontent.rs`（`Content::source` 填新欄位）、`src/bin/omniplay/commands/play.rs` 與 `src/browse.rs` 中建立 `Source` 的地方（只加新欄位，不改其他邏輯）。

**Background:** 第 1 到 5 節。

**Steps:**

1. `nfsource::Source` 加 `video_alternates: Vec<(u32, Track)>`（高度、檔案，含 manifest 的 sidx）。
   - Netflix：`video_tracks[0]` 中和主檔同樣 `isDrm`、`content_profile` 含 `h264`、`res_h` 小於主檔的串流，每個高度取 1 條（最高 bitrate）。
   - Sintel：照 `testcontent::video_alternates`。
   - Disney+、Angel One：空的。
2. `nfsource` 加 1 行 log：`[nfsource] video streams: h264 heights [<高度清單>], chosen <高度>`。不印網址、id。
3. `Engine::start` 改用 `content.video_alternates`，不再呼叫 `testcontent::video_alternates`。其他方案 A 的程式不改（`pick_lowres`、`lowres_check`、`lowres_after_license`、`lowres_fragment`）。
4. 不改 manifest 請求（`src/msl.rs`），不另外請求 license。
5. 照第 5.3 節修正暫停中跳轉。

**Acceptance Criteria:**

1. `cargo test`：
   - 用 `nfsource::fake::manifest()` 建立的 `Source`，`video_alternates` 只有比主檔低的 H.264 串流（fake 主檔是 1440，所以是 540、720、1080），沒有 vp9、沒有不同 `isDrm` 的串流。
   - 暫停中跳轉用了方案 A 時，有 1 個新的影片世代，`main_only_g` 等於它，音訊世代不變。播放中跳轉沒有這個世代。
2. Sintel（`tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`）：`test-seek '3:pause;4:seek=400;12:play;18:seek=96;22:quit'`
   - 暫停中（12 秒前）就有 `seek refine generation 2: 1920x818 at pts=400.000s`。
   - `[seek] target=400.000` 的 `frame_ms` 和改前相同等級（本次 501 ms）。
   - 恢復播放後沒有 `back to 854x364` 的畫面。
3. G6-SEEK-FIX2 的驗收 1 到 3 在 Sintel 沒有回歸（`docs/qa/G6-SEEK-FIX2.md` 的判定方法）。
4. Netflix 實測（第 7 節，qa）。

**一行試播：**

```
tools/headless.sh ./target/release/omniplay test-seek '3:pause;4:seek=400;12:play;18:seek=96;22:quit'
```

## 7. 給 qa：Netflix 實測項目

要租約，由 qa 執行。可以和下一次 Netflix 觀察一起做（DEF-NEXT-START-POS 第 5 節），同一次播放即可。不印 key、KID、網址。

1. `[nfsource] video streams:` 的高度清單與選定的高度。
2. `license ok: N usable key(s)` 的 N。
3. 開頭的 `seek lowres:` 行：`WxH file for the first fragment` 的寬高，或 `reason=`。
4. license 之後的 `seek lowres: key of the low-resolution file usable`，或 `reason=nokey`。
5. 播放中跳轉 2 次（例如 600 秒、120 秒），經 `NFVIEW_SEEK_TRACE=1`：
   - `seek lowres=on|off` 與 `reason=`。
   - `[seek-trace]` 的第 1 個片段大小（`v_bytes`），和 G6-SEEK-FIX2 的 Netflix 回歸比較。
   - `seek lowres end ... back to` 的寬高與時間。
   - `decode errors`、`dropped`。
6. 暫停中跳轉 1 次：`seek refine` 行與畫面的寬高。
7. 結束時 `license released`，沒有 E123。

判讀：

| 結果 | 處理 |
|---|---|
| `lowres=on`，沒有解碼錯誤 | 驗收通過 |
| `reason=nokey` | key 不在 license 中。Netflix 部分判定不做（決定 54、55），pm 取消 Netflix 部分。暫停中跳轉的修正照樣保留 |
| `reason=unaligned` | 片段沒有對齊。Netflix 部分判定不做，同上 |
| `notrack`，而且高度清單只有 1 個 | manifest 沒有較低的串流。不另外宣告 profile（決定 56），同上 |
| 解碼錯誤（`decoder reset`） | 交 triage 查 |
