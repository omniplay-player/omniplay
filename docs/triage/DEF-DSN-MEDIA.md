# DEF-DSN-MEDIA：Disney+ mediaPayload 回 500

issue #188。triage，2026-12-15。

## 1. 結論

- omniplay 的 `mediaPayload` 本文和網頁版有 3 個明確的差異。最可能造成 500 的是第 1、2 個：
  1. 網頁版送 `assetInsertionStrategies`（物件，`{"point":"SGAI","range":"SGAI"}`）。omniplay 送 `assetInsertionStrategy`（單數，字串 `"SGAI"`）。服務收不到必要的欄位。
  2. 網頁版的影片編碼名稱是 `h.264`（有點）。omniplay 送 `h264`。
  3. omniplay 送空陣列 `videoRanges: []`、`audioTypes: []`。網頁版在 Chrome 上不送這 2 個欄位。
- header 也有差異：omniplay 沒有送 `X-DSS-Feature-Filtering`、`X-Disney-PlaybackId`、`X-DSS-Edge-Accept`、`X-Request-ID`、`X-Request-Yp-Id`。
- `playbackId` 是 `getDeeplink` 的 `resourceId` 原樣，不編碼也不解碼。omniplay 的做法正確。
- 哪個欄位造成 500，JS 看不出來。網頁版沒有依欄位處理 500。修正照網頁版的形狀一次改齊（第 5 節）。

## 2. 調查範圍

- 沒有送帳號請求，沒有讀 `~/.config/omniplay/`。
- 來源（都是公開檔案，不用登入）：
  - 首頁程式 `bap`（build `ac4ae4da_bap`）：`dwp-DFrkXMQW.js`（網頁播放器）、`js-client-sdk-WPf8JOpi.js`（BAM SDK）。
  - 播放器設定 PCS：`https://pcs.bamgrid.com/v2/disneyplus?namespaces=web&appVariant=disney` 與 `namespaces=dmp-js-distribution,hive-dmp`。網頁播放器沒有帶登入資料就讀這個設定。
  - PCS 指定的播放服務：`hiveplayer-static.bamgrid.com/artifacts/hive/playback-service/26.16.1-piglet/all_browser_es5/playback-service.js`。
  - 播放服務載入的播放 session：`hiveplayer-static.bamgrid.com/artifacts/hive/fallback/playback-session/all_browser_es5/playback-session.js`。PCS 的 `dmp-js-distribution` 沒有 `playbackSessionUrl`，所以播放服務用這個預設網址。
  - SDK 設定檔：`client-sdk-configs.bamgrid.com/.../linux/chrome/prod.json`。
- `mediaPayload` 的本文由播放 session 的 `NA` 函式產生，請求由 `Nf`、`Nh` 送出。下面的「網頁版」都指這段程式。
- 對照：`src/disney_play.rs`（main `cfcd4df`）的 `media_request`、`master_url`、`headers`，`docs/disney/research.md` 2.2 節，`docs/qa/D0.md` T2。

## 3. 請求的形狀

### 3.1 網址

| 項目 | 網頁版 | omniplay |
|---|---|---|
| 端點 | SDK 設定檔 `services.media.client.endpoints.mediaPayload` | 相同 |
| href | `https://disney.playback.edge.bamgrid.com/v7/playback/{scenario}` | 相同 |
| `{scenario}` | `<加密模式>-<畫質>`（`NP`）。qa D0 T2 實測是 `ctr-regular` | `ctr-regular` |
| 方法 | POST | POST |

網址相同。

### 3.2 header

網頁版的 header 有 3 個來源：SDK 設定檔的 `commonHeaders`、端點的 `headers`、播放 session 加的 `X-Disney-PlaybackId`（`Nc`）。

