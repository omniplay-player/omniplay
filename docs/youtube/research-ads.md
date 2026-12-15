# YouTube 免費帳號的廣告研究（Y-ADS）

本文件回答 issue #199 的 6 個問題。範圍來自 lead 決定 72 補充的 L5 暫定 A，與決定 82。需求是 REQ-YT-022：免費帳號的廣告照原樣播放，照服務的要求回報。

- 第 1 節：伺服器插入（SSAP）的廣告怎麼送來，`CUEPOINT_LIST` 各事件的意思。
- 第 2 節：用戶端插入的廣告怎麼取得影音。
- 第 3 節：SABR 請求要回報的廣告欄位（欄位 24 等）。
- 第 4 節：5 種回報請求的時機、參數來源與 header。
- 第 5 節：略過按鈕。
- 第 6 節：結論。第 7 節是結論表。
- 第 8 節列出要 lead 決定的事項。第 9 節列出要使用者用免費帳號實測的項目。

研究方式：只讀公開的原始碼、前研究的文件與 qa 的實測紀錄。另外下載 1 個網頁播放器的 `base.js` 閱讀（0.1 節 BJS2）。沒有送請求到 YouTube 的 API，沒有登入，沒有播放影片。本文件沒有 cookie、token 或金鑰的實際值。

每一項分成 4 段：結論、怎麼查、查到什麼、不確定的部分。格式照 `docs/multiservice/research-template.md`。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 | 授權 |
|---|---|---|---|
| GV | googlevideo，https://github.com/LuanRT/googlevideo | commit `407a418cf23d2a17fb82d32ca3b04a8bc0521bb0`（同 `docs/youtube/research.md` 0.1 節） | MIT |
| YDS | yt-dlp 的 SABR 開發分支，https://github.com/coletdjnz/yt-dlp-dev 分支 `feat/youtube/sabr` | commit `886098f1a983c3224469f9a56cfb92d7cb4fab99`（同 `research-free.md` 0.1 節） | Unlicense |
| YJ | YouTube.js，https://github.com/LuanRT/YouTube.js | commit `0868d70cb47d48029cdffa6bc3e2b314c8601676` | MIT |
| FT | FreeTube，https://github.com/FreeTubeApp/FreeTube | commit `cab2dd482ae41c805ac4772b300f483910ee1f66` | AGPL-3.0-or-later |
| BJS2 | 網頁播放器 `base.js`，播放器版本 `6a2b8527`。網址 `https://www.youtube.com/s/player/6a2b8527/player_es6.vflset/en_US/base.js`。版本號取自公開的 `https://www.youtube.com/iframe_api` | 下載時間 2026-12-15T11:41:58Z，2790399 bytes，10009 行，SHA-256 `999860ea4b2ddec04617d25f23fa7cafb3e3361ef9ca5874cc61682dd69877aa` | 服務的程式 |
| YSABR | 本專案的 Y-SABR，PR #191 | commit `20ef18d`（分支 `Y-SABR`，還沒合併） | 本專案 |
| QA | `docs/qa/R-youtube-free.md` 的「帳號實測」，使用者的免費帳號在 Chrome 實測 | commit `87335f6` | 本專案 |
| RF | `docs/youtube/research-free.md` 第 4 節 | 本分支的基底 `7ccd015` | 本專案 |

- BJS2 是混淆過的程式。本研究用 `rg` 找欄位名稱，再讀附近的程式。引用寫 `BJS2:<行號>`。函式名稱是混淆後的名稱，例如 `Cdb`，下一版會改變。
- 下載 BJS2 的請求只有 2 個：`iframe_api` 與 `base.js`。2 個都是公開的 JavaScript 檔，不帶 cookie。
- RF 引用的 `base.js`（播放器 `c271e571`）取得日期不明。本文件改用較新的 BJS2。
- 路徑簡寫：`gvp/` 是 GV 的 `protos/video_streaming/`。`sabr/` 是 YDS 的 `yt_dlp/extractor/youtube/_streaming/sabr/`。

### 0.2 參考實作的做法與本專案的界線

決定 71 第 5 點與 REQ-YT-022：不跳過、不封鎖、不縮短任何廣告，照服務的要求回報。參考實作都不播放廣告。下表的做法都和這條界線衝突。

| 參考實作 | 做法 | 為什麼衝突 | 處理 |
|---|---|---|---|
| GV | 每個 cue point 都回報 `state` 11（`RATECONTROL_CLIENT`），`ad_cpns` 空的，不送 `player/ad_break`（GV `src/core/SabrStream.ts:740-746`） | BJS2 在「cue point 沒有交給廣告模組」時才寫 11（3.2 節）。等於告訴伺服器「用戶端不要這個廣告時段」 | **[記錄，不採用]** |
| YDS | 只回報 `cuepoint_id` 與固定值 11。註解寫「不知道意思，但 11 可以接受，而且是必要的」（`sabr/processor.py:830-833`） | 同上 | **[記錄，不採用]** |
| GV、YDS | 遇到 `MediaHeader.video_id` 和正片不同的分段，GV 略過（`src/core/SabrStream.ts:661-664`），YDS 回錯誤（`sabr/processor.py:333-337`） | 如果伺服器在同一個 SABR 連線送廣告的分段，略過就是跳過廣告（2.3 節） | **[記錄，不採用]** |
| YD、YDS | 只等待片頭廣告的長度，不播放。可略過的廣告只等到可略過時間（YDS `yt_dlp/extractor/youtube/_video.py:4200-4237`） | 等於跳過廣告，也縮短可略過的廣告 | **[記錄，不採用]**（RF 4.2 節已記錄） |
| YDS | `adPlaybackContext.pyv` 要求伺服器不給廣告（YDS `_video.py:2804-2807`） | 等於封鎖廣告 | **[記錄，不採用]** |
| GV 範例 | Onesie 請求設 `enableAdPlacementsPreroll: false`（GV `examples/onesie-request/main.ts:134`） | 要求不給片頭廣告 | **[記錄，不採用]** |

