# Disney+ 播放可行性研究（D0）

本文件回答 `docs/multiservice/plan.md` 第 3 節的 9 個問題，也對應 `docs/requirements/multi-service.md` 的 REQ-DSN-001～003。

研究方式：只讀公開文件與開源程式。研究期間沒有送任何請求到 Disney+ 的網域，沒有登入，沒有建立帳號，沒有下載受保護的內容。本文件沒有 token、cookie、API 金鑰或內容金鑰的實際值。

本研究的格式之後會整理成所有服務共用的研究範本（plan.md 第 10 節）。所以每一項都分成 4 段：結論、怎麼查、查到什麼、不確定的部分。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| SG | Kodi 附加元件 `slyguy.disney.plus`，在 https://github.com/matthuisman/slyguy.addons 的 zip 檔中 | repo commit `e7b2b44f3af42cb5de366a55dde3431ef910994c`（2026-12-09），檔案 `slyguy.disney.plus/slyguy.disney.plus-0.20.34.zip` |
| SGM | 同一 repo 的共用模組 `script.module.slyguy` | 同一 commit，檔案 `script.module.slyguy/script.module.slyguy-0.87.9.zip` |
| IA353 | inputstream.adaptive issue #353「HLS with Widevine support? (Disney+)」 | https://github.com/xbmc/inputstream.adaptive/issues/353（2019-11-21～2021-06-14） |
| CAST | Google Cast「Streaming Protocols」文件的 HLS Widevine 一節 | https://developers.google.com/cast/docs/media/streaming_protocols |
| SHAKA | shaka-player 的示範內容清單 `demo/common/assets.js` | commit `f99ed2b5429a854a52f6a9460625f39890e79e7c`（2026-11-23） |
| CDMM | 本機 Chrome 的 `/opt/google/chrome/WidevineCdm/manifest.json` | CDM 4.10.3112.0 |
| 本 repo | `src/cdm.rs`、`cdm/shim.cpp`、`src/mp4.rs`、`src/engine.rs`、`src/nfsource.rs` | 分支 D0 的起點 `f188899` |
| 第三方 | 解析度與錯誤碼的第三方網頁（各節列出網址） | 各節列出 |

SG 的 repo 只放 zip 檔，沒有原始碼目錄。引用的行號是解開 zip 後的行號。路徑字首省略如下：

| 簡寫 | 完整路徑 |
|---|---|
| `dsn/` | `slyguy.disney.plus/resources/lib/` |
| `slym/` | `script.module.slyguy/resources/modules/slyguy/` |

SG 沒有 `LICENSE` 檔，`addon.xml` 的 `<license>` 欄位是空的。本文件只描述協定行為，沒有複製它的程式碼。

### 0.2 SG 與本專案的身分界線

SG 以 Android TV App 的身分連線。證據如下：

- client id、SDK 設定檔網址、平台字串都是 Android TV（`dsn/constants.py:1-12`）。
- User-Agent 與 `x-bamsdk-*` header 宣稱 `android/google/tv`（`dsn/constants.py:36-45`）。
- 裝置註冊宣稱 NVIDIA SHIELD Android TV（`dsn/api.py:84-113`）。
- 裝置碼登入宣稱 App id `com.disney.disneyplus`（`dsn/api.py:213-226`）。
- 進度回報也宣稱同一台裝置（`dsn/progress.py:36-53`）。

本專案不可以照用這些值。lead 決定 56 不允許假冒官方 App，也不允許 App 專用的 API 金鑰、端點身分或其他裝置類型（`handoff/KICKOFF-lead.md` 第 815 行起，AGENTS.md 硬界線）。

本專案可以用的部分：

- SG 揭露的 BAM SDK 協定結構：GraphQL 操作名稱、端點的取得方式、回應欄位。
- 網頁用戶端也用 BAM SDK。所以結構很可能相同。**[不確定]** 網頁用戶端的 client id、SDK 設定檔網址、API 金鑰、平台字串都不在 SG 中。D1 要從網頁用戶端取得（第 12 節 T1）。

標記：

- **[不確定]**：原始碼或文件沒有直接證明。第 12 節有對應的實測項目。
- **[SG 特有]**：只在 Android TV 身分下成立。網頁用戶端不一定相同。

---

## 1. 登入與 token

**結論：有條件可行。** 帳號、密碼、一次性密碼（OTP）都可以由使用者在終端機輸入。條件是 D1 要先確認網頁用戶端的 SDK 設定與 API 金鑰（T1）。

### 1.1 怎麼查

讀 SG 的 `dsn/api.py` 登入函式，與 `dsn/queries.py` 的 GraphQL 字串。

### 1.2 查到什麼

整體架構：

- 所有端點網址都來自 1 份 SDK 設定檔（JSON）。程式先下載設定檔，再依路徑取網址（`dsn/api.py:36-38`）。
- 例如登入與查詢都用 `services.orchestration.client.endpoints.query.href`（`dsn/api.py:124`）。
- 換 token 用 `services.orchestration.client.endpoints.refreshToken.href`（`dsn/api.py:72`）。
- 登入與查詢都是 GraphQL：POST JSON，欄位 `operationName`、`variables`、`query`。

登入流程（帳號密碼，`dsn/plugin.py:959-992`）：

| 步驟 | GraphQL 操作 | 認證 | 回傳 | 來源 |
|---|---|---|---|---|
| 1 | `registerDevice` | API 金鑰 | 裝置用的匿名 token | `dsn/api.py:84-113`，`dsn/queries.py:5` |
| 2 | `Check`（查 email） | 步驟 1 的 token | 下一步是 `login`、`otp` 或 `register` | `dsn/api.py:115-127`，`dsn/queries.py:8` |
| 3a | `loginTv`（email 加密碼） | 步驟 1 的 token | access token、refresh token | `dsn/api.py:129-144`，`dsn/queries.py:10` |
| 3b | `requestOtp`，再 `authenticateWithOtp`，再 `loginWithActionGrant` | 步驟 1 的 token | 同上 | `dsn/api.py:146-197`，`dsn/queries.py:9-12` |

