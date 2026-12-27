# DEF-ATV-LOWRES-ALT：Apple TV 沒有給 engine 低解析度檔（`reason=notrack`）

來源：

- qa `docs/qa/DEF-ATV-SEEK-LOWRES.md`（#1155，PR #1171，main fb898ff2）。
- lead `wt/lead-build/lead-1155-qa.md` 第 3 節。
- architect `wt/lead-build/arch-techdebt.md` 的 TD-5。

程式以 main db16417b 為準。只讀程式與現有的 qa 紀錄。沒有播放，沒有申請租約。

## 1. 結論

- 是 lead 第 3 節的第 2 種情形：服務有較低的 variant，是程式沒有用。
- 原因不是篩選條件（codec、加密方式、HDCP、`lowres_check`）。Apple TV 的 `Source` 寫死 `video_alternates: Vec::new()`，engine 從來拿不到低解析度檔。
- 所以 Apple TV 一律是 `seek lowres=off reason=notrack`。docs 裡的 `reason=nokey` 只出現在 Netflix 的 G6-SEEK 紀錄。
- 修正要改 `src/appletv_play.rs`，也影響 license 要的 key。屬於高風險，需 lead。依 architect，修正任務要包含 TD-5 的實測。

## 2. 證據

### 2.1 服務有較低的 variant

`docs/qa/APPLETV-OBS4.md` 第 2.4 節記錄了 master 的畫質與 key：

- `HDCP-LEVEL=NONE` 的 `avc1` 與 `hvc1`：508×254 到 864×432，都用同 1 把 key（k3）。
- `NONE` 共 99 行（第 2.5 節）。和這次 qa 的 master「99 variants」相同。
- omniplay 選的是 `NONE` 裡最大的 1 個（`hls::select` 取面積最大，`src/hls.rs:549`）。禁谷是 862×466，集是 864×432。
- 所以同一個 `HDCP-LEVEL=NONE` 裡有比主檔低的 variant。用它不需要宣稱較高的 HDCP 或其他裝置能力，在 REQ-XPL-025 的範圍內。

限制：OBS4 是另 1 部片的觀察。禁谷 master 各畫質的高度沒有記在 log 裡（`[hls] master:` 那行只印選到的畫質）。第 5 節第 1 點補這個 log。

### 2.2 程式沒有把它交給 engine

1. plan A 的低解析度檔來自 `Source::video_alternates`。`Engine::start` 用 `pick_lowres` 從這個清單選 1 個（`src/engine.rs:1141`、`src/engine.rs:1142`）。
2. 清單是空的時，`lowres_start` 回 `Err("notrack")`（`src/engine.rs:1066`）。
3. Apple TV 的 `source` 寫死 `video_alternates: Vec::new()`（`src/appletv_play.rs:416`）。從第 1 版（32dc286c）就是這樣。
4. `tracks`（`src/appletv_play.rs:424` 起）只留 `HDCP-LEVEL=NONE`，再用 `hls::select` 與 `hls::open_master` 開 1 個影片播放清單。其他 `NONE` 的 variant 沒有開。

### 2.3 其他服務

| 服務 | `video_alternates` | plan A |
|---|---|---|
| Netflix | manifest 的較低畫質（`src/nfsource.rs:351`） | 有 |
| Apple TV | 空（`src/appletv_play.rs:416`） | 沒有 |
| Disney+ | 空（`src/disney_play.rs:1637`） | 沒有 |
| YouTube、預告片 | 空 | 沒有 |

- PR #1171 加的 `LowKey::playlist` 只在低解析度檔是 HLS 時有值（`src/engine.rs:1077`）。現在沒有服務會走到這條路徑。
- Disney+ 是同樣的情形。這次不處理，記在第 6 節。

## 3. 要不要修

- 修的好處：seek 後第 1 段用低解析度檔，第 1 張畫格較快出現（G6-SEEK）。
- 現況：qa 的 2 次 seek，`frame_ms` 是 173 ms 與 424 ms。Apple TV 的 seek 現在已經夠快。
- 建議：pm 排低優先。修了才能做 TD-5 的實測，#1171 的 `(playlist)` 路徑才會用到。

## 4. 修正（需 lead：改 Apple TV 的軌與 license 的 key）