| header | 網頁版 | omniplay |
|---|---|---|
| `Accept` | `application/vnd.media-service+json` | 相同 |
| `Content-Type` | `application/json` | 相同 |
| `Authorization` | `Bearer <access token>` | 相同 |
| `X-DSS-Feature-Filtering` | `true`（端點的 header） | 沒有 |
| `X-Disney-PlaybackId` | `playbackId` 的值（`tg.HeaderName`） | 沒有 |
| `X-DSS-Edge-Accept` | `vnd.dss.edge+json; version=2`（`commonHeaders`） | 沒有 |
| `X-Request-Yp-Id` | `{ypServiceId}`（`commonHeaders`） | 沒有 |
| `X-Request-ID` | 每個請求 1 個新的 UUID（SDK 的 middleware） | 沒有 |
| `X-Application-Version`、`X-BAMSDK-Client-ID`、`X-BAMSDK-Platform`、`X-BAMSDK-Version` | `commonHeaders` | 有 |

說明：

- `disney_auth.rs` 的 `Api::headers` 已經送 `X-DSS-Edge-Accept`、`X-Request-ID`、`X-Request-Yp-Id`，也會補上端點的 header（DEF-DSN-LOGIN 5.1）。`disney_play.rs` 的 `headers` 是另一份，少了這些。
- 首頁的 `ypServiceId` 是 `6930997327b53ccd97512ce3`。登入頁的是 `624b805dafc5c73635b1a216`（`disney_auth::YP_SERVICE_ID`）。播放在首頁之後，網頁版播放時用首頁的值。

### 3.3 本文

網頁版（`NA`）的本文。Chrome on Linux 的值依第 4 節推得：

```json
{
  "playbackId": "<resourceId>",
  "playback": {
    "attributes": {
      "resolution": {"max": ["1280x720"]},
      "protocol": "HTTPS",
      "assetInsertionStrategies": {"point": "SGAI", "range": "SGAI"},
      "playbackInitiationContext": "ONLINE",
      "frameRates": ["<maxFrameRate>"],
      "videoSegmentTypes": ["FMP4"],
      "encryption": ["ctr"],
      "codecs": {"video": ["h.264"], "audio": [{"name": "aac", "muxed": false}]},
      "supportsPlaylistFiltering": true,
      "iframe": false
    },
    "adTracking": {"limitAdTrackingEnabled": "...", "deviceAdId": "...", "privacyOptOut": "..."},
    "tracking": {"playbackSessionId": "<UUID>"}
  },
  "targeting": {"device": {"...": "..."}}
}
```

omniplay 的本文（`media_request`）：

```json
{
  "playbackId": "<resourceId>",
  "playback": {
    "attributes": {
      "codecs": {"supportsMultiCodecMaster": false, "video": ["h264"]},
      "protocol": "HTTPS",
      "resolution": {"max": ["1280x720"]},
      "videoRanges": [],
      "audioTypes": [],
      "assetInsertionStrategy": "SGAI"
    },
    "tracking": {"playbackSessionId": "<UUID>"}
  }
}
```

逐欄比對：

| 欄位 | 網頁版 | omniplay | 判定 |
|---|---|---|---|
| `playbackId` | `resourceId` 原樣 | 相同 | 正確 |
| `resolution` | `{"max":["1280x720"]}`（Widevine L3 的上限 720） | 相同 | 正確 |
| `protocol` | 設定檔 `playlistUrlHttpProtocolDefault`，`HTTPS` | 相同 | 正確 |
| `assetInsertionStrategies` | `{"point":"SGAI","range":"SGAI"}` | 沒有。另送 `assetInsertionStrategy: "SGAI"` | 錯誤 |
| `playbackInitiationContext` | `ONLINE` | 沒有 | 缺少 |
| `videoSegmentTypes` | `["FMP4"]` | 沒有 | 缺少 |
| `encryption` | `["ctr"]` | 沒有 | 缺少 |
| `codecs.video` | `["h.264"]` | `["h264"]` | 錯誤 |
| `codecs.audio` | `[{"name":"aac","muxed":false}]` | 沒有 | 缺少 |
| `codecs.supportsMultiCodecMaster` | 不送 | `false` | 多送 |
| `videoRanges` | 不送 | `[]` | 多送 |
| `audioTypes` | 不送（沒有 Atmos） | `[]` | 多送 |
| `supportsPlaylistFiltering` | `true` | 沒有 | 缺少 |
| `iframe` | `false` | 沒有 | 缺少 |
| `frameRates` | `[playlistFiltering.maxFrameRate]` | 沒有 | 值不確定，見 4.6 |
| `adTracking` | 有 | 沒有 | 缺少，見 4.7 |
| `targeting.device` | 有 | 沒有 | 缺少，見 4.7 |
| `tracking.playbackSessionId` | 新的 UUID | 相同 | 正確 |