### 0.3 標記

- **[不確定]**：原始碼或文件沒有直接證明。第 9 節有對應的實測項目（T 編號）。
- **[記錄，不採用]**：參考實作的做法違反界線。本文件只記錄事實，不列成給 lead 的選項。

---

## 1. 伺服器插入（SSAP）的廣告怎麼送來

**結論：SSAP 的廣告分段和正片在同一個 SABR 時間軸與分段編號中。播放器用 3 個訊號判斷目前在播廣告：`CUEPOINT_LIST` 的時間範圍、分段 emsg 的 `Stitched-Video-*` 欄位、`player` 回應的 `daiConfig`。** QA 的 5 部影片都是用戶端插入，`daiType` 都是空的（QA 第 64 行）。所以台灣網頁版目前看不到 SSAP，第 1 版可以先不做 SSAP 的完整流程。**[不確定]**（T1）

### 1.1 怎麼查

讀 GV 的 `CUEPOINT_LIST` 處理與 protobuf 定義。讀 YSABR 的 `AdCuepoint`。在 BJS2 找 `daiConfig`、`Stitched-Video`、`CUEPOINT_EVENT_`、`clsdai`（SSAP 狀態的 log 標籤）。

### 1.2 查到什麼

`player` 回應的訊號：

| 欄位 | 意思 | 來源 |
|---|---|---|
| `playerConfig.daiConfig.enableDai` | 這部影片有動態插入廣告 | BJS2:3864、BJS2:7811-7812 |
| `playerConfig.daiConfig.enableServerStitchedDai` | 插入在伺服器端（SSAP） | BJS2:3864、BJS2:6294 |
| `playerConfig.daiConfig.daiType` 是 `DAI_TYPE_SS_DISABLED` | 伺服器插入停用 | BJS2:3864 |
| `playerConfig.daiConfig.ssaEnabledPlayback` | 和上面 2 項一起決定 SSAP 的播放方式 | BJS2:7813 |

分段的訊號（emsg 中繼資料）：

| 欄位 | 意思 | 來源 |
|---|---|---|
| `Stitched-Video-Id`、`Stitched-Video-Duration-Us`、`Stitched-Video-Start-Frame-Index` | 這段時間是插入的影片（廣告） | BJS2:7607-7608，GV `src/utils/EmsgSegmentMetadata.ts:169-178` |
| `Stitched-Video-Cpn` | 每則廣告的 CPN，逗號分隔，最後 1 項是空的 | BJS2:7607，GV `EmsgSegmentMetadata.ts:163-166` |
| `Is-Ad-Break-Finished` | 廣告時段結束 | BJS2:7608 |

- BJS2 在廣告版面開始時檢查廣告的 CPN。沒有 CPN 時寫錯誤「Expected ad CPN in SSDAI macro data」（BJS2:7490、7492）。這個 CPN 用在回報網址的 `AD_CPN` 巨集（4.2 節）。
- 播放器靠 cue range 判斷廣告開始與結束。進入 cue range 時送 `impression` 等回報（BJS2:7492）。

`CUEPOINT_LIST` 的事件：

| 號碼 | GV 名稱 | BJS2 名稱 | BJS2 的處理 | 播放器要做的事 |
|---|---|---|---|---|
| 1 | START | `start` | 建立廣告時段的 cue range（BJS2:6386）。第 1 次收到時交給廣告模組（BJS2:8261-8263） | 照分段編號播放插入的分段。到時間範圍時送廣告開始的回報 |
| 2 | CONTINUE | `continue` | 同 START。表示時段還在進行 | 同 START，不重複送開始的回報 |
| 3 | STOP | `stop` | 同 START，標記時段結束。前 1 個是 `predictStart` 而且沒有 START 時，記錄錯誤 `ssdai.missingstartcueevent`（BJS2:8090） | 時段結束後回到正片。這個 cue point 不再回報 |
| 4 | INSERTION | 沒有對應 | BJS2 的對照表沒有 4，當成 `unknown`（BJS2:4730） | 只記 log，不處理 |
| 5 | PREDICT_START | `predictStart` | 預告時段即將開始。BJS2 交給廣告模組，提早取廣告設定（BJS2:6004、8092） | 和 PREFETCH 相同，先送 `player/ad_break` |
| 6 | PREFETCH | `prefetch` | 廣告模組用 `adPlacements` 的 `getAdBreakUrl` 送 `player/ad_break`，取 `ads_config`（BJS2:7526，GV `gvp/cuepoint.proto:12`）。不建立 cue range（BJS2:6386） | 送 `player/ad_break`，把結果寫進欄位 24（第 3 節） |

- 號碼與名稱的對照在 BJS2:4730-4731，名稱轉成字串在 BJS2:6390。
- 同一個 cue point 的影片軌與音訊軌各收到 1 個 `CUEPOINT_LIST`，`identifier` 相同（YDS `sabr/processor.py:799-803`）。BJS2 用 `identifier;tile_context` 當作鍵（BJS2:4734）。
- 時間的算法（BJS2:4735）：開始秒數 = `start_ticks / timescale - playhead_time_sec`。`timescale` 沒有值或是 0 時用 1。長度用 `total_duration_sec`。

和 YSABR 的差異：

- YSABR 的 `AdCuepoint` 已經照順序交出每個 cue point，STOP 也交出（`src/youtube_sabr.rs:650-660`、`799-830`）。
- YSABR 照 GV，`timescale` 沒有值時用 1000。BJS2 用 1。YSABR 用 `floor` 與 `round`，BJS2 沒有取整（3.3 節）。

### 1.3 不確定的部分

