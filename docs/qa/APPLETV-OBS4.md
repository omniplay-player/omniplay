# qa：APPLETV-OBS4（R-APPLETV 第 11 節 T1～T4）

- 日期：2026-12-27
- 來源：決定 256，R-APPLETV 第 11 節。
- 環境：lead 開的 9339（`appletv-test` 設定檔，已登入，無頭，`--mute-audio`）。網址區域是 `/tw`。播放時有租約 `--service appletv`。
- 記錄的範圍：只記名稱、型別、長度、數量、是否相同、區域代碼、動作名稱與數字。沒有記 cookie、token、header、網址查詢參數、challenge、license 與 key 的值。沒有截圖。
- 觀察的值只在記憶體中比對。暫存紀錄寫檔前過濾。

## 0. 過程

| 次 | 做了什麼 | 結果 |
|---|---|---|
| 1 | T1、T4，不播放 | 完成。首頁會自動播放主打內容的預告，這不是正片 |
| 2 | T2、T3：領租約，從搜尋結果開劇的頁面 | 腳本找不到劇的連結（台灣的網址是中文），沒有按播放。租約已歸還 |
| 3 | 同上，修正後 | 9339 已關閉，連不上。沒有播放。租約已歸還 |
| 4 | 同上 | 完成。播 1 次，31.6 s。租約已歸還，已通知 lead「歸還 9339」 |

- 第 4 次播的是搜尋「slow horses」的第 1 部劇，按的按鈕是「繼續」。片名沒有記錄。

## 1. T1：登入與區域（不播放）

### 1.1 帳號的區域

- `GET amp-api.music.apple.com/v1/me/account`（查詢參數 `meta`）的回應有 `meta.subscription.storefront`，值是 `tw`。
- 目錄 API（`tv.apple.com/api/uts/v3/...`）的查詢參數 `sf` 是 `143470`。
- 主清單的查詢參數 `cc` 是 `TW`（OBS3）。

### 1.2 cookie 名稱

`Network.getCookies` 看到的 cookie（只記名稱、網域、剩下的天數與值的長度）：

| 名稱 | 網域 | 天數 | 長度 |
|---|---|---|---|
| `media-user-token` | `.tv.apple.com`、`.apps.apple.com` | 180 | 246 |
| `mut-refresh` | `.tv.apple.com`、`.apps.apple.com` | 90 | 1 |
| `pltvcid`、`pldfltcid` | `.tv.apple.com`、`.apps.apple.com` | 182 | 35 |
| `itua` | `.tv.apple.com`、`.apps.apple.com` | 365 | 2 |
| `itspod` | `.tv.apple.com`、`.apple.com` | 180、400 | 2 |
| `vrep` | `.apple.com` | 30 | 168 |
| `cmrc_shld_mk_ck` | `.apple.com` | 0 | 84 |
| `geo` | `.apple.com` | 工作階段 | 2 |

各請求實際帶的 cookie：

| 請求 | 帶的 cookie |
|---|---|
| `tv.apple.com/api/uts/v3/...`、`amp-account.tv.apple.com`、`buy.tv.apple.com` | `cmrc_shld_mk_ck`、`geo`、`itspod`、`itua`、`media-user-token`、`mut-refresh`、`pldfltcid`、`pltvcid`、`vrep` |
| 子清單 `hls/subscription/stream/playlist.m3u8` | `cmrc_shld_mk_ck`、`geo`、`itspod`、`vrep` |
| 主清單 `hls/subscription/playlist.m3u8` | 沒有 cookie |
| `fpsRequest`、`widevineCert` | 沒有 cookie |
| `amp-api.music.apple.com/v1/me/account` | 沒有 cookie |

- 主清單與 `fpsRequest` 不帶 cookie，用 header 的 2 種 token。

### 1.3 2 種 token

| header | 形式 | 來源 |
|---|---|---|
| `authorization` | `Bearer` 加 JWT，268 字元。header 欄位 `typ`、`alg`、`kid`，payload 欄位 `iss`、`iat`、`exp`、`root_https_origin`。有效期 70 天 | 網頁的 JS 檔 `tv.apple.com/assets/CommerceModalContainer~*.js` 裡有同樣的值 |
| `media-user-token`（主清單、`me/account`）、`x-apple-music-user-token`（`fpsRequest`） | 246 字元，不是 JWT | 等於 cookie `media-user-token` 的值 |

- 2 種 token 都不在 localStorage、sessionStorage 與 meta 標記。
- **[推論]** `authorization` 是網頁用戶端共用的 developer token，不是帳號的資料。

### 1.4 主清單網址的來源

