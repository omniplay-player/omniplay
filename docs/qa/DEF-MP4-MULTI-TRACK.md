# DEF-MP4-MULTI-TRACK 等 Apple TV 實測紀錄（#1136、#1114、#1036、#1062、#1044、#1046）

- 執行檔：main `100c6354` 的 release build。這個 commit 含 `b68a3fbf`（#1137）與 `fdb10d02`（#1133）。
- 日期：2026-12-27。執行者：qa。
- 租約 1：appletv，lead 同意 1 次（#1136 驗收 5）。10:48 領，11:09 歸還。
- 租約 2：appletv，lead 同意 1 次（#1046）。見第 6 節。
- 片子：禁谷，電影頁網址。從頭播，沒有 seek。
- 音訊：設 `NFVIEW_AUDIO_STATS=1`。
- log 過濾：寫檔前把 32 個十六進位字元換成 `<kid32>`，並遮掉網址的查詢值與 40 字元以上的字串。3 次播放的 log 都沒有 32 個十六進位字元。
- 播前的「繼續觀看」：3 項，都不是禁谷（第 5 節）。

## 1. 結果摘要

| 步驟 | 結果 |
|---|---|
| 1. 禁谷 90 秒 | 通過 |
| 2. 等 300 秒，再播禁谷 90 秒 | 通過 |
| 3. 劇的網址執行 `play` | 通過：播放器拒絕，沒有送 license |
| 4. 從詳細頁播 1 集 20 秒 | 通過 |
| 5. 「繼續觀看」的禁谷 | 沒有播：列裡沒有禁谷 |
| #1046：「繼續觀看」列的現有片 | 見第 6 節 |

## 2. 第 1 步與第 2 步（禁谷 90 秒，2 次）

| 項目 | 第 1 次（10:48:53） | 第 2 次（10:55:40） |
|---|---|---|
| 結束碼 | 0 | 0 |
| `[mp4] init traks=` | `traks=2 play_track=1 others=c608` | 相同 |
| `traf skipped` | `[mp4] traf skipped track=2 samples=2` | 相同 |
| `frames: shown` | 2139（`span=88.74s`） | 2126（`span=88.20s`） |
| `decode_errors` | 0 | 0 |
| `key from playlist` | `track=audio tenc=374708ff playlist=25861513`、`track=video tenc=374708ff playlist=faf3a7ee` | 相同 |
| `license requested`、`license released` | 各 1 行 | 各 1 行 |
| `unreleased`、`Error: playback stopped`、start 錯誤、逾時 | 沒有 | 沒有 |
| 8 秒後的 `[audio] stats` | `gain=0.06`。媒體時間 13.1 s 起 `rms_out` 有值 | `gain=0.06`。13.6 s 起 `rms_out` 有值 |
| `audio: peak sent to device` | 0.024 | 0.023 |
| `np/play/json`、`player-tabs` | 沒有 | 沒有 |

- 其他原文：`page playables=0 of this movie=0`、`assets from=api`。
- 前 8 秒是不加密段（`traks=1 others=-`），之後是加密段（`traks=2 others=c608`）。
- 媒體時間 10.1～12.1 s 的 `rms_src=-inf`。這段是片頭，我判斷片子本身沒有聲音。
- 第 2 次在第 1 次結束 300 秒後開始，服務沒有拒絕。

觀察（不在通過條件裡，請 lead 判斷要不要開任務）：

- 3 次播放（第 1、2、4 步）都在不加密段接到加密段時，有 39 次 `video late at 17.9xxs: clock stopped until frames are decoded (rebuffering)`。
- 這 3 次的 `dropped` 是 200、200、201。`sync` 的 `max|err|` 都是約 9750 ms。
- 第 1 步的 `sync` 是 `mean=-92.6ms p95|err|=0.4ms max|err|=9750.1ms`。p95 很小，表示誤差只在這 1 處。
- `gain=0.06` 不是 0，但數值低。原因可能是設定檔記下的音量，我沒有查。

## 3. 第 3 步（劇的網址）

- 指令：`play` 加劇的網址（`umc.cmc.6wsi780sz5tdbqcf11k76mkp7`）。
- 輸出：`無法播放：第 1 版只支援電影的網址。`，結束碼 2。
- log 沒有 `license requested`，沒有送 license。

## 4. 第 4 步（從詳細頁播 1 集）