- 台灣的網頁版會不會出現 SSAP。QA 的 5 部都不是 SSAP（T1）。**[不確定]**
- SSAP 的廣告分段用不用和正片不同的 `itag`（T1）。**[不確定]**
- `STITCHED_REGIONS_OF_INTEREST`（70）與 `STITCHED_SEGMENTS_METADATA_LIST`（71）沒有 protobuf 定義（RF 4.4 節）。**[不確定]**

---

## 2. 用戶端插入的廣告

**結論：要實測。** 廣告的位置與回報網址在 `player` 回應的 `adPlacements` 與 `adSlots`。片中廣告另外送 `player/ad_break` 取得。廣告影音的取得方式在開源程式與 BJS2 都沒有直接證據。有 3 種可能，要用 T2 判斷（2.3 節）。

### 2.1 怎麼查

讀 BJS2 的廣告版面與 `player/ad_break` 程式。讀 QA 的 T5、T6。讀 YDS 讀取片頭廣告的程式。

### 2.2 查到什麼

| 項目 | 事實 | 來源 |
|---|---|---|
| 片頭（舊格式） | `adPlacements[].adPlacementRenderer`，`kind` 是 `AD_PLACEMENT_KIND_START`，內容是 `instreamVideoAdRenderer` | BJS2:3039，YDS `_video.py:4207-4209` |
| 片頭（新格式） | `adSlots[].adSlotRenderer`，`triggerEvent` 是 `SLOT_TRIGGER_EVENT_BEFORE_CONTENT`，內容在 `playerBytesAdLayoutRenderer.renderingContent`。多則廣告在 `playerBytesSequentialLayoutRenderer.sequentialLayouts` | YDS `_video.py:4210-4216`，多則的路徑在 `:4214` |
| 廣告的必要欄位 | `instreamVideoAdRenderer` 要有 `playerVars`、`pings`、`externalVideoId` | BJS2:2749 |
| 廣告的影片 ID 與長度 | `playerVars` 是網址編碼字串。影片 ID 是 `video_id`，沒有時用 `externalVideoId`。長度是 `length_seconds` | BJS2:2828-2829 |
| 回報網址 | `pings` 內有 30 種以上的清單，例如 `impressionPings`、`startPings`、`progressPings`（4.1 節） | BJS2:2525-2526、2829 |
| 片中廣告 | `adPlacements` 的 `kind` 是 `AD_PLACEMENT_KIND_MILLISECONDS`，時間在 `adTimeOffset.offsetStartMilliseconds`，內容是 `adBreakServiceRenderer.getAdBreakUrl` | BJS2:5541、BJS2:2961、2979 |
| 片中廣告的取得 | 到時間前，送 `POST /youtubei/v1/player/ad_break`。網址的巨集（例如 `AD_BLOCK`、`CPN`、`MIDROLL_POS_MS`）由播放器填入 | BJS2:6257-6259 |
| `ad_break` 的內文 | `adBlock`、`breakIndex`、`breakPositionMs`、`clientPlaybackNonce`、`context`、`adSignalsInfoString`、`overridePlaybackContext`（`signatureTimestamp`、播放器大小、`vis`）、`cuepointId`、`videoId` | BJS2:3020-3023 |
| `ad_break` 的回應 | `adSlots`、`playerAds`、`ssdaiAdsConfig`、`cacheContexts`。`adThrottled` 是 true 時沒有廣告 | BJS2:6379 |
| 播放的方式 | 廣告用另一個播放器（`playerType` 2）。BJS2 用 `playerVars` 載入，加 `autoplay=1`。多則時加 `slot_pos` | BJS2:2786、2844 |
| 預先載入 | BJS2 有 `preloadVideoByPlayerVars(playerVars, 2, 300)`，在廣告前先載入廣告影片 | BJS2:2769、7449 |
| `isAdPlayback` | 廣告的 `next` 請求內文加 `isAdPlayback: true` | BJS2:5165 |
| `playerAds` | `playerLegacyDesktopWatchAdsRenderer.playerAdParams` 有 `autoplay`、`encodedAdSafetyReason`、`showContentThumbnail` 等顯示設定 | BJS2:3862、7775 |

QA 的實測（Chrome，免費帳號）：

- 5 部影片都有 `adPlacements`。第 3、5 部另外有 `adSlots`（QA 第 64、84-92 行）。
- 第 1、2、4 部有 `START` 的 `adPlacements`，但沒有出現片頭廣告（QA 第 93 行）。所以 `adPlacements` 只是候選，不一定播放。
- 第 3 部的片頭廣告期間沒有 `POST /youtubei/v1/player`（QA 第 116 行）。廣告結束後有 1 次 `POST /youtubei/v1/player/ad_break`。

### 2.3 廣告影音的 3 種可能

| 編號 | 方式 | 支持的事實 | 反對的事實 |
|---|---|---|---|
| A | 播放器為廣告影片送 `player` 請求，再用這個回應的 `serverAbrStreamingUrl` 另開 SABR | BJS2 的廣告播放器用 `playerVars` 載入一般的影片資料（BJS2:2844），`player` 請求的程式和正片共用（BJS2:4058） | QA 在廣告期間沒有看到 `player` 請求。可能是預先載入（BJS2:2769）早於記錄的時間 |
| B | 正片的 SABR 連線送出廣告的分段，`MediaHeader.video_id` 是廣告的影片 ID | QA 推定廣告影音走同一個 SABR 連線（QA 第 118 行）。`MediaHeader` 與 `FormatInitializationMetadata` 有 `video_id`（GV `gvp/media_header.proto:9`、`gvp/format_initialization_metadata.proto:7`）。BJS2 解析分段資訊時也讀 `videoId` 與 `clipId`（BJS2:3188-3190） | 沒有解析 UMP 內容，沒有直接證據 |
| C | Onesie：`player` 請求包在 `POST /videoplayback` 內，回應同時有播放回應與分段 | QA 的記錄只看路徑，Onesie 看起來和 SABR 一樣是 `POST /videoplayback`。BJS2 有 Onesie 的設定，例如 `html5_onesie_preload_use_content_owner` | GV 的 Onesie 範例用電視類用戶端的 API 金鑰（GV `examples/onesie-request/main.ts:120`），不一定是網頁的做法 |

