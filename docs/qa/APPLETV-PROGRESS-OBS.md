# qa：APPLETV-PROGRESS-OBS 與 APPLETV-OBS5

- 日期：2026-12-27
- 來源：queue-local 第 257 列，lead `lead-atv-003-030.md`、`lead-obs5-ask.md`、`lead-progress-replay.md`。
- 環境：lead 開的 9339（`appletv-test` 設定檔，已登入，無頭，`--mute-audio`）。網址區域是 `/tw`。租約照 autoflow 第 6.1 節自己領 `--service appletv`。
- 記錄的範圍：只記名稱、欄位路徑、型別、長度、數量、是否相同，以及數字欄位的值（位置與長度的毫秒數）。字串欄位不記值。沒有記 cookie、token、header 的值與網址查詢參數的值。沒有截圖。
- 9339 用完已通知 lead「歸還 9339」。

## 0. 過程

| 次 | 做了什麼 | 結果 |
|---|---|---|
| 1 | 讀「繼續觀看」，搜尋「slow horses」，開第 1 部劇，按 1 集。播約 100 s，中間暫停 15 s、恢復、往後跳 60 s，再按 `Esc` 停止。之後讀「繼續觀看」 | 完成。`np/play/json` 的內文沒有記到，主清單的來源比對錯了請求 |
| 2 | lead 決定再播 1 次，同 1 集，同樣的步驟。停止後立刻讀 1 次「繼續觀看」，60 s 後再讀 1 次 | 完成 |

- 2 次都播同 1 集。帳號的觀看位置改了 2 次（見第 1.4 節）。
- 在劇的頁面按集時，網址不變，直接在劇的頁面開始播放。

## 1. APPLETV-PROGRESS-OBS：觀看狀態的請求

### 1.1 時機（第 2 次，從按集開始算）

| 時間（s） | 請求 | 狀態 |
|---|---|---|
| 0.8 | 主清單 `hls/subscription/playlist.m3u8` | 200 |
| 2.3 | `GET tv.apple.com/api/uts/v3/contents/umc.cmc.<id>/player-tabs` | 200 |
| 4.7 | `fpsRequest` 2 個（`lease-action=start`） | 200 |
| 60.9～76.2 | 暫停 15 s，再恢復 | 沒有請求 |
| 86.5 | 往後跳 60 s | 沒有請求 |
| 101.7 | 按 `Esc` 停止：`GET .../uts/v3/contents/play-metadata/vod`、`fpsRequest`（`lease-action=stop`） | 200 |
| 101.9 | `POST tv.apple.com/api/np/play/json` | 204 |

- 第 1 次的時機相同：`np/play/json` 只在停止時送 1 次，播放中、暫停、恢復、跳轉時都沒有送。
- 播放約 100 s，沒有定時送的觀看狀態請求。

### 1.2 `play-metadata/vod`

- 停止時送，在 `np/play/json` 之前。
- 查詢參數名稱：`brandId`、`caller`、`externalId`、`hlsAssetDuration`、`locale`、`pfm`、`playablePassThrough`、`sf`、`utscf`、`v`。
- 回應的欄位：`data.canonicalId`（字串 32）、`data.nowPlayingPassThrough`（字串 384）、`data.type`（字串）。

### 1.3 `np/play/json`