- 操作：選片畫面搜尋「太空」，開劇的詳細頁（`page=details open id=umc.cmc.6wsi780sz5tdbqcf11k76mkp7 kind=show`），下鍵 2 次到第 2 集，按 `Enter`。
- 劇：`show seasons=5 episodes=50/50 playable=50`。第 1 季 10 集。
- 按下的集：`focus page=details episode=2`。
  - 播的 id：`play request id=umc.cmc.iv1yu51szyi6bzffjihn0q3d`。
  - 第 1 集的 id 是 `umc.cmc.58f7yvuesckz5c6bnprcgkb8s`（`play pick season=1 episode=1`），和播的 id 不同。
  - #1044 第 6 項：log 的 playable 與片子 id 是按下的那 1 集。播的不是預設的第 1 集。回應裡第 2 集的 id，log 沒有印，所以我沒有逐字比對。
- 播放：`traks=2 play_track=1 others=c608`，`traf skipped track=2 samples=1`。
  - `frames: shown=567 dropped=201 (26.17%) span=23.20s`，`decode_errors=0`。
  - 這集的 log 沒有 `key from playlist`，播放正常。
- 停止：`play end ... via=Q license released report_ms=0 release_ms=1002`。#1044 第 7 項通過。
- 第 4 步之後 `nflease.py` 沒有記 `unreleased`。

## 5. 第 5 步：「繼續觀看」列（播放前後各讀 1 次）

- 讀法：測試瀏覽器（9339）開網頁版的「繼續觀看」，讀這 1 排的回應。只記片名、數字與欄位名稱。
- 第 1 步前與第 4 步後都是下面 3 項，游標相同。禁谷不在裡面，所以第 5 步沒有播。

| 片名 | type | 游標 | 長度 | isDone | 有 showId |
|---|---|---|---|---|---|
| 失敗會傳染 | Episode | 326 | 3171 | false | 有（第 1 季第 1 集） |
| 大小賈斯汀 | Episode | 0 | 3527 | false | 有（第 1 季第 1 集） |
| 自由日 | Episode | 0 | 3504 | false | 有（第 1 季第 1 集） |

- `displayType` 欄位沒有出現。項目的欄位有 `type`、`showId`、`showTitle`、`seasonNumber`、`episodeNumber`、`playable`。全部的欄位名稱在測試紀錄裡，共 25 個。
- omniplay 的 log：`[appletv] up next items=3 ctx=3`，`home login=1 rows=10`。
- #1133 的待觀察項目：
  - 卡片的 `type` 是 `Episode`，不是 `Show`。
  - `ctx=3`。
  - 集有 `showId`。
- 選片畫面：首頁第 34 排是 Apple TV 的「繼續觀看」。第 1 張的進度條是 `0.103`，等於 326／3171。
- 按這張卡片開的詳細頁：`kind=movie`，`progress=0.103:5 分鐘/52 分鐘`，焦點在播放鍵。

## 6. #1046：「繼續觀看」列的現有片（租約 2）

- 租約：appletv，lead 同意 1 次。11:13 領，11:14 歸還。
- 卡片：失敗會傳染（`type=Episode`），游標 326，長度 3171，`isDone=false`。列裡只有這張的游標大於 0。
- 操作：首頁第 34 排第 1 張按 `Enter`，開詳細頁（`progress=0.103:5 分鐘/52 分鐘`），再按 `Enter` 播放，約 20 秒後按 `Q`。

| 項目 | log | 結果 |
|---|---|---|
| 開始位置 | `play start position ... start_s=326 (bookmark)`，`seek to 326.000s` | 通過 |
| 第 1 張畫面 | `seek first frame pts=326.034s (target 326.000s) after 2648 ms` | 通過：和游標相差 0.034 s |
| 加密段 | `traks=2 play_track=1 others=c608`，`traf skipped track=2 samples=1` | 通過 |
| 畫面 | `frames: shown=405 dropped=0 (0.00%) span=16.91s`，`decode_errors=0` | 通過 |
| 停止 | `play end ... via=Q license released report_ms=0 release_ms=278`，結束碼 0 | 通過 |
| `unreleased`、start 錯誤、逾時、`Error: playback stopped` | 沒有 | 通過 |
| 播完的「繼續觀看」 | 失敗會傳染的游標 326，長度 3171，和播前相同 | 通過 |

- omniplay 的 log：`[appletv] up next items=3 ctx=3`。
- 這次是從游標開始播，沒有經過片頭的接點，所以沒有第 2 節的重新緩衝，`dropped=0`。