- 3 種方式都不違反界線。本專案照網頁用戶端實際的方式做。
- 如果是 B，YSABR 不可以略過 `video_id` 不同的分段。現在的 YSABR 只解析，不判斷 `video_id`，所以不會略過。接到播放器時要照 `video_id` 分到廣告或正片。
- 如果是 A 或 C，廣告影片的 SABR 與 PO token 要另外處理。網頁的 PO token 綁定影片 ID（`docs/youtube/research.md` 1.2 節）。所以每則廣告可能要另外產生 PO token。**[不確定]**（T2）

### 2.4 不確定的部分

- 廣告影音用 A、B、C 哪一種（T2）。**[不確定]**
- `adPlacements` 有 `START` 卻沒有播放片頭廣告的條件（T3）。**[不確定]**
- 廣告影片要不要自己的 PO token（T2）。**[不確定]**

---

## 3. SABR 請求要回報的欄位

**結論：有 2 個欄位。欄位 24 `ssap_playback_infos` 是清單，欄位 21 `server_stitched_dai_info` 是單筆，BJS2 依設定擇一送出。** 內容是每個 cue point 的 ID、時間、狀態，與 `player/ad_break` 取得的 `ads_config`、廣告的 CPN。這 2 個欄位只用在 SSAP。用戶端插入的廣告沒有對應的 SABR 欄位。**[不確定]**（T1）

### 3.1 怎麼查

讀 GV 的 `gvp/ssap_playback_info.proto` 與 `gvp/video_playback_abr_request.proto`。在 BJS2 找 SABR 請求的編碼程式（protobuf 的欄位號碼）。

### 3.2 查到什麼

欄位的位置：

| 欄位 | 型別 | BJS2 的條件 | 來源 |
|---|---|---|---|
| 21 `server_stitched_dai_info` | 單筆 `SsapPlaybackInfo` | 設定沒有開啟清單模式時送這個 | BJS2:3314、3316、4757，GV `gvp/video_playback_abr_request.proto:23` |
| 24 `ssap_playback_infos` | 清單 | 設定開啟清單模式，而且清單不是空的 | BJS2:3314、3316、4757，GV `gvp/video_playback_abr_request.proto:26` |

`SsapPlaybackInfo` 的欄位（BJS2 的編碼程式在 BJS2:3320-3321）：

| 號碼 | 名稱 | 內容 | BJS2 的來源 |
|---|---|---|---|
| 1 | `ad_cpns` | 這個時段內每則廣告的 CPN。只在狀態 6（ready）時送 | BJS2:8260、8267 |
| 2 | `ads_config` | `player/ad_break` 回應的廣告設定。只在狀態 6 時送 | BJS2:8260、8267 |
| 4 | `skip_sequence` | 要跳過的分段編號（BJS2 名稱 `skipsq`）。有值時才送 | BJS2:4580、8083、8267 |
| 5、6 | GV 標成不明 | BJS2 從目前格式的 1 個字串拆出 2 段，第 1 段轉成整數 | BJS2:6005、8267 |
| 7 | `cuepoint_id` | cue point 的 `identifier` | BJS2:8267 |
| 8 | `state` | 狀態（下表） | BJS2:8265 |
| 9 | `tile_context` | cue point 的 `tile_context` | BJS2:8267 |
| 10 | `start_time_ms` | 開始秒數 × 1000（1.2 節的算法） | BJS2:8267 |
| 11 | `duration_ms` | `total_duration_sec` × 1000 | BJS2:8267 |

`state` 的值（BJS2 的名稱在 BJS2:8269-8270）：

| 值 | BJS2 名稱 | BJS2 寫入的時機 | 來源 |
|---|---|---|---|
| 0 | `unknown` | 新的 cue point，還沒處理 | BJS2:8263 |
| 5 | `waiting` | 已經交給廣告模組，等 `player/ad_break` 的結果 | BJS2:8263 |
| 6 | `ready` | 取得廣告設定。預期的廣告數有值時，CPN 數量到達預期數才改成 6 | BJS2:8260、8265 |
| 2 | `ratecontrol` | `ad_break` 回 `RATE_CONTROL` | BJS2:8265 |
| 3 | `sverr` | `ad_break` 回伺服器錯誤，或沒有廣告模組 | BJS2:8263、8265 |
| 1 | `timeout` | `ad_break` 逾時 | BJS2:8265 |
| 11 | `ratecontrol_client` | 有廣告模組，但 cue point 沒有交給它，或 `ad_break` 回 `NOT_FORWARDED` | BJS2:8263、8265 |
| 12 | `nogabconfig` | `ad_break` 沒有回傳 DAI 設定 | BJS2:8265 |
| 13 | `cachemiss` | `ad_break` 回 `CACHE_MISS` | BJS2:8265 |
| 4 | `deleted` | 廣告模組移除這個時段的設定 | BJS2:8260 |
| 8 | `inactive` | cue point 帶「不啟用」的標記 | BJS2:8263 |
| 7、9、10 | `ssdisabled`、`ssdisabled_ustreamer`、`ssdisabled_no_config` | 這部影片的 SSAP 停用時，只送 1 筆，只有狀態 | BJS2:8266 |

送出的時機：

- 每個 SABR 請求都送，不是只送 1 次。BJS2 在建立請求時呼叫 `J()`，列出目前播放位置前後 15 秒內的 cue point（BJS2:8266-8267，`rQ` 在 BJS2:4737）。
- STOP 之後，GV 從清單移除這個 cue point（GV `src/core/SabrStream.ts:728-730`）。BJS2 用時間範圍篩選，不在範圍內就不送。
- 使用者跳轉時，GV 清空清單（GV `SabrStream.ts:707`）。