- 步驟 2 回傳 `register` 時，帳號不存在，程式停止（`dsn/plugin.py:969-970`）。
- 步驟 3b：服務寄 6 位數密碼到使用者的 email，使用者再輸入。
- 操作名稱 `loginTv` 是 **[SG 特有]**。網頁用戶端的操作名稱要在 T1 確認。

token：

| 種類 | 用途 | 期限 | 來源 |
|---|---|---|---|
| access token | 每個 API 請求的 `Authorization` header，加 `Bearer` 字首 | 回應的 `expiresIn` 秒數 | `dsn/api.py:48-53`、`77-82` |
| refresh token | 換新的 access token | 回應中沒有期限欄位 **[不確定]** | `dsn/api.py:61-75` |
| API 金鑰 | 登入前、換 token 時的 `authorization` header | 固定值，每種平台不同 | `dsn/constants.py:7`、`dsn/api.py:73` |

- 3 種回應的 token 都在 `extensions.sdk.token` 之下（`dsn/api.py:77-82`）。
- 換 token：GraphQL `refreshToken`，帶 refresh token，header 用 API 金鑰（`dsn/api.py:61-75`，`dsn/queries.py:13`）。
- SG 在 access token 到期前 15 秒換新（`dsn/api.py:80`），另外每 12 小時強制換 1 次（`dsn/api.py:34`）。
- 每次換 token 都回傳新的 refresh token，SG 覆寫舊值（`dsn/api.py:82`）。
- 所有請求帶 `x-bamsdk-transaction-id`，值是程式產生的 UUID（`dsn/api.py:40-53`）。

裝置碼登入：

- SG 另有裝置碼登入（使用者在手機輸入 8 碼），用 WebSocket 配對（`dsn/api.py:199-261`，`dsn/ws.py`）。
- 這是電視類裝置的流程。網頁用戶端是輸入碼的一方，不是顯示碼的一方。本專案不用這個流程。

### 1.3 和 `omniplay login disney` 的對應

lead 決定 58 的指令是 `omniplay login disney`，比照 `nfplay login`。建議流程：

1. 在終端機提示 email。
2. 執行步驟 1、2。
3. 如果下一步是密碼，提示密碼，輸入時不顯示字元。
4. 如果下一步是 OTP，提示使用者查 email 並輸入 6 位數密碼。
5. 把 refresh token 與 access token 寫到 `$XDG_CONFIG_HOME/omniplay/disney/`（位置由 D1 定），檔案權限 0600。
6. 不寫 log，不印 token。

nfview 只看這個檔的修改時間，不讀內容（plan.md 第 9 節「重新登入」）。登入失效的判斷方式見 1.4 節。

### 1.4 失效

- access token 過期：用 refresh token 換新，不用使用者操作。
- refresh token 失效：GraphQL 回應有 `errors`。SG 取 `errors[0].extensions.code` 當錯誤碼（`dsn/api.py:263-287`）。
- 已知錯誤碼只有 3 個（`dsn/api.py:22-26`）：`not-entitled`、`idp.error.identity.bad-credentials`、`account.profile.pin.invalid`。
- **[不確定]** refresh token 失效時的錯誤碼不在 SG 中。T3 記錄實際的值。

### 1.5 不確定的部分

- 網頁用戶端的 SDK 設定檔網址、API 金鑰、`registerDevice` 的欄位值（T1）。
- refresh token 的期限，與失效時的錯誤碼（T3）。
- 登入是否有 CAPTCHA 或其他人機驗證。SG 沒有處理這類步驟。

---

## 2. 串流格式

**結論：有條件可行。** 格式是 HLS 加 fMP4 分段。engine 目前只支援「單一 fMP4 檔加 sidx」，D1 要加 HLS 播放清單的解析與分段下載（2.4 節）。

### 2.1 怎麼查

- 讀 SG 的播放流程（`dsn/plugin.py:740-929`）與播放 API（`dsn/api.py:515-572`）。
- 讀 IA353 的討論。Kodi 的維護者在 2019～2020 年為 Disney+ 加上 HLS Widevine 支援。
- 讀 CAST 的 HLS Widevine 規格。

### 2.2 查到什麼

取得播放網址：

1. 用片名的 deeplink 查播放動作（`getDeeplink`，`action=playback`），取 `resourceId`（`dsn/plugin.py:754-765`）。
2. POST `services.media.client.endpoints.mediaPayload.href`，網址中的 `{scenario}` 換成情境名稱（`dsn/api.py:568-571`）。
3. 回應的 `stream.sources[0].complete.url` 是 HLS 主播放清單（master playlist）的網址（`dsn/plugin.py:844`）。

播放 API 的請求（`dsn/api.py:515-566`）：

| 欄位 | SG 的值 | 意思 |
|---|---|---|
| `playbackId` | 步驟 1 的 `resourceId` | 要播的內容 |
| `playback.attributes.codecs` | 預設 `supportsMultiCodecMaster: false`，選用 `video: [h264, h265]` | 影片編碼 |
| `playback.attributes.resolution.max` | 不是 L1 時為 `["1280x720"]` | 解析度上限（第 5 節） |
| `playback.attributes.videoRanges` | 只有 L1 才加 `HDR10`、`DOLBY_VISION` | HDR |
| `playback.attributes.audioTypes` | 選用 `ATMOS`、`DTS_X` | 音訊格式 |
| `playback.attributes.assetInsertionStrategy` | `SGAI` | 廣告插入方式（2.5 節） |
| `playback.tracking.playbackSessionId` | 程式產生的 UUID | 進度回報用 |