### 4.1 Scope

`src/appletv_play.rs` 與它的測試。必要時改 `src/hls.rs` 的開清單函式。不改 `src/engine.rs` 的 plan A、CDM 與 license 的規則。

### 4.2 Steps

1. `tracks` 選完主檔後，在同一組 `HDCP-LEVEL=NONE` 的 variant 裡，找高度比主檔低的 `avc1` variant。條件和 `hls::select` 的 `ok` 相同（`src/hls.rs:542`）。
2. 只取 1 個：高度最接近 480、比主檔低的那個（和 `pick_lowres` 相同）。沒有時清單照舊是空的。
3. 用和主檔相同的方式開它的媒體播放清單：同一個 `PlaylistHeaders`（cookie 與 header），同樣放進 `keep_texts`。
4. 放進 `Source::video_alternates`：`(高度, Track { url, sidx: None })`。
5. license：低解析度檔播放清單的 Widevine key，和主檔相同時不用改。不同時，加進 `AppleLicense` 要的 key。這點請 lead 決定要不要做，或不同時就不給低解析度檔。
6. log：`[appletv] lowres alternate <寬>x<高> hdcp=NONE`，沒有時印 `[appletv] lowres alternate none`。不印網址與 key id。

### 4.3 不可以做

- 不選 `TYPE-0`、`TYPE-1` 的 variant。
- 不改宣稱的 HDCP 或裝置能力（REQ-XPL-025）。
- 低解析度檔的 key 不能用時，照舊關掉 plan A，seek 用主檔（`lowres_after_license`）。

### 4.4 Acceptance Criteria

1. 單元測試：
   - master 有 `NONE` 的 862×466、640×346、416×226：`video_alternates` 只有 1 個，高度 346。
   - master 的 `NONE` 只有 1 種高度：`video_alternates` 是空的。
   - `TYPE-0` 有較低的 variant、`NONE` 沒有：`video_alternates` 是空的。
2. 改到播放與 seek 的路徑。合併前由 platform-merge 用 release build 跑 regress，結果和 main 相同。
3. TD-5 的實測（qa，要 lead 同意的 Apple TV 租約）：禁谷從 30 s 播 20 s，再 seek 到 300 s。
   - log 有 `[appletv] lowres alternate`，而且不是 `none`。
   - log 有 `seek lowres: key of the low-resolution file usable`。是否帶 `(playlist)`，照實記錄。
   - seek 後第 1 段是低解析度，之後換回主檔。
   - `decode_errors=0`，`license released`，結束碼 0。

### 4.5 一行試播

`cargo test --lib appletv_play::tests::lowres`（帳號實測只由 qa 在合併後做）。

## 5. 不用租約也可以先補的 log

1. `[hls] master:` 之後加 1 行：`HDCP-LEVEL=NONE` 的 `avc1` variant 的高度清單，例如 `[appletv] none heights=226,346,466`。只印數字。
2. 這行可以併進第 4 節的任務。qa 之後的 Apple TV 播放就能確認禁谷有哪些高度。

## 6. 其他

- Disney+ 也沒有給低解析度檔（`src/disney_play.rs:1637`）。要做時另開任務，交 pm 與 architect。
- #1155 的驗收 3 照 lead `lead-1155-qa.md` 第 2 節判定，這份交接單不影響。

## 7. 更正（2026-12-27，architect `wt/lead-build/arch-atv-lowres-alt.md`）

- 第 4.1 節「不改 `src/engine.rs` 的 plan A」不成立。
- engine 的 plan A 只用低解析度檔的第 1 個 init：seek 時送 `lix.0`（`src/engine.rs:2917`），開啟時的檢查也只比第 1 個 init。
- Apple TV 的第 1 個 init 是不加密的片頭。只改 `src/appletv_play.rs` 時，seek 到正片會配到不加密的 init。現在正常的 seek 會壞掉。
- triage 查的時候只看了「為什麼沒有低解析度檔」，沒有查 engine 怎麼用多個 map 的低解析度檔。這是 triage 的遺漏。
- 下一步照 lead 對 architect 第 4 節的決定。triage 同意建議 A：先擱置，第 3 節記成技術債。
