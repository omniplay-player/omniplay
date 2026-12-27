# qa：APPLETV-PROGRESS-OBS2

- 日期：2026-12-27
- 來源：issue #1176。lead `lead-progress-obs-decision.md` 第 2 節的 2 項。
- 環境：測試瀏覽器 9339（`tools/cred_browser.py open appletv`，13:55 開，14:06 關）。租約照 autoflow 第 6.1 節自己領 `--service appletv`。
- 記錄的範圍：只記名稱、欄位路徑、型別、長度、數字與「是否相同」。字串欄位不記值。沒有記 cookie、token、header 的值與網址查詢參數的值。沒有截圖。
- 腳本在記憶體中比對值，只寫出欄位路徑。

## 0. 過程

| 次 | 片子 | 租約 | 做了什麼 | 結果 |
|---|---|---|---|---|
| 1 | 外放特務組第 1 季第 2 集（`umc.cmc.203niwm1n7h0fftkcw8r3iylz`） | 13:56 領，13:58 還 | 從片頭播 57.6 s，按 `Esc` 停止 | 播放清單與回應有記到。`np/play/json` 的內文沒有記到：腳本只看完成載入的請求 |
| 2 | 同 1 季第 3 集（`umc.cmc.60rdw75dp3hbwj33ro1s38k34`） | 14:04 領，14:06 還 | 修好腳本，同樣從片頭播 58.6 s，按 `Esc` 停止 | 全部記到 |

- 2 集播放前，劇頁面的資料都沒有這 2 集的 `playEvent`，「繼續觀看」也只有第 1 集。id 在播放前已記錄。
- 第 2 次改用第 3 集，因為第 1 次之後第 2 集已有進度。
- 2 次都只在停止時送出觀看狀態，和上一次觀察相同。第 2 次的 `np/play/json` 在停止後 0.4 s 送出（`Fetch`，204）。

## 1. 播放器的位置怎麼換算成正片的位置（驗收 1）

### 1.1 媒體清單的區段

- 主清單與媒體清單都沒有 `EXT-X-DATERANGE`。主清單也沒有 `EXT-X-CUE`、`EXT-X-START` 這類標記。主清單有 86 行 `EXT-X-SESSION-DATA`，都是分級與說明類的資料。
- 媒體清單有 12 個 `EXT-X-DISCONTINUITY`，分成 13 段。影片清單每段的 `EXTINF` 合計如下：

| 集 | 第 1 段 | 第 2 段 | 第 3 段（最長） | 第 4～13 段合計 | 全部 |
|---|---|---|---|---|---|
| 第 2 集 | 8.008 s | 42.042 s | 2912.159 s | 172.172 s | 3134.381 s |
| 第 3 集 | 8.008 s | 42.000 s | 2513.302 s | 164.164 s | 2727.474 s |

- 音訊清單的分段方式相同，每段長度相差不到 0.1 s。

### 1.2 和 `np/play/json` 的比對（第 3 集）

| 欄位 | 值 | 和清單的關係 |
|---|---|---|
| `event.vodEvent.playHeadInMilliseconds` | 59000 | 播放器停在 58.6 s |
| `event.vodEvent.mainContentInfo.playHeadInMilliseconds` | 9000 | 59000 − 50000 |
| 2 者的差 | 50000 | 第 1、2 段合計 50.008 s |
| `event.vodEvent.mediaLengthInMilliseconds` | 2692800 | 清單全部 2727.474 s，短 34.7 s |
| `event.vodEvent.mainContentInfo.lengthInMilliseconds` | 2478800 | 第 3 段 2513.302 s，短 34.5 s |
| 2 個長度的差 | 214000 | 第 1、2 段加第 4～13 段，合計 214.172 s |

- 第 2 集的結果相同。停止後的 `playables.<pid>.playEvent`：
  - `playCursorInSeconds=58`，`contentPlayCursorInSeconds=8`，差 50 s，等於第 1、2 段的合計 50.05 s。
  - `mediaLengthInSeconds=3078`，比清單全部短 56.4 s。
  - `contentMediaLengthInSeconds=2856`，比第 3 段短 56.2 s。
  - 2 個長度的差 222 s，等於第 3 段以外各段的合計 222.222 s。