- `POST`，`Fetch`，內文是 JSON，925 bytes。回應 204，沒有內文。
- header 名稱：`authorization`、`media-user-token`、`content-type`、`referer`、`user-agent`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`。沒有 `x-apple-music-user-token`。

| 欄位 | 型別 | 第 2 次的值或長度 |
|---|---|---|
| `context.user.id` | 字串 | 35 |
| `context.user.keyspace` | 字串 | 3 |
| `context.userAgent` | 字串 | 109 |
| `context.appleStoreFront` | 數字 | 143470（和目錄的 `sf` 相同） |
| `context.source` | 字串 | 13 |
| `context.cadence` | 字串 | 8 |
| `context.bundleId` | 字串 | 12 |
| `context.millisecondsSinceEvent` | 數字 | 0 |
| `event.vodEvent.playHeadInMilliseconds` | 數字 | 334000 |
| `event.vodEvent.mediaLengthInMilliseconds` | 數字 | 3363174 |
| `event.vodEvent.mainContentInfo.isDone` | 字串 | 8 |
| `event.vodEvent.mainContentInfo.playHeadInMilliseconds` | 數字 | 326000 |
| `event.vodEvent.mainContentInfo.lengthInMilliseconds` | 數字 | 3171174 |
| `event.vodEvent.mainContentInfo.passThrough` | 字串 | 384 |

- `event.vodEvent.playHeadInMilliseconds` 是播放器的位置。停止時播放器的位置是 333.9 s。
- `mainContentInfo.passThrough` 和 `play-metadata/vod` 回應的 `nowPlayingPassThrough` 長度相同（384）。值是否相同沒有比對（腳本比對時，`play-metadata/vod` 的回應還沒讀）。**[未確認]**
- `mediaLengthInMilliseconds`（3363 s）比 `mainContentInfo.lengthInMilliseconds`（3171 s）長 192 s。**[推論]** 媒體裡有正片以外的部分，例如片頭或片尾。

### 1.4 「繼續觀看」的位置

讀的是 `uts/v3/shelves/uts.col.ChannelUpNext.tvs.sbd.4000`，這集都在第 1 個。

| 時間 | `contentPlayCursorInSeconds` | 播放器的停止位置 | `contentMediaLengthInSeconds` |
|---|---|---|---|
| 第 1 次之前 | 0 | — | 3171 |
| 第 1 次停止後約 43 s | 151 | 193.8 s | 3170 |
| 第 2 次停止後約 28 s | 326 | 333.9 s | 3171 |
| 第 2 次停止後約 111 s | 326 | 333.9 s | 3171 |

- 第 2 次的 `contentPlayCursorInSeconds`（326）等於 `np/play/json` 的 `mainContentInfo.playHeadInMilliseconds`（326000）。停止後讀 2 次，值相同，沒有延遲。
- 播放器的位置和這個值相差：第 1 次 42.8 s，第 2 次 7.9 s。差的大小不固定。
- **[推論]** 「繼續觀看」記的是正片的位置（`mainContentInfo`），不是播放器在媒體裡的位置。2 者之間有正片以外的部分，所以差的大小依位置而定。REQ-ATV-030 的 10 s 要比較正片的位置，或改用 `np/play/json` 送出的 `mainContentInfo.playHeadInMilliseconds`。由 lead 與 sa 決定。

## 2. APPLETV-OBS5

### 2.1 集的主清單來源（第 1 點）

- 按集之後，第 1 個主清單請求在 0.8 s 送出。按集到主清單之間，頁面沒有送目錄請求。按集之後只有 `contents/umc.cmc.<id>/player-tabs`（2.3 s）。
- 和這個主清單的 `id` 相同的 `hlsUrl` 在這些回應裡：

| 回應 | 欄位 | 時間 |
|---|---|---|
| `uts/v3/shelves/uts.col.ChannelUpNext.tvs.sbd.4000` | `data.shelf.items[].playable.assets.hlsUrl` | 播放前讀「繼續觀看」時 |
| `uts/v3/shows/umc.cmc.<id>` | `data.playables.<playable id>.assets.hlsUrl` | 停止後回到劇的頁面時 |
| `uts/v3/shows/umc.cmc.<id>/episodes` | `data.playables.<playable id>.assets.hlsUrl` | 停止後回到劇的頁面時 |

- `<playable id>` 的形式是 `tvs.sbd.4000:<代碼>:<短 id>`。
- 第 1 次進入劇的頁面是整頁載入，那時頁面的 HTML 有沒有這個 `hlsUrl`，腳本沒有檢查。**[推論]** 按集時用的是劇的頁面已經載入的 `shows/<id>` 或 `shows/<id>/episodes` 資料，所以不送新的請求。
- 網址是集的 `/episode/.../umc.cmc.<id>` 的情況沒有遇到：按集不換網址。

### 2.2 `sf` 的來源（第 2 點）

第 1 次的 10 個目錄請求（`tv.apple.com/api/uts/v3/...` 的 `GET`）都有 `sf`，值都相同，6 個字元。第 1 個是 `shelves/uts.col.ChannelUpNext...`。

同樣的值出現的位置（依載入順序）：

1. 首頁的 HTML（`GET tv.apple.com/tw`），形式是 JSON 的 `"sf":"<值>"`。
2. JS 檔 `assets/main~*.js` 與 `assets/mediakit~*.js`，只找到同樣的數字。
3. `buy.tv.apple.com/account/web/info` 與 `amp-account.tv.apple.com/account/v3/data` 的回應，只找到同樣的數字。

- `np/play/json` 的 `context.appleStoreFront` 也是同樣的數字。

### 2.3 目錄的共同參數（第 3 點）

| 參數 | 有的請求 | 不同的值 | 長度 | 出現的位置 |
|---|---|---|---|---|
| `caller` | 10／10 | 1 | 3 | 首頁 HTML（JSON）、`main~*.js`（JS 物件）、`uts/v3/configurations` 的回應（JSON） |
| `pfm` | 10／10 | 1 | 3 | 同上 |
| `v` | 10／10 | 1 | 3 | 同上 |
| `utscf` | 10／10 | 1 | 36 | 首頁 HTML（JSON）、`uts/v3/configurations` 的回應（JSON）。JS 檔沒有 |
| `utsk` | 7／10 | 2 | 38、38 | 首頁 HTML（JSON）、劇的頁面的 HTML（JSON）。JS 檔與 `configurations` 沒有 |
| `locale` | 10／10 | 1 | 7 | 首頁 HTML（JSON）、`CommerceModalContainer~*.js`、主清單的網址 |

- `uts/v3/configurations` 是 `POST`，在停止時送出。
- `utsk` 有 2 個值。`player-tabs` 與 `play-metadata/vod` 都沒有 `utsk`。
- 這次沒有讀 HTML 內 JSON 的位置名稱。**[未確認]**

### 2.4 帳號的區域沒有某部片（第 4 點）

- 沒有觀察。2 次的目錄請求都沒有 4xx 或 5xx。

## 3. 還沒確認的事

1. `mainContentInfo.passThrough` 和 `play-metadata/vod` 的 `nowPlayingPassThrough` 值是否相同（1.3）。
2. 播放器的位置和正片的位置怎麼換算（1.4）。
3. 整頁載入劇的頁面時，HTML 有沒有集的 `hlsUrl`（2.1）。
4. 首頁 HTML 內 JSON 的位置（2.2、2.3）。
