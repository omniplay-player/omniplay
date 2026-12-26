# YT-RESUME-OBS：YouTube 續播位置觀察

- 任務：YT-RESUME-OBS（決定 252，計畫見 lead 的 `yt-resume.md` 第 4 節）。
- 日期：2026-12-26，21:55～22:10。
- 環境：
  - 已登入：lead 開的測試瀏覽器 CDP 9337（無頭、`--mute-audio`）。
  - 未登入：新的暫時設定檔 CDP 9338（無頭、`--mute-audio`）。
  - omniplay：main 67202910 的 release build。
- 記錄規則：只記欄位名稱、數字與有或沒有。沒有截圖。沒有記 cookie、帳號名稱、頭像。

## 1. 結論

| 項目 | 結果 |
|---|---|
| omniplay 播 60 s 後，服務有沒有記下位置 | 有，但會延遲。播完約 1 分鐘時看不到。約 7 分鐘後，觀看紀錄頁與搜尋卡片有進度欄位，百分比 10（約 63 s／629.9 s） |
| 網頁版直接開網址（不帶 `t=`） | 從 0 開始（廣告後內容 t=0.05）。開的時間是播完後約 5 分鐘，服務還沒有可用的續播位置 |
| 進度欄位（新版卡片） | `lockupViewModel` 的 `thumbnailOverlayProgressBarViewModel.startPercent` 與 `watchEndpoint.startTimeSeconds` |
| 進度欄位（搜尋結果） | `videoRenderer` 的 `thumbnailOverlayResumePlaybackRenderer.percentDurationWatched`、`isWatched`、`watchEndpoint.startTimeSeconds` |
| 未登入 | 不續播。`localStorage` 沒有含影片 id 的鍵 |

注意：第 3 步的網頁版開啟也播了約 1.6 s。之後的 `startTimeSeconds=1` 是這次的位置，不是 omniplay 的位置。`startPercent=10` 大於網頁版播的 1.6 s，所以是 omniplay 那 60 s 的紀錄。

## 2. 第 1 步：omniplay 已登入播 60 s

- 影片：Sprite Fright（`_cMxraX_5RE`，629.9 s，公開）。事先確認搜尋卡片沒有進度欄位（沒看過）。
- 指令：已登入的 `yt-play _cMxraX_5RE 60`（不開廣告）。
- 結果：exit 0，1424 frames。
- 停止位置：約 59.9 s（log 的 `playback over` 在 ui t=59.886）。
- 送出的統計：playback 1 次，watchtime 4 次。
- 結束時間：約 22:03:49。帳號的觀看位置因此改變。

## 3. 第 2 步：首頁、搜尋、觀看紀錄頁的卡片

| 時間 | 頁面 | 結果 |
|---|---|---|
| 約 22:05 | 首頁 | 沒有這部影片的卡片 |
| 約 22:05 | 搜尋結果 | 有卡片，沒有進度欄位 |
| 約 22:05 | 觀看紀錄頁 | 沒有這部影片。其他有進度的卡片用下面的欄位 |
| 約 22:10（第 3 步之後） | 觀看紀錄頁 | 有卡片（`lockupViewModel`）。`startPercent=10`，`startTimeSeconds=1` |
| 約 22:10（第 3 步之後） | 搜尋結果 | 有卡片（`videoRenderer`）。`isWatched=true`，`percentDurationWatched=10`，`startTimeSeconds=1` |

觀看紀錄頁卡片（`lockupViewModel`）的欄位路徑：

- `contentImage.thumbnailViewModel.overlays[].thumbnailBottomOverlayViewModel.progressBar.thumbnailOverlayProgressBarViewModel.startPercent`
- `rendererContext.commandContext.onTap.innertubeCommand.watchEndpoint.startTimeSeconds`

搜尋結果卡片（`videoRenderer`）的欄位路徑：

- `thumbnailOverlays[].thumbnailOverlayResumePlaybackRenderer.percentDurationWatched`
- `isWatched`
- `navigationEndpoint.watchEndpoint.startTimeSeconds`
- `inlinePlaybackEndpoint.watchEndpoint.startTimeSeconds`

## 4. 第 3 步：直接開網址

- 網址：`/watch?v=_cMxraX_5RE`，不帶 `t=`。時間約 22:08。
- 先播 30 s 的片頭廣告（`.ad-showing`）。沒有跳過廣告。
- 廣告後的內容從 t=0.05 開始，0.5 s 後 t=0.55，1.5 s 後 t=1.58。之後暫停。
- 判定：從 0 開始，不是從 60 s 附近。
- `ytInitialPlayerResponse.playbackTracking` 的欄位名稱：`videostatsPlaybackUrl`、`videostatsDelayplayUrl`、`videostatsWatchtimeUrl`、`ptrackingUrl`、`qoeUrl`、`atrUrl`、`videostatsScheduledFlushWalltimeSeconds`、`videostatsDefaultFlushIntervalSeconds`。

## 5. 第 4 步：未登入

- 影片：Spring（`WhWc3b3KhnY`，公開），用 9338 的網頁版播。
- 播到約 41～46 s 時，`video` 的位置回到 t=0，長度變成沒有值。原因不明，沒有重做。
- 重新開同 1 部：從 0 開始（開後 3 s 時 t=1.97）。
- `localStorage` 的鍵：`yt-player-lv`（有命名空間字首）、`yt-player-caption-persistence`。
- `sessionStorage` 的鍵：`yt-player-autonavstate`。
- 沒有含影片 id 的鍵。判定：未登入不續播。

## 6. 給 sa 的觀察重點

- 卡片的進度有 2 種格式：`lockupViewModel` 用 `startPercent`，`videoRenderer` 用 `percentDurationWatched` 與 `isWatched`。2 種都帶 `watchEndpoint.startTimeSeconds`。
- 服務記下 omniplay 送的位置，但卡片上的進度要幾分鐘後才出現。
- `startTimeSeconds` 是最後一次的位置。本次網頁版的 1.6 s 蓋過了它，所以沒有看到 omniplay 的 60 s。要確認 `startTimeSeconds` 會不會是 60，要用另 1 部影片只用 omniplay 播，等 10 分鐘以上再看卡片。