- header 要加 `accept: application/vnd.media-service+json` 與 `x-dss-feature-filtering: true`（`dsn/api.py:517`）。
- 情境名稱：L1 用 `ctr-high`，L3 用 `ctr-regular`（`dsn/api.py:568`）。**[SG 特有]**
- IA353（2020-04-08 的留言）的播放清單檔名是 `regular-ctr-sw-<uuid>.m3u8`。所以 2020 年的 L3 軟體解密情境也叫 `regular-ctr-sw`。

播放清單結構（IA353、CAST）：

| 項目 | 內容 | 來源 |
|---|---|---|
| 主播放清單 | `#EXT-X-SESSION-KEY` 帶 Widevine PSSH | IA353 開頭的文章 |
| 各軌播放清單 | 每軌各有 `#EXT-X-KEY` | IA353（「Disney has both」） |
| 加密方法 | `METHOD=SAMPLE-AES-CTR` | IA353 |
| Widevine 識別 | `KEYFORMAT="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"` | IA353、CAST |
| PSSH | `URI="data:text/plain;base64,<PSSH box>"` | IA353、CAST |
| 分段 | MP4（fMP4）。TS 不支援 Widevine | IA353（2019-12-05 的留言） |

音訊與字幕：

- SG 用 `SUBTITLES` 群組的 `FORCED` 屬性分辨強制字幕（SGM `script.module.slyguy/resources/lib/proxy.py:1341-1344`）。
- SG 註解寫：字幕關閉時，服務用「強制字幕」顯示外語對白，例如英語音訊用 `en--forced`（`dsn/plugin.py:856-857`）。
- 口述影像音軌用 `CHARACTERISTICS="public.accessibility.describes-video"` 標示（SGM `script.module.slyguy/resources/lib/proxy.py:1299`）。
- 預設的音訊格式是 AAC。`ATMOS` 要另外要求（`dsn/api.py:538-544`）。
- **[不確定]** 字幕的檔案格式。SG 的 HLS 部分交給 inputstream.adaptive 處理，沒有 Disney+ 專用的字幕程式。依 HLS 規格與業界慣例，可能是分段的 WebVTT。T4 確認。
- **[不確定]** 音訊的編碼種類與位元率（AAC 立體聲之外是否有 E-AC-3）。T4 確認。

### 2.3 本專案現有的能力

| 項目 | 現況 | 來源 |
|---|---|---|
| 播放清單格式 | 只有 DASH 與 Netflix manifest，沒有 HLS | `rg -i 'm3u8|hls' src` 0 筆 |
| 分段 | 單一 fMP4 檔，用 sidx 找 fragment，用 HTTP Range 下載 | `src/nfsource.rs:334-340`，`src/engine.rs:342-346` |
| fMP4 解析 | 已讀 `schm`、`tenc` 的模式與 pattern | `src/mp4.rs:132-149` |
| 影片 | H.264，經 CDM `DecryptAndDecodeFrame` | `src/engine.rs:1932-1942` |
| 音訊 | AAC，CDM 解密後用 libavcodec 解碼 | `src/audio.rs:27-40`，`src/engine.rs:2098-2106` |
| 字幕 | WebVTT 解析器，含 HLS 的 `X-TIMESTAMP-MAP` | `src/subs/tests.rs:34` |

### 2.4 engine 要改的部分

1. 新增 HLS 播放清單解析模組（例如 `src/hls.rs`）。讀主播放清單的 `EXT-X-STREAM-INF`、`EXT-X-MEDIA`、`EXT-X-SESSION-KEY`。讀各軌的 `EXT-X-MAP`、`EXTINF`、`EXT-X-KEY`、`EXT-X-BYTERANGE`、`EXT-X-DISCONTINUITY`。
2. engine 的 `Track`（`src/nfsource.rs:337-340`）目前是「1 個網址加 sidx」。改成 2 種來源：sidx 檔，或分段清單（init 分段網址加各分段的網址與長度）。
3. 跳轉表（`src/seek_index.rs`）改成可以由 `EXTINF` 的時間建立。跳轉的目標是分段開頭（REQ-DSN-012 已經寫明）。
4. 每個分段開頭有 `moof`。現有的 fragment 解析可以沿用。
5. 選軌：只選 `avc1` 的影片軌，與 AAC 音訊軌。解析度上限依第 5 節。
6. 字幕：下載 `SUBTITLES` 群組的分段，合併後交給現有的 WebVTT 解析器。
7. `EXT-X-DISCONTINUITY`：時間軸會重設。engine 要依分段的 `tfdt` 或 `EXTINF` 累計時間（2.5 節）。

### 2.5 廣告與 SGAI

- SG 的請求帶 `assetInsertionStrategy: SGAI`（`dsn/api.py:529`）。SGAI 是伺服器指示、用戶端插入的廣告。
- SG 用 `DISNEY_PLUS_NO_ADS` 權益判斷是否為廣告方案（`dsn/api.py:356`）。
- 廣告方案的播放清單結構不在 SG 中。**[不確定]**
- lead 決定 54：SSAI 廣告照原樣播放。SGAI 要用戶端另外下載並插入廣告，engine 沒有這個功能。
- 替代做法：D1 先只支援無廣告方案。廣告方案的帳號顯示「不支援」，不跳過廣告。

### 2.6 不確定的部分

- 網頁用戶端的情境名稱（T2）。
- 字幕與音訊的實際格式（T4）。
- 片頭有沒有 `EXT-X-DISCONTINUITY`（例如片商標誌短片）（T4）。

---

## 3. 加密

