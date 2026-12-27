# DEF-ATV-LEAD-SHIFT 實測（qa）

- 對象：issue #1156，PR #1163（main 505d1843）。
- 執行檔：505d1843 的 release build（`git archive` 取出後建置）。
- release regress：platform-merge 回報 pass=16、diff=0、load_max=5.86，和 main 相同。
- 依據：`docs/triage/DEF-ATV-LEAD-SHIFT.md` 第 6.2 節、issue #1156 驗收 3、lead 的租約說明（Disney+ 加 1 項 seek 檢查）。
- 所有播放都用 `tools/headless.sh`，聲音送到 nfnull。

## 1. 結果摘要

| 項目 | 結果 |
|---|---|
| Apple TV 第 6.2 節第 1～5 項（禁谷從頭播 30 s） | PASS |
| Apple TV 第 6.2 節第 6 項（從 326 s 播 20 s） | PASS |
| Disney+ 從頭播 30 s | PASS |
| Disney+ seek 到片頭以外（lead 加的項目） | PASS（這部片沒有片頭區段，見第 3.3 節） |

## 2. Apple TV（lead 預先同意的租約 1 次）

- 租約：13:09 領，13:15 歸還。
- 用 `NFVIEW_AUDIO_STATS=1`。

### 2.1 禁谷從頭播 30 s

| 第 6.2 節 | 條件 | log | 結果 |
|---|---|---|---|
| 1 | `segment 1 first of region 0`，`shift` 約 -10 s | 影片 `tfdt 10.000s, shift -10.000s`；音訊 `tfdt 9.952s, shift -9.952s` | PASS |
| 2 | 沒有 `video late at 17.9` | 0 行 `video late` | PASS |
| 3 | `dropped` 小於 10 | `shown=668 dropped=0`，span 28.38 s | PASS |
| 4 | `clock started` 之後第 1 行有聲音的 `[audio] stats`，`t` 小於 1.0 | `t=0.716`，`gain=0.70`，音軌 English | PASS |
| 5 | `sync` 的 `max\|err\|` 小於 100 ms | `max\|err\|=10.7ms`，p95 1.5 ms | PASS |

- 其他：`decode_errors=0`，`license released`，exit 0。
- `[mp4] init traks=2 play_track=1 others=c608` 與 `traf skipped track=2` 都有出現，和 #1137 相同。
- #1137 實測時的 gain 是 0.06。這次是 0.70。

### 2.2 從 326 s 播 20 s（第 6 項，對照 #1046）

- 片子：繼續觀看列的「失敗會傳染」，`start_s=326 (bookmark)`。
- `seek first frame pts=326.034s (target 326.000s)`，和 #1046 相同。
- region 1 的第 1 段：影片 `shift -1.992s`，音訊 `shift -1.896s`。
- `shown=434 dropped=0`，`max|err|=9.8ms`，`decode_errors=0`。
- `play end ... license released`。
- 結果：PASS。

## 3. Disney+（第 6.1 節，qa 自己領租約）

- 片子：Luca（`entity-f28b825f-c207-406b-923a-67f85e6d90e0`）。播放前詳細頁 `progress=-`，id 已先記錄。
- 租約：13:17 領，13:25 歸還。

### 3.1 播放清單的結構

- 影片有 24 個 map。map 1 是正片，分段 1～718，5715.1 s。map 2～24 在正片之後，每個 4～24 s。
- 開頭沒有片頭區段（BUMPER）。region 0 就是正片。
- 驗收 3 要「有片頭區段的片」。這部片在開頭沒有片頭區段。開頭有片頭區段的 Disney+ 片，這次沒有找。

### 3.2 從頭播 30 s

| 條件 | log | 結果 |
|---|---|---|
| region 0 的 `shift` 是 `0.000s` | 影片與音訊都是 `EXTINF start 0.000s, tfdt 0.000s, shift 0.000s` | PASS |
| 沒有 `video late` | 0 行 | PASS |
| `dropped` 小於 10 | `shown=686 dropped=0`，span 29.11 s | PASS |

- `max|err|=9.7ms`，p95 0.8 ms，`decode_errors=0`。
- 字幕 zh-Hant 在 t=3.552 顯示，cues=1315。
- `license released`，exit 0，沒有 E123。

### 3.3 seek 到片頭以外

- 同一部片再播 1 次。從 0 s 開始，t=8 起按 30 次右方向鍵，間隔 0.15 s，每次 +10 s。
- 最後的 seek：`seek done target=306.603 first_pts=306.640 frame_ms=1217 resume_ms=1250`。
- log 有 10 行 `first of region 0`，`shift` 全部是 `0.000s`。最後 1 行是影片分段 39：`EXTINF start 304.304s, tfdt 304.304s, shift 0.000s`。
- 沒有 `video late`。`shown=792 dropped=0`，span 39.13 s。
- `max|err|=15.6ms`，p95 0.7 ms，`decode_errors=0`。
- `license released`，exit 0，沒有 E123。
- 限制：這部片開頭沒有片頭區段，306 s 仍在 region 0（正片）。這次沒有驗到「片頭區段之後的 region」。
- 結果：PASS（有上面的限制）。

### 3.4 第 1 句字幕的時間

- 一般播放時，log 不記錄每一句字幕出現的時間，所以沒有量第 1 句字幕的時間，也沒有和網頁版比對。
- seek 後的 log 有 1 行：`subtitles after seek: cue 55.848-57.099 shown pos=56.603 latency=0ms`。字幕在 seek 後立刻出現。
- 要和網頁版比對時，要另外做 1 次網頁觀察。

### 3.5 帳號的變化

- 2 次播放後，Luca 的觀看進度是 `progressPercentage=5`，`secondsRemaining=5811`。
- 租約在 13:25 歸還。

## 4. 結論

- Apple TV：第 6.2 節 6 項都通過。#1156 的開頭位移已修好：region 0 的 `shift` 約 -10 s，沒有 17.9 s 的 `video late`，`dropped=0`。
- 音畫差最大 10.7 ms，在 lead 補充 1 的 0.1 s 以內。
- Disney+：region 0 的 `shift` 都是 `0.000s`，從頭播與 seek 後都相同，沒有退步。
- 未完成 2 項：
  1. 開頭有片頭區段的 Disney+ 片沒有測到。
  2. 第 1 句字幕的時間沒有和網頁版比對。
- 這 2 項要不要補測，由 pm 決定。