照網頁用戶端的做法（本專案要做的事）：

1. 收到 START、PREDICT_START 或 PREFETCH 時，用 `adPlacements` 的 `getAdBreakUrl` 送 `player/ad_break`。狀態寫 5。
2. `ad_break` 回應成功後，存下 `ads_config` 與每則廣告的 CPN。狀態寫 6。
3. `ad_break` 失敗時，照上表寫 1、2、3、12 或 13。
4. 每個 SABR 請求都帶播放位置附近的 cue point。

### 3.3 和 YSABR 的時間差異

| 項目 | BJS2（BJS2:4735、8267） | YSABR（`src/youtube_sabr.rs:821-822`） |
|---|---|---|
| `timescale` 沒有值 | 用 1 | 用 1000 |
| `start_time_ms` 取整 | 沒有取整 | `floor` |
| `duration_ms` 取整 | 沒有取整 | `round` |

- BJS2 的 protobuf 寫入函式怎麼處理小數，本研究沒有查到。**[不確定]**
- 建議 Y-PLAY 照 BJS2 的算法，`timescale` 沒有值時用 1，由 lead 決定（L2）。

### 3.4 不確定的部分

- 用戶端插入的廣告會不會在 SABR 請求帶任何廣告欄位（T2）。**[不確定]**
- 欄位 5、6 的意思（T1）。**[不確定]**
- 網頁用戶端送欄位 21 還是 24，由服務的設定決定（T1）。**[不確定]**

---

## 4. 回報請求

**結論：5 種請求都是 `player` 回應或 `ad_break` 回應給的網址，播放器只填巨集再送出。`/pagead/aclk` 有 2 種用途：播放到 10 秒與 30 秒的進度回報，與點選廣告。前者必須送，後者本專案不提供。** 路徑和回報種類的對應沒有直接證據，要實測（T4）。

### 4.1 怎麼查

在 BJS2 找 5 個路徑字串。找送出回報的函式、巨集表、header 表。對照 QA 的 T6 時間表。

### 4.2 查到什麼

路徑字串：

- `/api/stats/ads`、`/ytcs/adview`、`/ytcs/adinteraction`、`/pagead/aclk` 在 BJS2 都沒有寫死成請求網址。`aclk` 只出現在網址比對的規則中（BJS2:1641、7322）。所以這 4 個是回應給的網址。
- BJS2 的 `/api/stats/` 只有正片的 `playback`、`watchtime`、`atr`、`engage` 等（BJS2:8387），不是廣告。
- `/ptracking` 是 BJS2 自己組的網址，見下文。

廣告回報的送出方式（BJS2:2535-2537、6324-6343）：

1. 廣告的 `pings` 依事件分成清單（BJS2:2525-2526）。
2. 事件發生時，播放器取出清單的每個項目。每個項目有 `baseUrl`，可能有 `headers`、`scrubReferrer`、`attributionSrcMode`、`firingDelayMs`（BJS2:6340、6346）。
3. 播放器把 `baseUrl` 中 `[名稱]` 或 `%5B名稱%5D` 形式的巨集換成目前的值（BJS2:1193、6850）。
4. 播放器用 GET 送出。有 `firingDelayMs` 時延後送出（BJS2:6343）。

巨集（BJS2:7296、6324-6339、6352-6353）：

| 巨集 | 值 |
|---|---|
| `CPN` | 正片的 CPN |
| `AD_CPN` | 廣告的 CPN |
| `AD_MT` | 廣告目前的播放時間（毫秒） |
| `MT` | 正片目前的播放時間（毫秒） |
| `P_H`、`P_W` | 播放器的高與寬 |
| `PV_H`、`PV_W` | 影片畫面的高與寬 |
| `FINAL` | 固定 `1` |
| `CONN` | 固定 `0` |
| `WT` | 目前時間（`Date.now()`，毫秒） |
| `VIEWABILITY`、`GOOGLE_VIEWABILITY` 等 | 可見度量測的結果 |

header（BJS2:6340-6341）：項目的 `headers` 列出要帶的 header 種類，播放器照種類填值。

| 種類 | header | 值的來源 |
|---|---|---|
| `VISITOR_ID` | `X-Goog-Visitor-Id` | 網頁的 `VISITOR_DATA` |
| `EOM_VISITOR_ID` | `X-Goog-EOM-Visitor-Id` | `EOM_VISITOR_DATA`。有這個時不送 `X-Goog-Visitor-Id` |
| `USER_AUTH` | `Authorization: Bearer` | OAuth token。網頁用 cookie 登入時沒有這個值 |
| `PLUS_PAGE_ID` | `X-Goog-PageId` | 頻道的 ID |
| `AUTH_USER` | `X-Goog-AuthUser` | 帳號序號。只在沒有 OAuth token 時送 |
| `DATASYNC_ID` | `X-YouTube-DataSync-Id` | 只在設定開啟時送 |

- 沒有 `headers` 的項目，BJS2 用圖片請求（`new Image`）送出（BJS2:1640-1641、1644-1645）。瀏覽器會帶 cookie 與 `Referer`。`scrubReferrer` 是 true 時不帶 `Referer`。
- 設定開啟 `use_ajax_fetch_for_h5_ad_pings` 時，改用 `fetch` 送出，預設帶 cookie（BJS2:6341）。
- 網址結尾是 `/aclk` 而且有 `ri=1` 時，BJS2 改用 `navigator.sendBeacon`（BJS2:1641、1643）。

`/ptracking`（BJS2:3857、4969-4970）：

