# APPLETV-OBS1：Apple TV 網頁版觀察（不登入）

- 日期：2026-12-26
- 瀏覽器：lead 開的測試瀏覽器（全新設定檔，CDP 埠 9339），Chrome 156，Linux。沒有登入。
- 方法：
  - 用 CDP 記錄 Network 事件（頁面與 worker）。只記方法、主機、路徑形狀、查詢參數的名稱、header 的名稱、狀態碼、類型、大小。
  - 用 `Page.addScriptToEvaluateOnNewDocument` 包一層 `requestMediaKeySystemAccess` 與 `MediaKeySession.generateRequest`，只記參數，不改回傳值。
  - 在頁面裡重新讀播放器已載入的播放清單與初始化分段，只記標籤名稱、`METHOD`、`KEYFORMAT`、codec、解析度、box 名稱。
  - 不截圖。不記 cookie、token、網址的查詢值。路徑裡的片子 id 寫成 `<id>`。
- 依據：lead `appletv-plan.md` 階段 1、`appletv-obs1-peer.md`，pm `pm-qa-appletv-obs1.md`。

## 1. 首頁、詳細頁、預告片

| 頁面 | 結果 |
|---|---|
| 首頁 `/` | 開得了。標題「Try Apple TV for Free and Start Watching Now」，是試用與方案的介紹頁。按鈕有「Sign In」「Accept Free Trial」「Explore Plans」「Unmute Preview」 |
| 分類頁 `/us/room/<slug>/edt.item.<id>` | 開得了。例如「TV Shows on Apple TV」 |
| 節目頁 `/us/show/<slug>/umc.cmc.<id>` | 開得了（Slow Horses、Severance）。區塊有季、Trailers、Bonus Content、Related、Cast & Crew、How to Watch、About |
| 單集頁 `/us/episode/<slug>/umc.cmc.<id>` | 開得了（Severance 第 1 季第 1 集） |
| 預告片 `/us/clip/...` | 點了就在節目頁上開播放器，自動播放 |

- 沒有擋下 Linux 的畫面。
- 商店區域是 US（網址 `/us/`），頁尾有國家與地區的選單。

預告片的播放結果：

| 片子 | 播放時間 | 畫面 | 畫格（總數／丟掉） |
|---|---|---|---|
| Slow Horses「Crosshairs: Season 6」 | 36.4 s | 1920×960 | 878／3 |
| Severance「Teaser Trailer: Season 1」 | 41.2 s | 1918×802 | 993／0 |

## 2. 播放清單與加密訊號

- 類型：HLS。分段是 fMP4（`.m4s`，有 `EXT-X-MAP`，初始化分段是 `.mp4`）。
- 主機：
  - 主清單：`play-edge.itunes.apple.com/WebObjects/MZPlayLocal.woa/hls/subscription/playlist.m3u8`。
  - 未登入的首頁預覽也用 `play-edge-anon.itunes.apple.com/WebObjects/MZPlayLocal.woa/hls/anonymous/subscription/playlist.m3u8`。
  - 查詢參數的名稱：`cc`、`svcId`、`a`、`isExternal`、`brandId`、`id`、`l`、`aec`。預告片開播時另有 `webbrowser`、`vsgn`、`drmUsed`、`xapsub`。
  - 子清單與分段：`vod-ap-aoc.tv.apple.com`、`vod-fa-aoc.tv.apple.com`。
- 主清單的選項（Severance 預告片）：468 個 `EXT-X-STREAM-INF`。
  - 解析度從 556×232 到 3840×1606。`VIDEO-RANGE` 有 `SDR` 與 `PQ`。
  - codec：avc1（`64001f`、`640028` 等）、hvc1、dvh1（Dolby Vision），音訊有 `mp4a.40.2`、`mp4a.40.29`、`ac-3`、`ec-3`。
- 實際播出的是 1918×802（avc1）。L3 能選的只有 avc1 加 AAC（見第 3 節），所以上限是 avc1 的 1080p 級。
- 加密訊號：這次看的首頁預覽、2 部預告片都**沒有**加密訊號。
  - 主清單與子清單都沒有 `EXT-X-KEY` 與 `EXT-X-SESSION-KEY`。
  - 初始化分段沒有 `pssh`、`tenc`、`encv`、`sinf`。