**結論：可行。** 本機 CDM 的 `DecryptAndDecodeFrame` 支援 `cenc` 與 `cbcs`。Disney+ 給 L3 的情境是 `ctr`（`cenc`）。本專案的 `cbcs` 路徑沒有實測過，D1 前用公開的 `cbcs` 測試內容驗證（T5）。不需要「只解密」的影片路徑。

### 3.1 怎麼查

- 讀本機 CDM 的 manifest（CDMM）。
- 讀 CDM 介面標頭 `cdm/include/content_decryption_module.h` 與 shim `cdm/shim.cpp`。
- 讀 `src/cdm.rs`、`src/mp4.rs`、`src/engine.rs` 的 `cbcs` 程式。
- 讀 SG 的情境名稱與 IA353、CAST 的加密方法。

### 3.2 查到什麼

本機 CDM（CDMM）：

| 欄位 | 值 |
|---|---|
| `version` | `4.10.3112.0` |
| `x-cdm-interface-versions` | `10` |
| `x-cdm-codecs` | `vp8,vp09,avc1,av01` |
| `x-cdm-supported-encryption-schemes` | `cenc`、`cbcs` |

- CDM 介面 10 的 `EncryptionScheme` 有 `kCenc` 與 `kCbcs`（`cdm/include/content_decryption_module.h:109-111`）。
- `DecryptAndDecodeFrame` 的輸入 `InputBuffer_2` 帶模式與 pattern。介面本身沒有限制模式（同一檔 864-865 行）。
- `InitializeVideoDecoder` 的設定也帶模式（`cdm/shim.cpp:257`）。
- `x-cdm-codecs` 沒有 HEVC。所以 Disney+ 只能要求 H.264（播放請求不加 `h265`）。

本專案的 `cbcs` 程式：

| 位置 | 內容 |
|---|---|
| `cdm/shim.cpp:31`、`212-219`、`295-302` | 模式 2 是 `cbcs`，pattern 傳給 CDM |
| `src/cdm.rs:43-46` | `Scheme::Cbcs { crypt, skip }` |
| `src/cdm.rs:382-394` | `init_video_h264` 帶 `cbcs` 旗標 |
| `src/cdm.rs:408-445` | `decode` 把 `Cbcs` 轉成模式 2 與 pattern |
| `src/mp4.rs:132-149` | 讀 `schm`，從 `tenc` 讀 pattern 與固定 IV |
| `src/mp4.rs:325-326` | 樣本沒有 IV 時，用 `tenc` 的固定 IV（`cbcs` 常用） |
| `src/engine.rs:1938-1939`、`2028-2032` | 影片依 `schm` 選模式 |
| `src/engine.rs:2101-2105` | 音訊依 `schm` 選模式，走 CDM `Decrypt` |

- 影片：整條路徑已經接好 `cbcs`。影片只走 `DecryptAndDecodeFrame`，不走只解密。
- 音訊：CDM `Decrypt` 解密後，再用 libavcodec 解碼。這是現有 Netflix 的做法，沒有改變。硬界線禁止的是「影片」的只解密路徑。
- 測試紀錄：Netflix 的 H.264 是 `cenc`（`docs/player/msl.md:582`）。Sintel 與 Angel One 測試內容也是 `cenc`。所以 `cbcs` 路徑從來沒有實際播過。**[不確定]**

Disney+ 的模式：

- HLS 的 `METHOD=SAMPLE-AES-CTR` 代表 `cenc`。`METHOD=SAMPLE-AES` 代表 `cbcs`（CAST）。
- IA353 的 Disney+ 播放清單用 `SAMPLE-AES-CTR`。
- SG 在 2026-12 的版本仍用 `ctr-regular` 與 `ctr-high` 情境（`dsn/api.py:568`）。
- 所以 L3 用戶端目前可以取得 `cenc` 的串流。**[不確定]** 網頁用戶端的情境名稱是否也是 `ctr`（T2）。

### 3.3 engine 要改的部分

- `cenc` 串流：CDM 與解密部分不用改。只要做 2.4 節的 HLS 部分。
- `cbcs` 串流（服務改用 `cbcs` 時）：
  1. 用公開的 `cbcs` Widevine 測試內容驗證現有路徑（T5）。
  2. 候選內容：SHAKA 的「Multi-DRM (CBCS), multi-key」（`assets.js:936-948`）。這是 Axinom 的 H.264 1080p CMAF 測試內容。它的 license 伺服器要帶 Axinom 公開的測試 token，設定在同一段的 `setExtraConfig`。
  3. 驗證方式：`tools/headless.sh` 加 `test-video`，看 `DecryptAndDecodeFrame` 有沒有輸出畫面。
  4. 如果 CDM 對 `cbcs` 的 `DecryptAndDecodeFrame` 回傳錯誤，判定 `cbcs` 串流不可行。不改用只解密的影片路徑。

### 3.4 不確定的部分

- 網頁用戶端拿到的是 `cenc` 還是 `cbcs`（T2）。
- 現有 `cbcs` 路徑的實際結果（T5）。

---

## 4. license

**結論：有條件可行。** 請求是原始的 Widevine challenge，回應是原始的 license。條件是 release 機制要實測（T6）。

### 4.1 怎麼查

讀 SG 的播放流程與 SGM 的 `Widevine` 類別。

### 4.2 查到什麼