- 來源是 `player` 回應的 `playbackTracking.ptrackingUrl`。BJS2 只從這個網址取出 `oid`、`pltype`、`ptchn`、`ptk`、`m` 5 個參數。
- 影片開始播放時，BJS2 送 `GET https://www.youtube.com/ptracking`。參數是 `html5=1`、`video_id`、`cpn`、`ei`、`ptk`、`oid`、`ptchn`、`pltype`、`content_v`，有 `m` 時加 `m`。
- 這是每部影片的回報，不只廣告。QA 在廣告開始時看到 2 次（QA 第 108 行）。1 次可能是廣告影片，1 次可能是正片。**[不確定]**（T4）
- header 和正片的回報相同，有值時才帶。名稱是 `X-Goog-Visitor-Id`（或 `X-Goog-EOM-Visitor-Id`）、`X-Goog-PageId`、`X-Goog-AuthUser`、`Authorization`、`X-Goog-Guest`、`X-YouTube-DataSync-Id`、`X-YouTube-Rollout-Token`。有這些 header 時帶 cookie（BJS2:4602-4603）。

各事件的送出時機：

| 事件 | 時機 | 來源 |
|---|---|---|
| `impression`、`start` | 廣告開始播放 | BJS2:7492（SSAP），用戶端插入同樣在版面開始時 |
| `progress` | 廣告播放時間到達項目的 `offsetMilliseconds` | BJS2:2537 |
| `first_quartile`、`midpoint`、`third_quartile` | 播放到 25%、50%、75% | BJS2:2704 |
| `complete` | 播放完畢 | BJS2:7435、7469 |
| `skip` | 使用者按略過 | BJS2:7435、7469 |
| `abandon` | 廣告沒有播完就離開 | BJS2:7435、7469 |
| `pause`、`resume`、`mute`、`unmute`、`fullscreen` 等 | 使用者操作播放器 | BJS2:2525-2526 |
| `error` | 廣告播放失敗 | BJS2:7469 |
| `clickthrough` | 使用者點選廣告 | BJS2:2525 |
| `active_view_*` | 可見度量測的結果 | BJS2:2525-2526、6306、9596 |

QA 的時間表和上表的對照（第 3 部，廣告 1.4～38.7 秒，QA 第 100-114 行）：

| QA 的請求 | 時間 | 推定的事件 |
|---|---|---|
| `/api/stats/ads` 1 次、`/ytcs/adview` 1 次、`/ytcs/adinteraction` 4 次、`/ptracking` 2 次 | 1.42～1.43 秒 | 廣告開始（`impression`、`start`）與影片開始 **[不確定]** |
| `/pagead/aclk` 2 次 | 11.46 秒、31.25 秒 | 廣告開始後約 10 秒與 30 秒。和 `progress` 的 `offsetMilliseconds` 一致。QA 沒有點選廣告 **[不確定]** |

必須送與不送：

| 種類 | 必須送 | 理由 |
|---|---|---|
| `impression`、`start`、`progress`、quartile、`complete`、`abandon`、`error` | 是 | 播放器本身的事件。REQ-YT-022 要求照服務的要求回報 |
| `pause`、`resume`、`mute`、`unmute`、`fullscreen` | 是，在使用者實際操作時 | 播放器本身的事件 |
| `skip` | 只在使用者按下略過時（第 5 節） | 沒有略過時不送 |
| `/ptracking` | 是 | 每部影片開始時送 |
| `clickthrough`、`channel_clickthrough`，點選的 `/pagead/aclk` | 否 | 本專案不提供點選廣告。理由見下文 |
| `active_view_*` | 由 lead 決定（L3） | 見下文 |

不提供點選廣告的理由：

1. 點選後，BJS2 用 `window.open` 開廣告主的網頁（BJS2:2415、7297）。本專案的播放器沒有瀏覽器，不能開廣告主的網頁。
2. 只送點選回報而不開網頁，是回報沒有發生的事。
3. 介面不提供點選，所以使用者不會點選。不送點選回報是照實回報。

可見度量測（`active_view_*`）：

- BJS2 用 Google 的可見度程式量測廣告是否在畫面中（BJS2:9596）。
- 第三方驗證的網址有 DoubleVerify、IAS、Moat、Nielsen（BJS2:4206、7318-7322）。網頁會載入它們的程式。
- BJS2 載入 `https://static.doubleclick.net/instream/ad_status.js`，檢查 `google_ad_status` 是否存在，結果寫進 log（`DCLKSTAT`，BJS2:2403-2404、7294）。這是廣告封鎖的偵測。
- BJS2 用 `googleads.g.doubleclick.net/pagead/id` 取得廣告 ID（Biscotti ID），帶 cookie（BJS2:1883、7063）。結果放進 `ad_break` 網址的 `BISCOTTI_ID` 巨集（BJS2:6259）。
- 本專案的播放器不執行這些程式。可見度的值要播放器自己量測後回報。照實回報的條件是值和視窗的實際狀態相同，例如視窗最小化時不回報「可見」。

### 4.3 不確定的部分

- 5 種路徑各對應哪個 `pings` 清單（T4）。**[不確定]**
- `/ytcs/adinteraction` 在 1.42 秒送 4 次的原因（T4）。**[不確定]**
- QA 的 `/pagead/lvz`（`www.google.com`、`www.google.com.tw`）不在 BJS2 中。可能是第三方程式送的（T4）。**[不確定]**
- 沒有回報或回報不完整時，服務會不會停止播放。RF 4.5 節沒有找到公開資料。本專案不實測「不回報」。**[不確定]**
- 原生程式送圖片請求時要帶哪些 header，才和瀏覽器一致（`Referer`、`Sec-Fetch-*`、cookie）。User-Agent 照 REQ-YT-020 用 WebKitGTK 的值（T4）。**[不確定]**

---

## 5. 略過按鈕