## 4. 各欄位的依據

### 4.1 `assetInsertionStrategies`

- 播放 session：`{point: <設定的 vod mode> || SGAI, range: <設定的 live mode> || SGAI}`，放進 `MediaDescriptor`，再原樣放進本文。
- PCS 的 `web` 設定沒有 `vod.mode`、`live.mode`，所以 2 個都是 `SGAI`。
- BAM SDK 的型別檢查把 `assetInsertionStrategies` 列為必要欄位（`t.Types.object(a.eS)`，沒有 `.optional`）。合法值是 `NONE`、`SGAI`、`SSAI`、`ADPARTNER`。
- 公開 JS 沒有 `assetInsertionStrategy`（單數）這個欄位名稱。research 2.2 的寫法來自舊的 Kodi 外掛。

### 4.2 `codecs`

- 播放 session 的 `_getDeviceCodecsForPbo`（`NN`）：影片的名稱是 `h.264`、`h.265`、`av1`、`vp9`。音訊是 `{name, muxed:false}` 的物件，名稱是 `aac`、`eac3`、`dtsx`。
- 每個編碼只在瀏覽器支援時加入。omniplay 只解 H.264 與 AAC，所以只宣告 `h.264` 與 `aac`。這是 Chrome 宣告內容的子集，符合決定 56。
- 播放 session 在 Chrome 上把 SDK 的媒體能力改成 `supportedHdrTypes=[]`、`supportsAtmos=false`、`supportedCodecs=[]`（`kX`，「Chrome content-access restriction」）。所以 Chrome 不送 `supportsMultiCodecMaster`、`videoRanges`、`audioTypes`。

### 4.3 `resolution`

- 播放 session 依 DRM 的高度上限選 `preferredResolutionMax`。上限小於 1080 時是 `1280x720`。Chrome 的 Widevine 是 L3，上限 720。
- omniplay 的值和網頁版相同。

### 4.4 `playbackInitiationContext`、`videoSegmentTypes`、`encryption`

- `playbackInitiationContext`：沒有指定時是 `ONLINE`。網頁播放器只在背景自動播放時改成 `BACKGROUND_AUTOPLAY`。
- `videoSegmentTypes`：固定 `["FMP4"]`。
- `encryption`：`preferredEncryptionMode`。Safari 是 `cbcs`，其他瀏覽器是 `ctr`。

### 4.5 `playbackId`

- 網頁播放器：`playbackId: e.playbackAction.resourceId`，放進 `MediaDescriptor.locator.id`，本文用 `locator.id`。
- 播放 session 另外把它當成 base64 的 JSON 解開（`JSON.parse(atob(playbackId))`），取 `mediaId` 當快取的鍵。這只在網頁版內部用，送出的值不變。
- omniplay 原樣送出，正確。

### 4.6 `frameRates`

- 值是 `[playlistFiltering.maxFrameRate]`。`playlistFiltering` 來自播放器設定。公開的 PCS 沒有這個值。
- 沒有值時，`JSON.stringify` 送出 `[null]`。網頁版實際送出的值要用瀏覽器確認。
- 建議先不送。

### 4.7 `adTracking`、`targeting.device`

