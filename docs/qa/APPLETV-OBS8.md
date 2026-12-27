# APPLETV-OBS8：網頁版播放的 key 與畫質（#1036 第 2 步之前）

- 依據：lead `lead-atv-obs8.md`（第 1～5 項）與 `lead-atv-diag2.md`（第 6、7 項）。
- 瀏覽器：9339（Apple TV，已登入）。qa 用 `tools/cred_browser.py open appletv --task APPLETV-OBS8 --play` 開啟，用完已關閉。
- 租約：lead 同意 1 次。qa 領 `--service appletv` 租約（到 06:17），用完已歸還。
- 片子：「禁谷」（`umc.cmc.26o403koqo2klixc0jtqy6tmc`）。電影頁整頁載入，不帶 `ctx_agid`。
- 播放：05:58:22 按電影頁的「播放」。播約 55 s，`currentTime` 到 53.0 s 時暫停，之後離開頁面。
- 記錄：用 CDP 的 Network。key id 只記 SHA-256 的前 8 個十六進位字元，算法和 `engine.rs` 的 `kid_hash` 相同（對 16 bytes 的 key id 算）。沒有記 challenge、license、cookie、token、header 的值，沒有截圖。

## 結果

| 項 | 結果 |
|---|---|
| 1. 電影頁 HTML 的 header | 15 個名稱，有 `cookie`。見第 1 節 |
| 2. 網頁版選的影片畫質 | `<video>` 的大小是 862×466，和 omniplay 相同。播放清單的屬性沒有記到，見第 2 節 |
| 3. 播放清單的 `EXT-X-KEY` | 2 份有加密的播放清單，各有 3 種 `KEYFORMAT`。Widevine 分別是 `faf3a7ee` 與 `25861513` |
| 4. `fpsRequest` | 2 次，各 1 把 key。`faf3a7ee` 與 `25861513`，狀態都是 0 |
| 5. `EXT-X-SESSION-KEY` | master 沒有 |
| 6. 音訊播放清單的語言、`GROUP-ID`、`CODECS` | 沒有記到，見第 2 節 |
| 7. 音訊播放清單的 Widevine key id | **[推論]** `25861513`，不是 `374708ff`。見第 3 節 |
| 另記：init segment 的 `tenc` | `374708ff`，和 omniplay 失敗的那把相同 |

## 1. 電影頁的請求

- `GET tv.apple.com/tw/movie/<slug>/umc.cmc.<id>`，沒有查詢參數，狀態 200。
- header 名稱：`accept`、`accept-encoding`、`accept-language`、`cookie`、`if-none-match`、`priority`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`、`sec-fetch-dest`、`sec-fetch-mode`、`sec-fetch-site`、`sec-fetch-user`、`upgrade-insecure-requests`、`user-agent`。

## 2. 畫質（第 2、6 項）

`<video>` 每 5 s 的大小：

| 播放後 | `currentTime` | 大小 |
|---|---|---|
| 5.1 s | 2.8 | 864×486 |
| 10.1 s | 7.9 | 864×486 |
| 15.1 s 到 55.2 s | 12.9 到 53.0 | 862×466 |

- 前 8 s 沒有加密，大小是 864×486。omniplay 的這段也是 864×486。
- 之後的正片是 862×466，和 omniplay 選的畫質大小相同。
- master 有 459 個 `EXT-X-STREAM-INF`，沒有 `EXT-X-SESSION-KEY`。
- 每個畫質行的屬性名稱：`AVERAGE-BANDWIDTH`、`BANDWIDTH`、`VIDEO-RANGE`、`CLOSED-CAPTIONS`、`CODECS`、`AUDIO`、`SUBTITLES`、`FRAME-RATE`、`HDCP-LEVEL`、`RESOLUTION`、`STABLE-VARIANT-ID`、`ALLOWED-CPC`、`PATHWAY-ID`。
- master 中和 omniplay 相同的畫質（862×466 `avc1.64001f,mp4a.40.2`，`BANDWIDTH=2640605`）有多行，`AUDIO` 不同。

**沒有記到的部分**：觀察程式比對網址時去掉了查詢參數。這個服務的播放清單網址只差在查詢參數，所以程式把 459 行都算成「已載入」。哪 1 行是網頁版選的畫質、哪 1 份是音訊播放清單，這次分不出來。所以第 2 項的 `BANDWIDTH` 與第 6 項（語言、`GROUP-ID`、`CODECS`）沒有記到。修正後的觀察程式已準備好，要再播 1 次才能補，需要 lead 同意 1 次租約。

## 3. key（第 3、4、7 項）

播放開始後載入 3 份媒體播放清單：

| 播放清單 | `EXT-X-KEY` | Widevine 的 key id | `EXT-X-MAP` |
|---|---|---|---|
| A | `com.apple.streamingkeydelivery`（`skd`）1 行、`com.microsoft.playready` 1 行、Widevine 1 行，都是 `SAMPLE-AES` | `faf3a7ee` | 11 個 |
| B | 同上 | `25861513` | 11 個 |
| C | 沒有 | — | 0 個（**[推論]** 字幕） |

`fpsRequest`（播放後 2.5 s 與 2.6 s）：

| 次 | `streaming-keys` | `uri` 的 PSSH | 回應的 `status` |
|---|---|---|---|
| 1 | 1 個（`id=1`） | Widevine，`faf3a7ee` | 0 |
| 2 | 1 個（`id=2`） | Widevine，`25861513` | 0 |

- 每個 key 的欄位名稱：`lease-action`、`id`、`challenge`、`uri`、`key-system`、`adamId`、`isExternal`、`svcId`。回應的欄位：`license`、`encrypted-license`、`renew-after`、`is-low-value`、`id`、`status`。
- 網頁版每份播放清單各送 1 次 license 請求，請求 1 把 key。omniplay 只送 1 次，用影片播放清單的 PSSH（`faf3a7ee`）。這次 omniplay 的 license 有 `faf3a7ee` 與 `25861513` 2 把（`docs/qa/DEF-ATV-KEY-DIAG.md`）。
- omniplay 的影片播放清單 PSSH 是 `faf3a7ee`（DIAG 的 `src_pssh_kid`）。**[推論]** A 是影片，B 是音訊。所以音訊播放清單的 Widevine key id 是 `25861513`，不是 `374708ff`（第 7 項）。

init segment：前 40 個小的 mp4 回應中，2 個有 `tenc`，2 個的預設 key id 都是 `374708ff`。這次沒有讀 moov 裡的 `pssh`，也沒有讀分段的 `seig`。

- 網頁版拿到的 key 只有 `faf3a7ee` 與 `25861513`，載入的 init segment 寫的是 `374708ff`，畫面照常播到 53 s。
- **[推論]** 分段實際用的 key 不是 `tenc` 的 `374708ff`，而是 license 裡的其中 1 把，例如分段 `seig` 指定的 key（lead 提出的 H6）。這需要 DIAG2 的 log 確認。

## 4. 「繼續觀看」

`uts/v3/shelves/uts.col.ChannelUpNext.tvs.sbd.4000`，播放前與播放後（停止後約 20 s）都是同樣的 3 項，位置與片長相同。「禁谷」沒有出現在清單中。