| 項目 | 內容 | 來源 |
|---|---|---|
| 伺服器網址 | SDK 設定檔的 `services.drm.client.endpoints.widevineLicense.href` | `dsn/plugin.py:845` |
| 直播網址 | `widevineLinearLicense`（本專案不用） | `dsn/plugin.py:842` |
| 請求 | POST，本文是 CDM 產生的原始 challenge，`Content-Type: application/octet-stream` | SGM `slym/inputstream.py:119-133`（預設 `challenge='R{SSM}'`） |
| 回應 | 原始的 license，不包 JSON | 同上（`response=''`） |
| header | 與 API 請求相同：`Authorization`（access token）、`x-bamsdk-*`、User-Agent | `dsn/plugin.py:732-733` |
| 服務憑證 | SG 沒有設定 `server_certificate` | `dsn/plugin.py:746-751` |
| PSSH | 播放清單的 `EXT-X-SESSION-KEY` 或 `EXT-X-KEY` 的 `URI` | 第 2 節 |

- IA353（2019-12-05）的 license 網址是 `global.edge.bamgrid.com` 的 `/widevine/v1/obtain-license`。現在的網址由設定檔決定，不寫死。
- 本專案的 `LicenseProvider` trait（`src/nfsource.rs:325-332`）有 `license` 與 `release`。Disney+ 的實作：
  - `license`：產生 challenge，POST，`Cdm::update`。
  - `release`：見 4.3 節。

### 4.3 release

- SG 沒有任何 release 請求。播放結束時，SG 只停止進度回報（`dsn/plugin.py:900-925`）。
- 播放 API 的 `playbackSessionId` 與進度事件（`dsn/progress.py:10-12` 的 `startup`、`event`、`heartbeat`）綁定同一次播放。
- 推論：服務可能用「播放工作階段的心跳」計算同時播放的名額，不是用 license。**[不確定]**
- REQ-DSN-013 要求 log 有 `license released`。替代做法：
  1. engine 結束時，CDM 關閉工作階段（`CloseSession`）。
  2. 送出結束播放的事件（如果 T6 證明有作用）。
  3. log 寫 `license released`。
- T6 用 4 個同時播放驗證：結束後立刻重播，不出現名額錯誤。

### 4.4 不確定的部分

- 是否有 license release 端點（T6）。
- license 的期限與續期。SG 沒有處理續期，2 小時以上的影片是否要續期不明（T7）。
- 網頁用戶端是否使用服務憑證（privacy mode）（T1）。

---

## 5. 解析度

**結論：要實測。** 依公開資料，網頁用戶端在電腦瀏覽器的上限是 720p。Linux 上有 480p 的使用者回報。本專案照服務給的規格播放（lead 決定 56）。

### 5.1 怎麼查

- 讀 SG 的播放請求。
- 搜尋第三方的網頁。沒有開 Disney+ 的網域（說明中心也是 Disney+ 網域）。

### 5.2 查到什麼

- SG 判斷 CDM 不是 L1 時，請求加 `resolution.max = ["1280x720"]`（`dsn/api.py:561-562`）。L1 判斷在 `slym/settings/__init__.py:58-75`。
- 桌面 Linux 的 Chrome 只有 Widevine L3。
- 第三方整理（https://www.starryhope.com/chromebooks/netflix-chromebook-streaming-caps/）：Disney+ 的電腦瀏覽器上限是 720p。
- 使用者回報（https://linustechtips.com/topic/1640895-disney-intentionally-limits-linux-browsers-to-480p-confirmed-by-support-my-investigation/，2026-07）：
  - Fedora 的 Chrome 與 Brave 只拿到 854×480。
  - 播放 API 的回應寫 `1280x720`。
  - 客服說 Linux 瀏覽器的限制是刻意的。
  - 本文件沒有讀到原文（網站回傳 HTTP 403）。內容取自搜尋結果的摘要。**[不確定]**

### 5.3 判斷方式

1. 播放請求的 `resolution.max` 不超過服務給網頁用戶端的值。不另外要求較高的解析度。
2. 從主播放清單的 `EXT-X-STREAM-INF:RESOLUTION` 選最高的 `avc1` 變體。
3. log 印出 init 分段 `avc1` 的寬與高（engine 現有的 `video WxH` 行，`src/engine.rs:1940`）。
4. qa 依 REQ-DSN-011 記錄實際值。

### 5.4 不確定的部分

- Linux 實際是 720p 還是 480p（T8）。
- 結果只影響 REQ-DSN-011 的預期值，不影響可行性。

---

## 6. 目錄 API

**結論：可行。** 首頁、詳細資料、季與集、搜尋、繼續觀看、海報都有對應的端點。條件是 T1 確認網頁用戶端的端點相同。

### 6.1 怎麼查

讀 SG 的 `dsn/api.py:353-466` 與 `dsn/plugin.py` 的清單函式。

### 6.2 查到什麼

共通：

- 端點在 SDK 設定檔的 `services.explore.client.endpoints.<名稱>.href`。版本 `v1.10`（`dsn/constants.py:4`）。
- 網址範本的參數由程式填入（`dsn/api.py:353-371`）：

| 參數 | 值 | 來源 |
|---|---|---|
| `apiVersion` | `5.1` | 固定 |
| `region` | `activeSession.portabilityLocation.countryCode`，沒有時用 `location.countryCode` | 帳號查詢（6.3 節） |
| `impliedMaturityRating` | `activeSession.preferredMaturityRating.impliedMaturityRating`，沒有時用 1850 | 同上 |
| `kidsModeEnabled` | 目前設定檔的 `kidsModeEnabled` | 同上 |
| `appLanguage` | 目前設定檔的 `appLanguage`，沒有時用 `en-US` | 同上 |
| `partner` | `disney` | 固定 |

- 所有請求是 GET，header 帶 access token（`dsn/api.py:289-293`）。

各功能：