**結論：建議照服務的規則提供略過按鈕。只有回應給了略過的設定，而且播放時間到達 `skipOffsetMilliseconds` 時才顯示。按下時送 `skip` 回報，再結束這則廣告。不自己縮短廣告。** 這和決定 71 第 5 點「不跳過」的字面不同，要 lead 決定（L1）。

### 5.1 怎麼查

在 BJS2 找 `skipOffsetMilliseconds`、`skipAdRenderer`、`skipPings`，讀按鈕的點選程式。

### 5.2 查到什麼

| 項目 | 事實 | 來源 |
|---|---|---|
| 可略過的條件 | 廣告的 `playerOverlay.instreamAdPlayerOverlayRenderer.skipOrPreviewRenderer` 是 `skipAdRenderer`，內有 `skipOffsetMilliseconds` | BJS2:2761、7139 |
| 沒有這個設定 | 不建立「略過」的結束條件，廣告只能播完 | BJS2:3071 |
| 按鈕的顯示 | 時間到達 `skipOffsetMilliseconds` 前，顯示倒數（`preskip`）。之後顯示按鈕 | BJS2:7125、9945 |
| 按下時 | 檢查點選是不是使用者的操作（`isTrusted`）。不是時，回報「偵測到異常」，不略過 | BJS2:2056、9942-9944 |
| 按下後 | 廣告版面以「skipped」結束，送 `skipPings` | BJS2:7435、7469 |
| SSAP 的略過 | 送 `skip` 回報，再跳到廣告時段的結尾 | BJS2:7496 |
| 多則廣告 | `adPodSkipTarget` 指定略過後跳到第幾則 | BJS2:2890、2894 |

- 略過按鈕是服務提供給使用者的功能。服務決定哪一則可以略過，什麼時候可以略過。
- 本專案的按鈕由使用者實際按下才動作。播放器不自動按，不提前顯示，不顯示在沒有 `skipAdRenderer` 的廣告上。
- 「縮短」指的是播放器自己決定少播。照服務的規則讓使用者略過，不是縮短。這是本研究的解讀，由 lead 決定（L1）。

### 5.3 建議

| 選項 | 內容 | 和網頁用戶端的差異 |
|---|---|---|
| A（建議） | 照服務的規則提供略過按鈕 | 相同 |
| B | 不提供，可略過的廣告也播完 | 使用者看到的廣告比網頁多。回報都照實送出，沒有違反界線 |

### 5.4 不確定的部分

- 略過後要不要另外送 `/youtubei/v1/log_event`（互動記錄，`interactionLoggingClientData`）（T5）。**[不確定]**

---

## 6. 結論

**結論：有條件可行。** 免費帳號的廣告可以照原樣播放與回報。條件如下，任 1 項不成立就不可行，L5 改 B。

| 編號 | 條件 | 來源 | 實測 |
|---|---|---|---|
| C1 | 能取得廣告的影音，方式是 2.3 節的 A、B、C 之一。A 或 C 需要的 PO token 能由輔助程序產生 | 2.3 節 | T2 |
| C2 | 回報的網址都在回應中，播放器能照 4.2 節的巨集與 header 送出 | 4.2 節 | T4 |
| C3 | lead 接受可見度由播放器自己量測、照實回報，不執行第三方的驗證程式。或 lead 決定不送 `active_view_*` | 4.2 節 | T4 |
| C4 | 不執行 `ad_status.js` 等程式時，服務照常給影音 | 4.2 節 | T6 |
| C5 | SSAP 出現時，`player/ad_break` 與欄位 21 或 24 照 BJS2 回報 | 第 3 節 | T1 |

判定的理由：

- 可行的部分：廣告的位置、回報網址、巨集、header、事件時機都能從 BJS2 讀出。這些都是回應中的資料加上播放器的狀態，不需要執行服務的 JavaScript。
- 不能直接證明的部分：廣告影音的取得方式（C1），與可見度、第三方程式的影響（C3、C4）。這 3 項要實測。
- 工作量：RF 4.6 節估計廣告約 5.5～10.5 週。本研究讀出巨集、header 與事件時機，用戶端插入的回報可以照表實作。SSAP 在台灣網頁版還沒出現，可以等 T1 後再做。估計的範圍不變。**[不確定]**

不可行的情況：

- T2 證實廣告影音只能經瀏覽器取得，或要執行服務的 JavaScript 才能取得。
- T6 證實沒有執行 `ad_status.js` 等程式時，服務停止給影音或回錯誤。
- lead 判定可見度必須用服務的程式量測（L3 選 C）。

---

## 7. 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. SSAP 的廣告怎麼送來 | 可行 | 同一個時間軸，照分段編號播放。用 emsg 與 cue point 判斷廣告。台灣網頁版還沒看到 SSAP | T1 |
| 2. 用戶端插入的廣告 | 要實測 | 位置與回報網址可以讀出。影音的取得方式有 3 種可能 | T2、T3 |
| 3. SABR 的廣告欄位 | 可行 | 欄位 21 或 24，照 BJS2 的狀態與時間算法 | T1 |
| 4. 回報請求 | 有條件可行 | 網址在回應中，巨集與 header 可以讀出。可見度要 lead 決定 | T4、T6 |
| 5. 略過按鈕 | 由 lead 決定 | 建議照服務的規則提供 | T5 |
| 6. 結論 | 有條件可行 | 第 6 節的 C1～C5 | T1～T6 |

---

## 8. 要 lead 決定的事項