## 3. EME

網頁開頁時依序試 4 種 key system（`video/mp4; codecs="avc1.42E01E"`，`initDataTypes` 是 `keyids`、`cenc`）：

| key system | 結果 |
|---|---|
| `com.microsoft.playready` | `NotSupportedError` |
| `com.widevine.alpha` | 可以 |
| `org.w3.clearkey` | 可以 |
| `com.apple.fps` | `NotSupportedError` |

開播放器時再用 `com.widevine.alpha` 逐一試 codec 組合，robustness 都是空字串（等於 L3）：

| 組合 | 結果 |
|---|---|
| avc1（`42E01E`、`64001f`、`640020`、`640028`）只有影片，或加 `mp4a.40.2`、`mp4a.40.29`、`mp4a.40.5` | 可以 |
| avc1 加 `ac-3` 或 `ec-3` | `NotSupportedError` |
| hvc1（`L123`、`H150`）、dvh1（`05.01`～`05.06`） | `NotSupportedError` |

- 有 1 次要求 `persistentState: required`、`distinctiveIdentifier: optional`，結果可以。
- 播放預告片時 `<video>` 掛了 MediaKeys，但沒有 `generateRequest` 的呼叫，也沒有 license 的請求。這和第 2 節「預告片沒有加密」相符。所以 license 請求的主機與路徑，這次沒有看到。
  - 參考資料說 Severance 的預告片「建立 `com.widevine.alpha`」。這次看到的是建立 MediaKeys，沒有看到加密的內容。
- worker：用 `Target.setAutoAttach` 接上 3 個 worker。播放清單與分段的請求都在頁面的 Network 事件裡，worker 沒有送請求。

## 4. 選片資料的 API

| 路徑 | 查詢參數的名稱 | 多出的 header 名稱 |
|---|---|---|
| `tv.apple.com/api/uts/v3/canvases/channels/tvs.sbd.4000`（首頁） | `caller`、`locale`、`pfm`、`sf`、`treatment`、`utscf`、`utsk`、`v` | `x-apple-ab`、`x-apple-abc` |
| `tv.apple.com/api/uts/v3/shows/umc.cmc.<id>` | `caller`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v` | 沒有 |
| `tv.apple.com/api/uts/v3/shows/umc.cmc.<id>/episodes` | 同上，加 `includeSeasonSummary` | 沒有 |
| `tv.apple.com/api/uts/v3/episodes/umc.cmc.<id>` | 同上 | 沒有 |
| `tv.apple.com/api/uts/v3/channels/tvs.sbd.4000` | 同上 | 沒有 |

- 其他 header 只有 `Referer`、`User-Agent`、`sec-ch-ua*`。沒有登入用的 header。
- 分類頁與節目頁的資料大部分是伺服器先算好的，頁面只另外要了集數。
- 統計：`xp.apple.com/report/2/xp_amp_tv_perf`（POST）與 `xp.apple.com/config/1/report/...`（GET）。

## 5. 不登入時看正片

- 單集頁沒有「播放」按鈕，只有「Sign In」與 2 個「Accept Free Trial」。
- 按「Accept Free Trial」後（沒有輸入任何資料），頁面送出：
  - `idmsa.apple.com/appleauth/auth/authorize/signin`（登入）
  - `speedysub.tv.apple.com/subscription/v1/web/status/tv`
  - `buy.tv.apple.com/account/web/info`：401
  - `amp-account.tv.apple.com/account/web/config`
- 也就是要先登入 Apple 帳號，再訂閱。
- 在節目頁按集數卡片，是開單集頁，不會開播。

## 結論

- Linux 的 Chrome 開得了 Apple TV 網頁版，預告片播得動。
- 網頁用 HLS（fMP4）。Linux 的 Chrome 只有 Widevine L3，能用的組合只有 avc1 加 AAC。PlayReady 與 FairPlay 不支援。
- 這次看到的預告片都沒有加密，所以沒有看到 license 請求。加密的正片、license 的協定與解析度上限，要在 APPLETV-OBS2（已登入）看。