| 功能 | 端點名稱 | 參數 | 回應路徑 | 來源 |
|---|---|---|---|---|
| 首頁各排 | `getDeeplink`（`refId=home`），再 `getPage` | `limit`、`enhancedContainersLimit` | `data.page.containers` | `dsn/plugin.py:63-65`、`82-87`，`dsn/api.py:411-429` |
| 整排片名 | `getSet` | `setId`、`limit`、`offset` | `data.set`，`pagination.hasMore` | `dsn/api.py:431-438` |
| 詳細資料 | `getPage`（`pageId=entity-<id>`） | 同上 | `data.page` | `dsn/plugin.py:783` |
| 季清單 | `getPage` 的 `containers[0].seasons` | 無 | 每季的 `id` | `dsn/plugin.py:790-797` |
| 集清單 | `getSeason` | `seasonId`、`limit`、`offset` | `data.season.items` | `dsn/api.py:440-447` |
| 搜尋 | `search` | `query` | `data.page.containers[0]` | `dsn/api.py:449-455`，`dsn/plugin.py:148-150` |
| 繼續觀看 | `getSet`（固定 `setId`） | 同整排 | 同整排 | `dsn/constants.py:18`，`dsn/plugin.py:99-103` |
| 觀看進度 | `getUserState`（POST `pids`） | 片名 id 清單 | `data.entityStates` | `dsn/api.py:401-409` |
| 下一集 | `getUpNext` | `contentId` | `data.upNext.items` | `dsn/api.py:457-462` |
| 播放資訊 | `getPlayerExperience` | `availId` | `data.playerExperience` | `dsn/api.py:464-466` |

- 繼續觀看的 `setId` 是固定的 UUID（`dsn/constants.py:18`）。**[不確定]** 這個值是否和網頁用戶端相同（T9）。
- 片名 id 是字串（deeplink id，例如 `entity-<uuid>`）。這符合 plan.md 第 4 節 `TitleKey.id: String` 的設計。

海報：

- 圖片網址由 `imageId` 組成，主機是 `disney.images.edge.bamgrid.com`，路徑 `/ripcut-delivery/v2/variant/disney/<imageId>`（`dsn/plugin.py:638-639`）。
- 圖片種類在 `visuals.artwork.standard`，另有 `tile`、`hero` 等（`dsn/plugin.py:619-636`）。
- **[不確定]** 圖片下載要不要 token，與尺寸參數的寫法（T9）。

進度回報：

- SG 把進度事件包成信封，POST 到 `services.httpEnvelope.client.endpoints.send.href`（`dsn/api.py:574-592`）。
- 事件類型是 `startup`、`event`、`heartbeat`，每 30 秒 1 次（`dsn/progress.py:8-12`）。
- SG 的註解寫：缺少某些欄位時，伺服器回應成功但不儲存進度（`dsn/progress.py:56-60`）。
- 這些欄位描述 Android TV 裝置 **[SG 特有]**。網頁用戶端的欄位要另外確認（T10）。

### 6.3 不確定的部分

- 網頁用戶端的 explore 端點與版本（T1）。
- 繼續觀看的 `setId`、海報的認證（T9）。
- 進度回報的欄位（T10）。進度回報不是播放的必要條件，可以晚於 D1 做。

---

## 7. 同時播放名額與錯誤碼

**結論：要實測。** 第三方資料寫 4 個同時播放，名額已滿是錯誤碼 75。服務回應的實際錯誤碼字串不在 SG 中。

### 7.1 怎麼查

- 讀 SG 的錯誤處理（`dsn/api.py:22-26`、`263-287`）。
- 搜尋第三方網頁。沒有開 Disney+ 的網域。

### 7.2 查到什麼

| 錯誤 | 使用者看到的碼 | 服務回應的碼 | 來源 |
|---|---|---|---|
| 名額已滿 | 75（部分來源也列 13） | **[不確定]** | https://isitdownrightnow.app/services/disney-plus/errors/75/ 、https://www.cabletv.com/disney-plus/not-working |
| 沒有權益（未訂閱、方案不含） | 無 | `not-entitled` | `dsn/api.py:23` |
| 帳號密碼錯誤 | 無 | `idp.error.identity.bad-credentials` | `dsn/api.py:24` |
| PIN 錯誤 | 無 | `account.profile.pin.invalid` | `dsn/api.py:25` |
| 地區限制 | **[不確定]** | **[不確定]** | 無 |
| 登入失效 | **[不確定]** | **[不確定]** | 無 |

- 名額：第三方資料寫每個帳號 4 個同時播放（https://www.bingegauge.com/disney-error-75-streaming-on-maximum-number-of-devices/）。部分資料寫「依方案」。**[不確定]**
- 錯誤 75 的訊息要使用者停止其他裝置的播放。
- 錯誤在 GraphQL 的 `errors[0].extensions.code`，或 JSON 的 `errors[0].code`，或 `error_code`（`dsn/api.py:263-287`）。
- 播放 API 與 license 伺服器的錯誤格式不在 SG 中。**[不確定]**

### 7.3 給 M4 租約工具的建議

- `nflease.py` 每個服務各自計算。Disney+ 的名額設成 1（本專案同一時間只播一部），和 Netflix 相同。
- 名額上限以服務為準。工具不依第三方的「4 個」放寬。
- REQ-DSN-014 的 3 種錯誤（`quota`、`region`、`auth`）先用 `NFVIEW_FAKE_LICENSE_ERR` 注入。真實的錯誤碼字串在 T11 取得後，寫進對照表。

### 7.4 不確定的部分

- 3 種錯誤的實際回應碼與 HTTP 狀態碼（T11）。
- 名額是否依方案不同（T11）。

---

## 8. 設定檔 API

**結論：可行。** 列出、切換、PIN 都在 GraphQL 中，切換後服務回傳新的 token。

### 8.1 怎麼查

讀 SG 的 `dsn/api.py:295-330`、`dsn/plugin.py:1013-1060`、`dsn/queries.py:3-4`。

### 8.2 查到什麼

列出：

