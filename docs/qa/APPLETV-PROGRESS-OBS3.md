# qa：APPLETV-PROGRESS-OBS3

- 日期：2026-12-27
- 來源：issue #1178。lead `lead-atv-progress-tech.md` 第 1 節。
- 環境：測試瀏覽器 9339（`tools/cred_browser.py open appletv`，14:08 開，14:12 關）。租約照 autoflow 第 6.1 節自己領 `--service appletv`：14:10 領，14:11 還。
- 記錄的範圍：
  - 數字。
  - `hlsAssetDuration` 的數字。
  - 5 個 JS 常值的值（issue 同意記）。
  - 沒有記 `context.user.id`、cookie、token、`passThrough` 的值與其他查詢值。
  - 沒有截圖。
- 腳本：OBS2 的腳本加 3 項，停止時記 `hlsAssetDuration`、`<video>` 的 `duration`（小數 3 位）與 5 個常值。

## 0. 過程

- 片子：外放特務組第 1 季第 4 集（`umc.cmc.3m94dlpwwzy1ttuzxb9smndkn`）。qa 以前沒有播過這集，播放前已記錄 id。
- 在劇的頁面按這集，從片頭播 30.2 s。播放器停在 27.809 s，按 `Esc` 停止。
- 停止時送出 `play-metadata/vod`、`fpsRequest`（200）與 `np/play/json`（204）。

## 1. 數字（驗收 1、2）

| 項目 | 值 |
|---|---|
| `play-metadata/vod` 的 `hlsAssetDuration` | 2816 |
| 停止時 `<video>` 的 `duration` | 2816.276 s |
| `np/play/json` 的 `event.vodEvent.mediaLengthInMilliseconds` | 2760065 |
| `np/play/json` 的 `event.vodEvent.mainContentInfo.lengthInMilliseconds` | 2550065 |
| `np/play/json` 的 `event.vodEvent.playHeadInMilliseconds` | 28000 |
| `np/play/json` 的 `event.vodEvent.mainContentInfo.playHeadInMilliseconds` | 0 |

清單各段的 `EXTINF` 合計（13 段，12 個 `EXT-X-DISCONTINUITY`）：

| 清單 | 第 1、2 段 | 第 3 段（正片段） | 第 4～13 段 | 全部 |
|---|---|---|---|---|
| 影片 | 50.300 s | 2605.353 s | 160.160 s | 2815.813 s |
| 音訊 | 50.396 s | 2605.401 s | 160.480 s | 2816.277 s |

停止後 `shows/<id>/episodes` 的 `playables.<pid>`：

| 欄位 | 值 |
|---|---|
| `duration` | 2605 |
| `canonicalMetadata.duration` | 2580 |
| `playEvent.mediaLengthInSeconds` | 2760 |
| `playEvent.contentMediaLengthInSeconds` | 2550 |
| `playEvent.playCursorInSeconds` | 28 |
| `playEvent.contentPlayCursorInSeconds` | 0 |

## 2. 關係（驗收 3）

1. `<video>` 的 `duration`（2816.276 s）等於音訊清單的全部合計（2816.277 s），不是影片清單（2815.813 s）。OBS2 的第 3 集也一樣：`duration` 2727.9 s，音訊清單合計 2727.927 s。
2. `hlsAssetDuration`（2816）是 `<video>` 的 `duration` 去掉小數。
3. `mediaLengthInMilliseconds`（2760.065 s）比 `duration` 短 56.211 s。
4. `mainContentInfo.lengthInMilliseconds`（2550.065 s）比 `mediaLengthInMilliseconds` 短 210.000 s。
   - 正片段以外的合計是 210.460 s（影片）與 210.876 s（音訊），不是整數。
   - 210 s 是整數秒：第 1、2 段 50 s 加第 4～13 段 160 s，2 個值都去掉小數。
   - OBS2 的 214 s 與 222 s 也是整數秒。
5. 2 個長度的毫秒尾數相同（.065）。`mainContentInfo` 的長度比正片段短 55.288 s（影片）。
6. 位置：播放器在 28 s，還在第 1、2 段（50.3 s）裡面，所以 `mainContentInfo.playHeadInMilliseconds` 送 0，不送負數。「繼續觀看」的 `contentPlayCursorInSeconds` 也是 0。
7. `playables` 的數字：
   - `mediaLengthInSeconds`（2760）與 `contentMediaLengthInSeconds`（2550），是 `np/play/json` 2 個長度取整數秒。
   - `duration`（2605）是正片段取整數。
   - `canonicalMetadata.duration`（2580）和其他數字都對不上。

**[推論]**
- `mediaLength` 不是清單的合計，也不是 `duration`。網頁版用了 `duration` 減掉 1 個 56.211 s 的值。這個值的來源這次也沒有找到。
- 這個差每集不同：第 2 集 56.8 s，第 3 集 35.1 s，第 4 集 56.211 s。
- 數字欄位都對不上這個差。比對的範圍：`player-tabs`、`play-metadata/vod`、`playables` 的數字欄位與清單的標記。
- 有 1 個可能：這個值寫在字串欄位裡，或來自影片檔本身。腳本只比對數字欄位，沒有比對這 2 處。

## 3. 5 個常值（驗收 4）

| 欄位 | 值 |
|---|---|
| `context.user.keyspace` | `cid` |
| `context.source` | `Client_Device` |
| `context.cadence` | `Contract` |
| `context.bundleId` | `com.apple.tv` |
| `event.vodEvent.mainContentInfo.isDone` | `Not_Done` |

- OBS2 已確認這 5 個值在網頁的 JS 檔裡，是固定值。

## 4. license 與租約（驗收 6）

- 停止時送出 `fpsRequest`（200）。
- 租約 14:11 歸還。9339 在 14:12 用 `tools/cred_browser.py close 9339` 關閉。

## 5. 帳號的變化

- 外放特務組第 4 集的 `playCursorInSeconds` 是 28，`contentPlayCursorInSeconds` 是 0。這集排在「繼續觀看」的第 1 個。

## 6. 還沒確認的事

1. `mediaLength` 比 `duration` 短的值（第 4 集 56.211 s）從哪裡來。
