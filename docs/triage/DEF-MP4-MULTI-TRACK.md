# DEF-MP4-MULTI-TRACK：Apple TV 加密段的影片 init 有 2 個 track，`mp4.rs` 當成 1 個

triage，2026-12-27。來源：pm `triage-lease8-pm.md`、lead `lead-lease8-triage.md`，qa 紀錄 `docs/qa/DEF-MP4-MULTI-TRUN.md`（commit `463ddf57`）。

## 1. 範圍與限制

- 只讀程式（main `0001bfea`）與 qa 的 log。不播放，沒有租約，不送請求。
- 修正改 CDM 路徑的分段解析，是決定 259 第 1 項的高風險項目。交 lead 寫技術段落，pm 開任務時標「需 lead」。

## 2. 結論

- lead 的方向 1 成立，而且範圍更大：加密段的影片 init 有 2 個 `trak`（影片與 CEA-608 字幕），每個 moof 有 2 個 `traf`。`src/mp4.rs` 的幾個函式都假設檔案只有 1 個 track。[推論]
- 這可以同時解釋 fragment 3 的 `bad NAL length`（方向 1）與之後的影片大多沒有顯示（方向 2）。
- 方向 3（`trun` 的資料起點）不成立，證據在第 3.4 節。
- #1128 不是原因：#1128 之前，`fragment_samples_with` 就把全部 `traf` 的樣本接在一起。#1128 只讓每個 `traf` 讀到全部的 `trun`。pm 可以判 #1128 Done。

## 3. 證據

### 3.1 `stsd=encv,c608` 是 2 個 track 的合計

- `stsd_entries`（`src/mp4.rs` 283 行）走過 `stbls(moov)`。`stbls`（267 行）列出 moov 裡**每個** `trak` 的 `stbl`。所以 `stsd_entries=2` 可以是 2 個 `trak` 各 1 個 entry，不一定是同 1 個 `stsd` 有 2 個 entry。
- 沒有加密的 init（fragment 1）是 `stsd_entries=1 stsd=avc1`：只有 1 個 track。
- 加密的 init（fragment 3）是 `stsd_entries=2 stsd=encv,c608`。`c608` 通常是獨立的字幕 track。[推論] 這份 init 有影片與字幕 2 個 `trak`。
- 音訊的加密 init 是 `stsd_entries=1 stsd=enca`，只有 1 個 track。這和只有影片出問題相符。

### 3.2 moof 的 2 個 `traf`

- 影片 key 那一行之後是 `truns=4 samples=87`，接著 `truns=2 samples=2`。
- 影片第 3 個分段從 8.008 s 開始，第 4 個從 11.637 s 開始，長 3.629 s。23.976 fps 的 87 幀是 3.629 s，完全相符。所以 87 是影片幀，2 是另 1 個 `traf`（字幕）的樣本。
- `fragment_samples_with`（510 行起）讀全部的 `traf`，把樣本接在同 1 個清單，不看 `tfhd` 的 `track_ID`。字幕的 2 個樣本接在 87 幀後面，當成 AVC 樣本送進 `avc_to_annexb`，回 `bad NAL length`。

### 3.3 其他只看第 1 個或最後 1 個 `trak` 的地方

| 函式 | 位置 | 現在的做法 | 2 個 track 時 |
|---|---|---|---|
| `video_info` | 695 行起 | 每個 `trak` 都用它的 `mdhd` 改寫 `info.timescale`，不管 track 的種類 | 字幕 `trak` 在後面時，影片的 timescale 變成字幕的 |
| `edit_list` | 464 行 | 只讀第 1 個 `trak` | 第 1 個是字幕時，讀到字幕的 `elst` |
| `trex_default_duration` | 426 行 | 只讀第 1 個 `trex`，註解寫「DASH 只有 1 個 track」 | 第 1 個 `trex` 是字幕時，預設樣本長度錯 |
| `fragment_samples_with` | 510 行 | 讀全部 `traf` | 字幕樣本混進影片 |

- `trak` 的順序沒有觀察過。[待觀察]

### 3.4 影片大多沒有顯示（方向 2）的讀法