- GraphQL `EntitledGraphMeQuery`（`dsn/api.py:295-308`，`dsn/queries.py:4`）。
- 回應 `data.me.account.profiles` 是設定檔清單。`data.me.account.activeProfile.id` 是目前的設定檔。
- 每個設定檔的欄位：

| 欄位 | 意思 |
|---|---|
| `id` | 設定檔 id（字串） |
| `name` | 名稱 |
| `attributes.parentalControls.isPinProtected` | 有沒有 PIN |
| `attributes.kidsModeEnabled` | 是否兒童模式 |
| `attributes.isDefault` | 是否為主設定檔 |
| `attributes.avatar.id` | 頭像 id（介面可以不用） |
| `attributes.languagePreferences` | 介面、音訊、字幕語言 |
| `maturityRating` | 分級上限 |

- 同一個回應的 `activeSession` 有目錄 API 要用的地區與分級（6.2 節）。

切換：

- GraphQL `switchProfile`，變數 `input.profileId`（`dsn/api.py:310-330`，`dsn/queries.py:3`）。
- 有 PIN 時，加 `input.entryPin`（字串）（`dsn/api.py:323-324`）。
- 回應的 `extensions.sdk.token` 有新的 access token 與 refresh token。SG 覆寫舊的 token（`dsn/api.py:329`）。
- 所以 token 屬於設定檔。切換後所有請求（目錄、播放、license）都用新的 token。
- SG 切換後清空所有快取（`dsn/api.py:330`）。

PIN：

- PIN 錯誤時，錯誤碼是 `account.profile.pin.invalid`（`dsn/api.py:25`）。
- SG 用遮蔽輸入框取得 PIN（`dsn/plugin.py:1046-1051`）。這和 plan.md 8.3 節的做法相同。
- PIN 只放在 `switchProfile` 請求的記憶體中，送出後清除。

和 plan.md 8.3 節共用選單的對應：

| 共用選單的方法 | Disney+ 的實作 |
|---|---|
| 列出設定檔 | `EntitledGraphMeQuery` 的 `account.profiles` |
| 切換設定檔 | `switchProfile`，有 PIN 時加 `entryPin`，再存新的 token |
| 記住選擇 | `services.json` 的 `disney.profile` 存 `id` |

### 8.3 不確定的部分

- 切換是否影響同一帳號其他裝置的目前設定檔。token 屬於這次登入，推論不影響。**[不確定]**（T12）
- 網頁用戶端的 GraphQL 欄位是否和 SG 相同（T1）。

---

## 9. 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. 登入與 token | 有條件可行 | 用網頁用戶端的 SDK 設定與 API 金鑰。不可以用 SG 的 Android TV 值 | T1、T3 |
| 2. 串流格式 | 有條件可行 | engine 要加 HLS 解析與分段下載。只支援無廣告方案 | T2、T4 |
| 3. 加密 | 可行 | CDM 支援 `cenc` 與 `cbcs` 的 `DecryptAndDecodeFrame`。L3 情境是 `ctr`。`cbcs` 路徑用公開內容驗證 | T2、T5 |
| 4. license | 有條件可行 | 原始 challenge 與 license。release 機制不明 | T6、T7 |
| 5. 解析度 | 要實測 | 上限 720p，Linux 可能 480p | T8 |
| 6. 目錄 API | 可行 | 端點與欄位齊全。繼續觀看與海報細節要確認 | T9、T10 |
| 7. 名額與錯誤碼 | 要實測 | 錯誤 75 與 4 個名額來自第三方。回應碼不明 | T11 |
| 8. 設定檔 API | 可行 | `EntitledGraphMeQuery`、`switchProfile`、`entryPin` | T12 |
| 整體 | 有條件可行 | 不需要只解密的影片路徑。不需要偽造身分。主要工作是 HLS 與網頁用戶端的協定確認 | |

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| SG 的 Android TV 身分 | 照用就違反 lead 決定 56 | 只用網頁用戶端的值（T1）。網頁用戶端的協定和 SG 差異太大時，D1 依網頁用戶端重新整理端點 |
| 網頁用戶端拿到 `cbcs` | 現有 `cbcs` 路徑沒有實測 | T5 用公開內容驗證。如果 CDM 拒絕，判定這類串流不可行，不改用只解密 |
| 廣告方案（SGAI） | engine 不會插入廣告 | D1 只支援無廣告方案。廣告方案顯示「不支援」 |
| license release 不明 | 名額可能在播放結束後仍占用 | 結束時關閉 CDM 工作階段並送結束事件。T6 驗證 |
| Linux 480p | 畫質低於預期 | 不處理。照服務給的規格播放 |
| HEVC、HDR、Atmos | 本機 CDM 沒有 HEVC，L3 沒有 HDR | 播放請求只要 H.264 與 AAC |
| 字幕格式不明 | 可能不是 WebVTT | T4 確認。如果是其他格式，D1 另開字幕任務 |
| 協定變動 | SG 每月更新多次（zip 版本 0.20.30～0.20.34） | 端點一律從 SDK 設定檔取得，不寫死網址 |
| 帳號安全 | 非官方用戶端可能觸發帳號的安全檢查 | 請求頻率不超過網頁用戶端。qa 用使用者同意的帳號實測 |

---

## 11. 和 Netflix 實作的差異