- `adTracking`：`limitAdTrackingEnabled`、`deviceAdId`、`privacyOptOut`、`tcString`、`additionalConsent`、`gamParameters`。沒有廣告 id 時，值是 `NOT_SUPPORTED` 與 `00000000-0000-0000-0000-000000000000`。
- `targeting.device`：作業系統、瀏覽器、播放器版本等欄位。哪些欄位要送，由播放器設定決定。
- 這 2 個欄位和廣告、統計有關。BAM SDK 的型別把 `adTracking` 列為選用。建議先不送。第 5 節的修正仍失敗時，再加。

## 5. 修正方式（交 lead 派工）

範圍：`src/disney_play.rs`（含測試）。

1. `media_request` 改成下面的形狀：
   - `resolution`：`{"max":["1280x720"]}`（不變）。
   - `protocol`：`HTTPS`（不變）。
   - `assetInsertionStrategies`：`{"point":"SGAI","range":"SGAI"}`。刪除 `assetInsertionStrategy`。
   - `playbackInitiationContext`：`ONLINE`。
   - `videoSegmentTypes`：`["FMP4"]`。
   - `encryption`：`["ctr"]`。
   - `codecs`：`{"video":["h.264"],"audio":[{"name":"aac","muxed":false}]}`。刪除 `supportsMultiCodecMaster`。
   - `supportsPlaylistFiltering`：`true`。`iframe`：`false`。
   - 刪除 `videoRanges` 與 `audioTypes`。
   - `tracking`：不變。
2. `mediaPayload` 的 header 加 4 個：
   - `X-DSS-Feature-Filtering: true`。最好從 SDK 設定檔的端點 header 讀，和 `disney_auth::Api::headers` 相同。
   - `X-Disney-PlaybackId: <resourceId>`。
   - `X-DSS-Edge-Accept: vnd.dss.edge+json; version=2`。
   - `X-Request-ID`（每個請求新的 UUID）與 `X-Request-Yp-Id`。
   - 最簡單的改法：`disney_play` 的 `headers` 改用 `disney_auth` 的同一份 header 函式。`getDeeplink`、`getPage`、license、進度事件的請求也一起補齊。
3. 常數說明刪除 `[不確定] the web client's other attributes (T2)`，改寫依據：本報告第 3、4 節。
4. 不送 HDR、Atmos、HEVC。不提高解析度。這些是 Chrome 的實際值或子集（決定 56）。
5. `X-Request-Yp-Id` 的值（3.2 的 2 個值）由 lead 決定。這次的修正先沿用 `disney_auth::YP_SERVICE_ID`。

修正後仍回 500 時，第 2 步加 `adTracking`（4.7 的預設值）。再失敗時，請 lead 安排用瀏覽器比對實際的本文（只記欄位名稱與非機密的值）。

## 6. 測試案例

1. `media_request("<rid>", "<sid>")` 的 JSON 等於第 5 節第 1 項的形狀（逐欄比對）。
2. 本文沒有 `assetInsertionStrategy`、`videoRanges`、`audioTypes`、`supportsMultiCodecMaster`。
3. `codecs.video` 只有 `h.264`，`codecs.audio` 只有 `aac`。沒有 `h.265`、`eac3`、`HDR10`、`DOLBY_VISION`、`1920x1080`。
4. 假 HTTP 回應的流程測試：`mediaPayload` 請求的 header 有 `X-DSS-Feature-Filtering: true`、`X-Disney-PlaybackId` 等於 `resourceId`、`X-DSS-Edge-Accept`、`X-Request-ID`（UUID 格式）、`X-Request-Yp-Id`。
5. 2 次 `mediaPayload` 請求的 `X-Request-ID` 不同。
6. 現有的 D1-PLAY 測試照常通過（網址 `.../v7/playback/ctr-regular`、回應的 `stream.sources[0].complete.url`）。

## 7. 實測

- 修正合併後，由 lead 安排使用者用同一集的網址再試 1 次（Disney+ 租約）。
- 預期：`mediaPayload` 回 200，之後送 license 請求。
- 仍回錯誤時，只回報操作名稱、HTTP 狀態、錯誤碼。