- 90 s 顯示 268 幀，丟掉 9 幀，合計 277 幀。前 2 個沒有加密的分段長 8.008 s，是 192 幀。277 − 192 = 85 幀。
- 85 幀約等於 1 個加密分段（87 幀）。合理的讀法：
  - fragment 3 的 87 幀先送進 CDM，解出約 85 幀。之後的字幕樣本回 `bad NAL length`，`reset_video` 丟掉 CDM 裡還沒輸出的幀。
  - 之後的分段沒有新的錯誤，但幾乎沒有幀顯示。
- 字幕 `trak` 改寫了 `video_info` 的 timescale 時，之後每幀的顯示時間都算錯。幀太晚或太早，就會丟掉或停在 `video late at 17.967s`，但不算解碼錯誤。這和 `decode_errors=1`、`nonmono=1`、平均 3.01 fps 相符。[推論]
- 另 1 個可能：`trex` 的預設長度錯，`dts` 算錯，效果相同。
- 方向 3 不成立：有多個 `trun` 的影片 `traf` 解出了約 85 幀，沒有錯誤。資料起點算錯時，第 2 個 `trun` 的第 1 幀就會出錯。
- lead 方向 2 第 3 點（constant IV 是占位值）：IV 錯時，`DecryptAndDecodeFrame` 會解出錯的畫面或回錯誤，不會出現 85 幀正常、之後沒有錯誤的情形。可能性低，但 log 不能排除。

## 4. 修正（`src/mp4.rs`，交 lead 寫技術段落）

1. 找出要播的 `trak`：`stsd` 有 `avc1`、`avc3`、`av01`、`encv`（影片）或 `mp4a`、`enca`（音訊）的那個。記下它的 `tkhd` `track_ID`。
2. `video_info`、`audio_info`：timescale、`avcC`、加密資訊只取這個 `trak`。其他 `trak` 不改寫。
3. `edit_list`：讀這個 `trak` 的 `elst`，不讀第 1 個。
4. `trex_default_duration`：讀 `track_ID` 相同的 `trex`。
5. `fragment_samples_with`：多 1 個 `track_ID` 參數。`tfhd` 的 `track_ID` 不同的 `traf` 略過，不收它的樣本。
6. log：每個 init 第 1 次遇到時印 1 行 `[mp4] init traks=<n> play_track=<id> others=<種類,…>`。略過 `traf` 時，每軌第 1 次印 `[mp4] traf skipped track=<id> samples=<n>`。只印數字與 box 種類。
7. 只有 1 個 `trak` 的檔案（Netflix、Disney+、YouTube、沒有加密的 Apple TV 分段），結果和現在相同。

## 5. 測試（`cargo test`，自己組的分段）

1. init 有影片與 `c608` 2 個 `trak`，字幕在後面：`video_info` 的 timescale 是影片的。
2. 同一份 init，字幕在前面：`edit_list` 與 `trex_default_duration` 讀影片的。
3. moof 有影片 87 個樣本與字幕 2 個樣本的 2 個 `traf`：`fragment_samples_with` 回 87 個，`dts` 與位置都是影片的。log 有 `traf skipped`。
4. 只有 1 個 `trak` 的現有測試都通過。

## 6. 驗收（qa，合併後，lead 先同意 1 次 Apple TV 租約）

1. 「禁谷」從頭播 90 s：`decode_errors=0`。8 s 之後的顯示幀數接近 24 fps，90 s 的 `frames: shown` 大於 2000。
2. log 有 `[mp4] init traks=2`，`others` 有 `c608`。
3. log 有 `traf skipped`。
4. 設 `NFVIEW_AUDIO_STATS=1`，8 s 之後的 `[audio] stats` 音量不是 0。
5. 停止後有 `license released`，沒有 `unreleased`。
- 這次播放不能證實第 3.4 節的讀法時（例如沒有 `traks=2`），先停下來回報 lead，不連播。

## 7. 不改的部分

- 字幕：這次不顯示 CEA-608 字幕，只略過。
- `src/engine.rs` 不改，除了呼叫 `fragment_samples_with` 時多傳 `track_ID`。