- 「繼續觀看」的位置：第 2 集是 8，第 3 集是 9，等於 `mainContentInfo.playHeadInMilliseconds` 換成秒。

### 1.3 其他候選

| 候選 | 結果 |
|---|---|
| 主清單的 `EXT-X-DATERANGE` | 沒有這個標記 |
| `player-tabs` 的數字欄位 | 回應沒有數字欄位 |
| `play-metadata/vod` 的數字欄位 | 回應沒有數字欄位 |
| `playables.<pid>.duration` | 第 2 集 2912，第 3 集 2513，等於第 3 段（正片段）取整數。不等於 `mainContentInfo.lengthInMilliseconds` |
| `playables.<pid>.canonicalMetadata.duration` | 第 2 集 2880，第 3 集 2460。和 `mainContentInfo` 的長度都不同 |

### 1.4 結論

- 正片的開始位置：媒體清單用 `EXT-X-DISCONTINUITY` 分段，最長的 1 段是正片。這段之前各段的 `EXTINF` 合計，就是播放器位置和正片位置的差。2 集都符合（50 s）。
- 正片位置 = 播放器位置 − 正片段之前的合計。`np/play/json` 的 2 個位置以整數秒送出。
- 長度：2 個長度的差，等於正片段以外各段的合計（第 3 集 214 s，第 2 集 222 s）。
- 長度本身比清單短 34.5～56.4 s，原因沒有找到。上面的候選都不是。**[未確認]** 可能是播放器從影片檔讀到的長度，或 `play-metadata/vod` 查詢參數 `hlsAssetDuration` 的值。這個參數的值沒有記錄。

## 2. `np/play/json` 字串欄位的來源（驗收 2）

腳本找了這些位置：
- 播放前後所有 `tv.apple.com/api` 回應的字串欄位。
- 頁面的 HTML 與 JS 檔中的字串常值。
- 網址的查詢參數。
- `localStorage` 與 `sessionStorage`。
- `tv.apple.com` 的 cookie。

| 欄位 | 型別與長度 | 來源 |
|---|---|---|
| `context.user.id` | 字串 35 | 只在 cookie `pldfltcid` 找到相同的值。API 回應、JS 檔、儲存區都沒有 |
| `context.user.keyspace` | 字串 3 | 固定值：`mediakit~*.js` 的字串常值。回應的 `playables.<pid>.mediaMetrics.MediaIdentifier` 也含有這 3 個字 |
| `context.source` | 字串 13 | 固定值：`mediakit~*.js` 的字串常值 |
| `context.cadence` | 字串 8 | 固定值：`mediakit~*.js` 的字串常值 |
| `context.bundleId` | 字串 12 | 固定值：`main~*.js`、`mediakit~*.js`、`CommerceModalContainer~*.js` 與首頁 HTML 都有。停止後的 `shows/<id>` 與 `shows/<id>/episodes` 回應的 `data.playables.<pid>.playEvent.bundleId` 也是同樣的值 |
| `event.vodEvent.mainContentInfo.isDone` | 字串 8 | 固定值：`mediakit~*.js` 的字串常值 |
| `event.vodEvent.mainContentInfo.passThrough` | 字串 384 | `play-metadata/vod` 回應的 `data.nowPlayingPassThrough` |

- `mainContentInfo.passThrough` 和 `nowPlayingPassThrough` 的值相同（比對 1 次，相同）。
- `play-metadata/vod` 在按 `Esc` 停止時送出，比 `np/play/json` 早 0.4 s。

## 3. license 與租約（驗收 3）

- 2 次都在停止時送出 1 個 `fpsRequest`（200），和開始時的 2 個相同路徑。
- 租約都已歸還：第 1 次 13:58，第 2 次 14:06。
- 9339 已在 14:06 用 `tools/cred_browser.py close 9339` 關閉。

## 4. 帳號的變化

- 外放特務組第 2 集的觀看進度是 8 s，第 3 集是 9 s。
- 第 1 集照舊（上一次觀察時改的）。

## 5. 還沒確認的事

1. `mainContentInfo.lengthInMilliseconds` 與 `mediaLengthInMilliseconds` 比清單短 34.5～56.4 s 的原因（1.4）。
2. `context.user.id` 只在 cookie 找到。登入後的回應有沒有同樣的值，這次沒有找到（2）。