| 編號 | 事項 | 事實 | 選項 |
|---|---|---|---|
| L1 | 略過按鈕 | 服務對部分廣告提供略過按鈕，有可略過的時間（第 5 節）。決定 71 第 5 點寫「不跳過」 | A：照服務的規則提供，使用者按下才略過，送 `skip` 回報。B：不提供，所有廣告播完 |
| L2 | SSAP 的時間算法 | BJS2 和 YSABR 的 `timescale` 預設值與取整不同（3.3 節） | A：Y-PLAY 照 BJS2 修改。B：維持 YSABR，T1 後再看 |
| L3 | 可見度回報 | `active_view_*` 由 Google 與第三方的程式量測。本專案不執行這些程式（4.2 節） | A：播放器自己量測，照視窗的實際狀態回報。B：不送 `active_view_*`。C：判定不可行，L5 改 B |
| L4 | 廣告影片的 PO token | 2.3 節的 A 或 C 時，每則廣告可能要另外產生 PO token。輔助程序每次播放只啟動 1 次（決定 72 L3） | T2 後決定。可能要在播放前一次產生正片與廣告的 token，或在廣告前再啟動 1 次 |

---

## 9. 要使用者用免費帳號實測的項目

帳號由 lead 處理，實測由 qa 執行。瀏覽器用 GNOME Web 或 MiniBrowser（WebKitGTK，REQ-YT-020）。T4 的 header 也可以用 Chrome 對照。不裝擴充功能。不跳過、不擋廣告。

記錄程式在寫檔前過濾，只記主機、路徑、參數名稱、欄位名稱、長度、狀態碼與影片 ID。不記 cookie、token、`visitorData`、email 的值，也不存影音資料。

| 編號 | 前提 | 要確認什麼 | 步驟 | 判定方式 |
|---|---|---|---|---|
| T1 | 免費帳號 | SSAP 會不會出現，SABR 請求的廣告欄位 | 1. 播放 10 部不同頻道的一般影片，每部 2 分鐘。2. 每部記下 `playerConfig.daiConfig` 的 `enableDai`、`enableServerStitchedDai`、`daiType`。3. 有 `enableServerStitchedDai` 時，用 YSABR 的解析程式讀 SABR 回應，記下 `CUEPOINT_LIST` 的事件號碼與 `identifier` 長度。4. 讀 SABR 請求的欄位 21 與 24，記下 `state` 與欄位 5、6 有沒有值 | 記下 SSAP 的部數。0 部時，SSAP 判定「台灣網頁版目前沒有」，第 1 版不做完整流程 |
| T2 | 有片頭廣告的影片 | 廣告影音的取得方式（2.3 節） | 1. 記錄頁面載入起所有請求，包含 `player` 與 `/videoplayback`。2. 用 YSABR 的解析程式讀片頭廣告期間的 SABR 回應，只記 `MEDIA_HEADER` 的 `video_id` 與 `itag`，不存分段資料。3. 記下廣告的 `externalVideoId` | `video_id` 有廣告的影片 ID：判定 B。廣告前有廣告影片 ID 的 `player` 請求：判定 A。`/videoplayback` 的請求內文有播放請求：判定 C |
| T3 | 免費帳號 | `adPlacements` 有 `START` 卻沒有片頭廣告的條件 | 1. 播放 QA 的第 1、2、4 部影片各 3 次，每次開新的分頁。2. 記下每次 `ad-showing` 有沒有出現，與 `player/ad_break` 的請求次數 | 記下 9 次的結果。判斷片頭廣告是否由 `ad_break` 的回應決定 |
| T4 | 有片頭廣告的影片 | 回報路徑和 `pings` 清單的對應、header | 1. 從 `ytInitialPlayerResponse` 讀廣告的 `pings`，記下每個清單的名稱與 `baseUrl` 的主機與路徑。2. 記錄廣告期間的回報請求：路徑、時間、request header 的名稱、有沒有 cookie（只記有或沒有）。3. 記下 `pings` 項目有沒有 `headers` 欄位與它的種類 | 每個路徑對應到 1 個以上的清單。`/pagead/aclk` 的時間和 `progressPings` 的 `offsetMilliseconds` 一致 |
| T5 | 有可略過廣告的影片 | 略過時送出的請求 | 1. 等到略過按鈕出現。2. 使用者用滑鼠按下略過。3. 記下按下後 5 秒內的請求路徑 | 記下路徑清單。有 `skipPings` 的網址。記下有沒有 `/youtubei/v1/log_event` |
| T6 | 有片頭廣告的影片 | 不執行第三方程式時，服務的反應 | 1. 在瀏覽器的開發者工具封鎖 `static.doubleclick.net` 與 `googleads.g.doubleclick.net` 2 個主機。2. 播放 1 部有片頭廣告的影片 2 分鐘。3. 記下廣告與正片是否完整播放，`/videoplayback` 的狀態碼 | 廣告與正片都播放，沒有 403：C4 成立。有中斷或錯誤：記下訊息，交 lead |

- T6 只封鎖第三方的程式，不封鎖廣告的影音與回報。廣告照常播放、照常回報，所以不違反決定 71。這一點由 lead 確認後再做。
- T1、T2 要讀 SABR 的二進位內容。qa 需要 YSABR 的解析程式，PR #191 合併後才能用。

---

## 10. 查證紀錄

- 本研究的網路請求：GitHub（`git fetch` 4 個 repo 的指定 commit、`gh pr view 191`、`gh issue view 199`），與 BJS2 的 2 個公開 JavaScript 檔。
- 沒有送請求到 `youtubei`、`googlevideo.com`、`doubleclick.net`、`google.com`。沒有登入，沒有播放。
- BJS2 的行號用 `rg -n` 與 Python 的 `str.count('\n')` 2 種方式核對。BJS2 的雜湊值見 0.1 節，用來確認是同一個檔案。
- GV、YDS 的行號在指定 commit 用 `sed -n` 核對。
- YSABR 的行號用 `git show origin/Y-SABR:src/youtube_sabr.rs` 核對（commit `20ef18d`）。
- QA 的行號是 `docs/qa/R-youtube-free.md` 在 commit `87335f6` 的行號。
- 原始碼與 BJS2 放在 scratchpad，研究後不留在 repo。沒有安裝工具，沒有執行參考實作。