- 目錄 API 的 `playables[].assets.hlsUrl` 是主清單的網址欄位。電影（`uts/v3/movies/<id>`）與「繼續觀看」（`uts/v3/shelves/uts.col.ChannelUpNext.tvs.sbd.4000`）的回應都有。
- 同一個 `assets` 還有：`wideVineCertificateUrl`、`fpsKeyServerUrl`、`fpsNonceServerUrl`、`fpsCertificateUrl`、`fpsKeyServerQueryParameters`（`adamId`、`svcId`、`isExternal`）、`assetAdamId`、`programId`、`requiresPlaybackId`。
- 這次播放的主清單和哪個 `hlsUrl` 是同 1 個，沒有比對成功。劇的頁面是整頁載入，回應沒有收到。**[未確認]**
- 主清單請求的查詢參數名稱：`cc`、`svcId`、`a`、`isExternal`、`t`、`brandId`、`id`、`l`、`aec`、`webbrowser`、`vsgn`、`drmUsed`、`xapsub`。
- 播放時還有 `uts/v3/contents/play-metadata/vod`（查詢參數有 `externalId`、`hlsAssetDuration`、`playablePassThrough`）與 `uts/v3/contents/<id>/player-tabs`。

## 2. T2：播放（1 部正片，31.6 s）

### 2.1 結果

- 播到 31.6 s，694 格，丟幀 0。
- 實際的影片大小：開始時 864×486，之後是 864×432。

### 2.2 `widevineCert`

- `GET play.itunes.apple.com/WebObjects/MZPlay.woa/wa/widevineCert`，HTTP 200，`application/octet-stream`。
- 回應內容 705 bytes，第 1 個位元組是 `0x0a`。不是 JSON，也不是 base64 文字。
- 網頁交給 `setServerCertificate` 的也是 705 bytes，第 1 個位元組 `0x0a`，和回應內容相同。
- 所以沒有外層格式，回應內容直接是 `SignedDrmCertificate`。R-APPLETV 記的 1510 bytes 不是內容的長度。這次傳輸的長度是 764 bytes。

### 2.3 `data:` 網址與 PSSH

- 主清單的 Widevine key 共 7 個（下表 k1～k7），都是 `data:` 網址。媒體類型是 `text/plain`，帶 `keyInfo` 參數，內容是 base64。
- 7 個的內容都是 56 bytes 的完整 `pssh` box：version 0，system id 是 Widevine（`edef8ba9-79d6-4ace-a3c8-27dcd51d21ed`）。
- 網頁交給 `generateRequest`（`cenc`）的 2 段資料都是 56 bytes，和 k3、k7 的 `data:` 內容相同。
- 所以 `data:` 的內容就是 PSSH，播放器不用自己組成。

### 2.4 每種解析度與音訊用的 key

| key | 影片 | `HDCP-LEVEL` |
|---|---|---|
| k3 | `avc1`、`hvc1`：508×254 到 864×432 | `NONE` |
| k1 | `avc1`、`hvc1`：1084×542、1356×678、1920×960 | `TYPE-0` |
| k2 | `hvc1`、`dvh1`：1084×542、1356×678、1920×960 | `TYPE-1` |
| k5 | `hvc1`、`dvh1`：508×254 到 864×432 | `TYPE-1` |
| k4 | `hvc1`：3840×1920 | `TYPE-1` |
| k6 | `dvh1`：3840×1920 | `TYPE-1` |
| k7 | 全部音訊群組（`audio-HE2-stereo-32`、`audio-HE-stereo-64`、`audio-stereo-128`、`audio-stereo-160`、`audio-ac3`、`audio-atmos`） | 無 |

- 這次的 license 只要了 k3（影片）與 k7（音訊）。實際大小最大 864 寬，和 k3 的範圍相同。

### 2.5 `EXT-X-STREAM-INF` 的屬性

- 459 個 `EXT-X-STREAM-INF` 都有 `HDCP-LEVEL` 與 `ALLOWED-CPC`。
- `HDCP-LEVEL`：`NONE` 99 個、`TYPE-0` 108 個、`TYPE-1` 252 個。
- 屬性名稱：`ALLOWED-CPC`、`AUDIO`、`AVERAGE-BANDWIDTH`、`BANDWIDTH`、`CLOSED-CAPTIONS`、`CODECS`、`FRAME-RATE`、`HDCP-LEVEL`、`PATHWAY-ID`、`RESOLUTION`、`STABLE-VARIANT-ID`、`SUBTITLES`、`VIDEO-RANGE`。
- 子清單請求的查詢參數名稱：`cc`、`g`、`cdn`、`t`、`mainAssetAdamId`、`a`、`p`、`st`、`keyInfo`。

### 2.6 license 的請求與回應