| 部分 | 可以共用 | 要新寫 |
|---|---|---|
| CDM（`src/cdm.rs`、`cdm/shim.cpp`） | 全部。`cenc` 與 `cbcs` 都已接好 | 無 |
| 影片與音訊解碼（`src/engine.rs` 的解碼部分、`src/audio.rs`） | 全部 | 無 |
| fMP4 解析（`src/mp4.rs`） | 全部 | 無 |
| 分段下載與跳轉（`src/engine.rs`、`src/seek_index.rs`） | 下載、重試、緩衝的架構 | HLS 分段清單來源（2.4 節） |
| 播放清單 | 無 | HLS 解析（`src/hls.rs`） |
| license（`LicenseProvider`，`src/nfsource.rs:325-332`） | trait | Disney+ 的 `license` 與 `release` |
| 登入 | 「使用者在終端機輸入」的模式 | BAM SDK 的 GraphQL 登入與 token 換新 |
| MSL（`src/msl.rs`） | 無。Disney+ 沒有 MSL | 無 |
| 目錄（`src/browse.rs` 的 `Source` trait） | trait、畫面、快取規則 | Disney+ 的 `Source` 實作（explore API） |
| 設定檔選單（plan.md 第 8 節） | 選單畫面 | Disney+ 的列出與切換 |
| 字幕（`src/subs.rs`、`src/subs_render.rs`） | WebVTT 解析與繪製 | HLS 字幕分段的下載與合併 |
| 進度回報（`src/playreport.rs`） | 回報時機 | Disney+ 的事件格式（T10） |
| 錯誤訊息 | E123 類的中文訊息架構 | Disney+ 錯誤碼對照（T11） |

---

## 12. 要使用者帳號實測的項目

帳號由 coordinator 處理。實測只由 qa 執行，用 Disney+ 自己的租約（M4）。同一時間只播一部。不記錄 token、cookie、email、PIN 的值。

T1 不需要帳號，只需要開網頁用戶端的登入頁。T1 仍然會送請求到 Disney+ 的網域，所以列在這裡，由 lead 安排。

| 編號 | 前提 | 要確認什麼 | 步驟 | 預期結果 |
|---|---|---|---|---|
| T1 | 無 | 網頁用戶端的 SDK 設定與 API 金鑰 | 1. 在 Linux 的 Chrome 開 Disney+ 網頁版的登入頁。2. 用 DevTools「Network」分頁篩選 `bam-sdk` 與 `graph`。3. 記下設定檔網址的路徑、`x-bamsdk-*` header 的名稱、`registerDevice` 的欄位名稱 | 設定檔網址含 `browser`。不記錄 API 金鑰與 token 的值，只記錄它們放在哪個 header |
| T2 | 帳號 | 網頁用戶端的播放情境與加密方法 | 1. 用 Chrome 播 1 部電影 30 秒。2. 在「Network」分頁找 `mediaPayload` 請求，記下網址中的情境名稱。3. 找主播放清單，記下 `EXT-X-SESSION-KEY` 的 `METHOD` | 情境名稱含 `ctr`，`METHOD=SAMPLE-AES-CTR`。如果是 `SAMPLE-AES`，T5 變成 D1 的前提 |
| T3 | D1 登入指令 | refresh token 的期限與失效錯誤碼 | 1. 執行 `omniplay login disney`。2. 第 2 天與第 8 天各執行 1 次目錄查詢。3. 在網頁版選「登出所有裝置」後再查詢 1 次 | 記下每次是否成功，與失效時的 `extensions.code` |
| T4 | T2 | 音訊、字幕、片頭的格式 | 在 T2 的播放中，記下主播放清單的 `EXT-X-MEDIA` 行（只記 `TYPE`、`CODECS`、`LANGUAGE`、`FORCED`），與 1 個字幕分段的開頭 10 行 | 音訊有 AAC。字幕開頭是 `WEBVTT`。記下片頭有沒有 `EXT-X-DISCONTINUITY` |
| T5 | 無（不需要帳號，開發測試） | 現有 `cbcs` 路徑 | 用 3.3 節的公開 `cbcs` 內容，執行 `tools/headless.sh ./target/release/nfview test-video` 的 `cbcs` 版本（D1 加入） | 60 秒內有畫面，log 沒有 `DecryptAndDecodeFrame status` 錯誤 |
| T6 | D1 播放 | release 與名額 | 1. 播放 60 秒後按 `Q`。2. 立刻再播同一部。3. 重複 5 次 | 5 次都能播放。如果第 N 次出現名額錯誤，記下 N 與等待多久才恢復 |
| T7 | D1 播放 | license 續期 | 播放 1 部 2 小時以上的電影到結束 | 中途沒有 license 錯誤。如果有，記下出現的時間 |
| T8 | D1 播放 | 解析度 | 播放 60 秒，看 log 的 `video WxH` | 記下寬與高（預期 1280×720 或 854×480） |
| T9 | D1 目錄 | 繼續觀看與海報 | 1. 印出繼續觀看排，和網頁版比較。2. 用 `curl -sI` 不帶 token 下載 1 張海報 | 前 5 個片名相同。海報回應 HTTP 200 或 401（記下結果） |
| T10 | D1 播放 | 進度回報 | 播放 1 部電影到 10:00 後停止。5 分鐘後看網頁版的繼續觀看 | 位置和 10:00 相差小於 30 秒 |
| T11 | D1 播放，第 2 個裝置 | 錯誤碼 | 1. 讓帳號在其他裝置同時播到名額上限。2. 用 nfview 播 1 部。3. 記下回應。地區限制與登入失效有機會時一併記錄 | 記下名額錯誤的 HTTP 狀態碼與錯誤碼字串，寫進 7.2 節 |
| T12 | D1 設定檔 | 切換的影響範圍 | 1. 在網頁版選設定檔 A。2. 在 nfview 切到設定檔 B。3. 重新整理網頁版 | 網頁版仍是設定檔 A |

---

## 13. 查證紀錄

- 本研究的網路請求只有：GitHub（`git clone` 與 `gh api`）、Google 開發者文件、第三方網頁、搜尋引擎。
- 沒有請求以下網域：Disney+ 的網站與說明中心、`bamgrid.com`、`dssott.com`。
- 用 REQ-DSN-003 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