- `POST play-edge.itunes.apple.com/WebObjects/MZPlayLocal.woa/wa/fpsRequest`，每個 key 1 個請求，前面有 `OPTIONS`。
- header 名稱：`authorization`、`x-apple-music-user-token`、`x-apple-renewal`、`content-type` 與瀏覽器的一般 header。
- 請求的欄位：`streaming-request.version`、`streaming-request.streaming-keys[]` 的 `id`、`lease-action`、`challenge`（2848 字元）、`uri`（144～146 字元，等於該 key 的 `data:` 網址）、`key-system`（18 字元）、`adamId`（10 字元）、`svcId`（12 字元）、`isExternal`。
- 回應的欄位：`streaming-response.version`、`streaming-response.streaming-keys[]` 的 `id`、`status`、`license`（920、924 字元）、`encrypted-license`（false）、`renew-after`、`is-low-value`（false）。
- 2 個 key 的 `status` 都是 0，EME 有 2 次 `update`（688、691 bytes），2 個 key 都是 `usable`。

## 3. T3：釋放與續約（和 T2 同 1 次）

| 時間 | 請求 | `lease-action` | `x-apple-renewal` | 回應 |
|---|---|---|---|---|
| 開始 | key id 1（k3，影片） | `start` | `true` | `status=0`，`renew-after=10680` |
| 開始 | key id 2（k7，音訊） | `start` | `true` | `status=0`，`renew-after=10679` |
| 停止（`Esc` 後） | key id 3（k7，音訊） | `stop` | `true` | `status=0`，104 bytes，沒有 `license` |

- 停止的請求有完整的 `challenge`（2848 字元）。回應只有 `id`、`status`、`encrypted-license`。
- 停止時只送了 1 個 `stop`，`uri` 是音訊的 key。影片的 key 沒有送 `stop`。
- 停止時 EME 有 2 次 `close()`，key 狀態清空。
- 停止後的 `fpsRequest` 是釋放：`lease-action=stop`，`status=0`。OBS3 停止後那個 144 bytes 的回應也是這個請求。
- `x-apple-renewal` 在開始與停止都是 `true`。用途沒有確認。**[未確認]**
- `renew-after` 是 10679、10680。單位沒有確認。如果是秒，約 2.97 小時。**[未確認]**
- `key-system` 是 18 字元。**[推論]** 是 `com.widevine.alpha`。

## 4. T4：目錄（不播放）

| 用途 | 請求 | 查詢參數名稱 |
|---|---|---|
| 搜尋建議 | `GET tv.apple.com/api/uts/v3/search/hints` | `caller`、`locale`、`pfm`、`searchTerm`、`sf`、`utscf`、`v` |
| 搜尋首頁 | `GET .../uts/v3/search/landing` | `caller`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v` |
| 搜尋 | `GET .../uts/v3/search` | 上面的名稱加 `searchTerm`、`topResultsOnly` |
| 電影 | `GET .../uts/v3/movies/umc.cmc.<id>` | `caller`、`ctx_agid`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v` |
| 劇 | `GET .../uts/v3/shows/umc.cmc.<id>`、`.../episodes` | `caller`、`locale`、`pfm`、`sf`、`ts`、`utscf`、`utsk`、`v`（集另有 `includeSeasonSummary`） |
| 繼續觀看 | `GET .../uts/v3/shelves/uts.col.ChannelUpNext.tvs.sbd.4000` | `caller`、`ctx_brand`、`ctx_cvs`、`ctx_shelf`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v` |
| 設定檔 | `GET amp-account.tv.apple.com/account/v1/simpleProfile/info` | 無 |

- 整頁載入時沒有目錄 API 的請求。在頁面內操作（輸入搜尋、按連結）時才有。
- 搜尋的回應：`data.canvas.shelves[]`（`displayType=cardLockup`），項目有 `id`、`title`、`type`（`Show` 等）、`playbackModes`、`releaseDate`。
- 繼續觀看的回應：`data.shelf`（`displayType=upNextLockup`），項目有 `playable`。觀看進度是 `playable.playEvent.contentPlayCursorInSeconds`，總長是 `playable.playEvent.contentMediaLengthInSeconds`，看完是 `playable.playEvent.isDone`。
- 字幕：主清單有 285 個 `TYPE=SUBTITLES`，40 種語言，33 個是強制字幕。字幕子清單的格式沒有取得（讀取失敗）。**[未確認]**
- 設定檔：回應的最上層欄位是 `profiles` 與 `sponsor`。下層欄位沒有讀到。頁面上沒有設定檔切換的按鈕或選單（找到 0 個）。**[未確認]**

## 5. 還沒確認的事

1. 主清單與 `hlsUrl` 是否同 1 個（1.4）。
2. `x-apple-renewal` 的用途與 `renew-after` 的單位（第 3 節）。
3. 影片的 key 停止時沒有 `stop`，伺服器是否用音訊的 `stop` 一起釋放（第 3 節）。
4. 字幕子清單的格式（第 4 節）。
5. 設定檔的切換（第 4 節）。
