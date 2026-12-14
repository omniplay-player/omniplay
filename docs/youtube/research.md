# YouTube 播放可行性研究（R-youtube）

本文件回答 issue #120 的問題。範圍來自 lead 決定 66（`handoff/KICKOFF-lead.md` 第 1218 行起，主 tree `f480871`）。

- 第 1 節回答決定 66 Y3 的 6 項風險。
- 第 2 到 10 節回答 `docs/multiservice/plan.md` 第 3 節的 9 個問題。
- 第 11 節判定一般影片、租借、Premium 各自可不可行。
- 第 12 節列出要 lead 決定的事項。第 13 節列出要使用者帳號實測的項目。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到 YouTube 或 Google 的服務。沒有登入，沒有播放，沒有下載影片。本文件沒有 cookie、token、API 金鑰或內容金鑰的實際值。

每一項分成 4 段：結論、怎麼查、查到什麼、不確定的部分。格式參考 D0 的 `docs/disney/research.md`（分支 `D0`，`248ee07`）。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| YD | yt-dlp，https://github.com/yt-dlp/yt-dlp | commit `66f1f42f88c01399e4e80b415210c89b40ecd2a3`（2026-12-13） |
| YDW | yt-dlp wiki，https://github.com/yt-dlp/yt-dlp.wiki.git | commit `ee29d169f44e2185bf1e05419ba3d15864c0367e`（2026-09-27） |
| BG | BgUtils（BotGuard 與 PO token 的研究），https://github.com/LuanRT/BgUtils | commit `f842f8a14435a35800ff469d315bb1a7e6d7a64a`（2026-10-23） |
| GV | googlevideo（SABR 與 UMP），https://github.com/LuanRT/googlevideo | commit `407a418cf23d2a17fb82d32ca3b04a8bc0521bb0`（2026-12-08） |
| YJ | YouTube.js，https://github.com/LuanRT/YouTube.js | commit `0868d70cb47d48029cdffa6bc3e2b314c8601676`（2026-12-12） |
| NP | NewPipeExtractor，https://github.com/TeamNewPipe/NewPipeExtractor | commit `b1a9c830a68d44d7873e3cb69eb58de456906e8d`（2026-12-14） |
| IV | Invidious 的 `inv_sig_helper`，https://github.com/iv-org/inv_sig_helper | commit `dcda9f16ae748639cec652ed504809b60f149e71`（2025-07-23） |
| KD | Kodi 附加元件 plugin.video.youtube 的舊版，https://github.com/anxdpanic/plugin.video.youtube | tag `6.8.15`，commit `203da5c47c94a0494b7c41f24c4ccb7876311f36`（2021-06-19） |
| TOS | YouTube 服務條款的存檔（Open Terms Archive），https://github.com/OpenTermsArchive/pga-versions 的 `YouTube/Terms of Service.md` | commit `c4dbc1c6b6e3b2d463ee13b19079834b9ead3c53`（2025-10-03 記錄） |
| DEV | YouTube API Services 開發者政策的存檔，同一 repo 的 `YouTube/Developer Terms.md` | commit `f6c0626007fa3327efe6ba3e2ecf410ad0ffb64c`（2026-11-07 記錄） |
| CDMM | 本機 Chrome 的 `/opt/google/chrome/WidevineCdm/manifest.json` | CDM 4.10.3112.0 |
| 第三方 | 搜尋引擎結果的摘要（各節列出網址） | 各節列出 |

路徑簡寫：

| 簡寫 | 完整路徑 |
|---|---|
| `yt/` | YD 的 `yt_dlp/extractor/youtube/` |
| `jsc/` | YD 的 `yt_dlp/extractor/youtube/jsc/` |
| `npy/` | NP 的 `extractor/src/main/java/org/schabi/newpipe/extractor/services/youtube/` |
| `kd/` | KD 的 `resources/lib/youtube_plugin/` |

KD 是 2021 年的版本。它只用來說明租借影片的 license 格式。現行版本已經移除 license 的程式（KD 最新版 `f6dd995` 只在 `youtube/mpd.py:46` 略過有 `drmFamilies` 的格式）。

### 0.2 參考實作的身分與本專案的界線

YD 定義多種 innertube 用戶端身分（`yt/_base.py:97-430`）。其中大部分不是 Linux 上的 Chrome：

| YD 用戶端 | 宣稱的身分 | 來源 |
|---|---|---|
| `web_safari`、`web_embedded` | macOS 上的 Safari | `yt/_base.py:111-134` |
| `android`、`android_vr` | Android App、Oculus Quest 3 | `yt/_base.py:195-264` |
| `ios`、`ios_producer`、`visionos` | iPhone App、visionOS | `yt/_base.py:267-327` |
| `mweb` | iPad 上的 Safari | `yt/_base.py:330-360` |
| `tv`、`tv_downgraded`、`tv_samsung` | 電視（Cobalt、Tizen） | `yt/_base.py:361-406` |

- YD 沒有登入時的預設用戶端是 `tv_samsung` 與 `visionos`（`yt/_video.py:144`）。登入時是 `tv_downgraded` 與 `web`（`yt/_video.py:146-148`）。
- NP 播放用 `VISIONOS` 用戶端（`npy/ClientsConstants.java:37-45`）。`WEB` 用戶端只用來取資料。
- KD 6.8.15 用 Google 的裝置碼 OAuth 登入（`kd/youtube/client/login_client.py:212`）。這是電視類用戶端的登入方式。

本專案不採用這些身分。lead 決定 56 與 REQ-XPL-025 只允許網頁用戶端的身分，User-Agent 寫實際的瀏覽器家族與作業系統。本專案可以用的只有 `WEB` 用戶端（`clientName` 是 `WEB`，編號 1，`yt/_base.py:98-108`）。

### 0.3 標記

- **[不確定]**：原始碼或文件沒有直接證明。第 13 節有對應的實測項目。
- **[記錄，不採用]**：參考實作的做法違反硬界線。本文件只記錄事實。

---

## 1. 決定 66 Y3 的風險項目

### 1.1 Y3-1 身分

**結論：網頁用戶端的身分可以取得一般影片的串流，研究不停止。** 條件是用 `WEB` 用戶端與 Linux 上的 Chrome 的 User-Agent。這個身分只拿到 SABR 串流（1.3 節）。

怎麼查：讀 YD 的用戶端定義與格式處理，讀 YDW 的 PO token 表。

查到什麼：

- `WEB` 用戶端回應的格式沒有網址，只有 SABR 串流。YD 遇到 `web` 時寫「YouTube is forcing SABR streaming for this client」，然後略過這些格式（`yt/_video.py:3683-3697`）。
- YDW 的表也寫 `web` 用戶端「Only SABR formats available」（`PO Token Guide.md:48`）。
- `web_safari` 用 macOS 的 Safari User-Agent，可以拿到 HLS 格式（`yt/_base.py:109-122`）。本專案在 Linux 上執行，不可以宣稱 macOS 或 Safari。所以 HLS 這條路不能用。
- GV 與 YJ 用 `WEB` 用戶端播放 SABR 串流（GV `examples/downloader/utils/sabr-stream-factory.ts:116-145`）。所以網頁身分加上 SABR 可以取得影音資料。
- `clientVersion` 這類欄位要從網頁的 `ytcfg` 取得，不寫死。YD 從網頁讀 `ytcfg`（`yt/_base.py:981-983`）。

不確定的部分：

- GV 範例的 User-Agent 來自 BG 的常數，不一定是 Linux 上的 Chrome。網頁身分在 Linux 的 Chrome User-Agent 下是否有不同待遇，要實測（T1）。**[不確定]**

### 1.2 Y3-2 網頁用戶端的證明機制（PO token 與 BotGuard）

**結論：一般影片要 PO token。Premium 帳號的影音串流可能不要 PO token，字幕仍要。** Premium 這一點是 **[不確定]**，理由見下表。PO token 由 BotGuard 產生。BotGuard 要在 JavaScript 環境執行服務下發的混淆程式。能不能用，由 lead 決定（第 12 節 L1）。

怎麼查：讀 YD 的 PO token 規則、YDW 的 PO token 指南、BG 的研究說明、GV 的範例。

查到什麼：

| 項目 | 事實 | 來源 |
|---|---|---|
| 需要的場合 | `web` 用戶端的影音請求（GVS）與字幕都要 PO token | YDW `PO Token Guide.md:46-48` |
| Premium | Premium 訂閱者的 GVS 不要 PO token。**[不確定]**：YD 的 `web` 用戶端只拿到 SABR，而且 YD 略過 SABR 格式（`yt/_video.py:3683-3697`）。所以這條規則不一定適用於 SABR 的 `StreamProtectionStatus` 檢查（T13） | YD `yt/_base.py:71-84`（`not_required_for_premium=True`），YDW `PO Token Guide.md:61` |
| Premium 的字幕 | Premium 帳號的字幕仍要 PO token | YD `yt/_base.py:91-93`，`yt/_video.py:147` |
| 綁定 | 網頁的 PO token 綁定影片 ID，每部影片要產生新的 | YDW `PO Token Guide.md:71`、`102`，BG `README.md:282` |
| 來源平台 | 網頁的 PO token 由 BotGuard 產生，不能用在 Android 或 iOS | YDW `PO Token Guide.md:100` |
| 沒有 token 的後果 | HTTP 403，或帳號、IP 遭封鎖 | YDW `PO Token Guide.md:25` |
| 串流中的檢查 | 每個 UMP 回應有 `StreamProtectionStatus`。狀態 2：可以先用冷啟動 token 取 1～2 MB。狀態 3：沒有有效 token 就不能繼續 | BG `README.md:284-288`，GV `src/core/SabrStream.ts:804-834` |
| 冷啟動 token | 用簡單的 XOR 產生，只能撐到真的 token 產生。本專案不自行產生冷啟動 token。**[記錄，不採用]** | BG `README.md:292` |

BotGuard 產生 PO token 的步驟（BG `README.md:30-278`）：

1. 取得 BotGuard 的直譯器 JavaScript 與位元組碼程式。來源是網頁內嵌資料、innertube 的 attestation 端點，或 Google 的 Web Anti-Abuse API（`jnn-pa.googleapis.com`）。
2. 執行直譯器 JavaScript，再用它載入位元組碼程式（`README.md:106-165`）。
3. 呼叫 BotGuard 回傳的快照函式，取得 BotGuard 回應（`README.md:167-198`）。
4. 把 BotGuard 回應送到 Web Anti-Abuse API 的 `GenerateIT`，換成 integrity token（`README.md:202-244`）。
5. 用 integrity token 取得產生器，再用影片 ID 產生 PO token（`README.md:248-278`）。

要執行的程式與環境：

- BotGuard 是混淆的位元組碼虛擬機。它檢查執行環境。BG 寫明「不繞過 BotGuard，仍要一個通過它檢查的執行環境」（`README.md:18`）。
- BG 的 Node.js 範例用 JSDOM 模擬瀏覽器（GV `examples/downloader/utils/webpo-helper.ts:10-14`）。
- 同一範例把 canvas 的繪圖函式換成空函式，註解寫「stub to prevent botguard from throwing」（`webpo-helper.ts:32-60`）。這等於回報不實的環境資料給證明機制。**[記錄，不採用]**
- YDW 列出另一種做法：用真的瀏覽器開 YouTube 產生 PO token（`PO Token Guide.md:82-83`，外掛 `yt-dlp-getpot-wpc`）。
- BotGuard 的程式與端點由服務隨時更新。YDW 寫明這是持續變動的研究領域（`PO Token Guide.md:98`）。

不確定的部分：

- 在本專案程序內嵌真的瀏覽器引擎執行 BotGuard，結果是否通過檢查（T2）。**[不確定]**
- PO token 的有效期。YDW 寫可能短到 12 小時，也有回報說可以用幾個月（`PO Token Guide.md:104`）。**[不確定]**
- 租借影片的串流是否也檢查 PO token（T6）。**[不確定]**

### 1.3 Y3-3 串流網址（signature、`n` 參數、SABR）

**結論：要執行服務播放器 JavaScript 的一部分。** 範圍是 `n` 參數的轉換函式與 signature 的轉換函式。兩個函式都在 `base.js` 中。能不能用，由 lead 決定（第 12 節 L2）。

怎麼查：讀 YD 的 JS challenge 框架與解題程式、YJ 的 `Player.ts`、GV 的 SABR 範例、IV 的說明。

查到什麼：

播放器 JavaScript 的取得：

- YJ 從 `/iframe_api` 取得播放器 ID，再下載 `/s/player/<ID>/player_es6.vflset/en_US/base.js`（YJ `src/core/Player.ts:48-89`）。
- 播放請求要帶 `signatureTimestamp`。這個數字從 `base.js` 讀出，不用執行（YD `yt/_video.py:2783-2803`，YJ `Player.ts:91-121`）。

要執行的部分：

| 項目 | 事實 | 來源 |
|---|---|---|
| signature | 格式只有 `signatureCipher` 時，要用 `base.js` 的函式轉換 `s`，結果加到網址 | YD `yt/_video.py:3711-3722` |
| `n` 參數 | 網址的 `n` 要用 `base.js` 的函式轉換 | YJ `Player.ts:129-200` |
| SABR 網址 | GV 範例先用 YJ 的 `decipher` 處理 `serverAbrStreamingUrl`，再開始串流 | GV `sabr-stream-factory.ts:119` |
| YD 的做法 | 用外部 JavaScript 執行環境（Deno、Node、QuickJS、Bun）執行解題程式 | YDW `EJS.md:3-24` |
| YD 解題程式 | 解析整個 `base.js`，留下需要的宣告，加上 `n` 與 `sig` 的入口，再執行 | YD `jsc/_builtin/vendor/yt.solver.core.js:493-522`、`698-740` |
| 執行限制 | Deno 以受限權限執行，沒有檔案系統與網路存取 | YDW `EJS.md:53` |
| YJ 的做法 | 從 `base.js` 抽出 `n` 函式與相依的程式，再用 `Platform.shim.eval` 執行 | YJ `Player.ts:94-106`、`165` |
| IV 的做法 | Rust 服務，用 `rquickjs` 執行 `n` 與 `s` 的轉換 | IV `README.md:3-10`，`Cargo.toml:20-23` |

SABR（Server ABR）：

- SABR 是 YouTube 自訂的串流協定。用戶端送 protobuf 請求，伺服器回 UMP 格式的資料（GV `README.md:6`）。
- 請求內容包含緩衝範圍、選定的格式、`videoPlaybackUstreamerConfig`、用戶端資訊、PO token（GV `src/core/SabrStream.ts:918-955`）。
- 伺服器可以在回應中要求重新取得播放回應（`RELOAD_PLAYER_RESPONSE`）、轉址、跳轉（`SabrStream.ts:699-712`、`836-848`）。
- 協定沒有公開規格。GV 的 protobuf 定義來自反向工程（GV `protos/`）。所以服務改協定時，本專案要跟著改。
- YD 不支援 SABR，只略過這些格式（`yt/_video.py:3683-3697`）。NP 也還沒有 SABR（`npy/extractors/YoutubeStreamExtractor.java:1567-1573`）。

不確定的部分：

- SABR 網址不轉換 `n` 時，服務是限速還是拒絕（T3）。**[不確定]**
- `base.js` 的結構改變時，抽取函式的方式會失效。YD 每月更新解題程式，版本 0.9.0（YD `jsc/_builtin/vendor/_info.py:3`）。

### 1.4 Y3-4 加密狀態

**結論：一般影片與 Premium 的一般影片沒有加密。租借影片用 Widevine 加密。** 判斷訊號是播放回應的 `drmFamilies` 與 `licenseInfos`，加上分段的加密標示（本節「本專案的判斷方式」第 2 項）。租借影片的加密模式（`cenc` 或 `cbcs`）沒有公開資料。

怎麼查：讀 YD、YJ、KD 處理 DRM 的程式。讀 GV 的 protobuf 定義。

查到什麼：

| 訊號 | 位置 | 意思 | 來源 |
|---|---|---|---|
| `drmFamilies` | 播放回應每個格式的欄位 | 有值就是加密。值有 `WIDEVINE`、`PLAYREADY` | YD `yt/_video.py:3571-3579`，YJ `src/utils/DashManifest.tsx:68-77` |
| `drmTrackType` | 同上 | 加密軌的類型 | YJ `src/parser/classes/misc/Format.ts:179-183` |
| `licenseInfos` | 播放回應的 `streamingData` | license 伺服器的網址與 DRM 種類 | YD `yt/_video.py:4208-4209`，KD `kd/youtube/helper/video_info.py:904-923` |
| `sabr_license_constraint` | SABR 請求的 `ClientAbrState` | SABR 有 license 相關欄位 | GV `protos/video_streaming/client_abr_state.proto:46` |

- YD 遇到 `drmFamilies` 有值的格式，判定是 DRM 保護並略過（`yt/_video.py:3571-3579`）。只剩 `licenseInfos` 時回報 DRM（`yt/_video.py:4208-4209`）。YD 的測試清單有 1 部 DRM 影片，註解「DRM protected」（`yt/_video.py:839-841`）。
- YDW 寫 `tv` 用戶端沒有 cookie 時，所有格式都加密（`PO Token Guide.md:51`）。本專案不用 `tv` 用戶端，所以這一點不影響本專案。
- KD 6.8.15 把 `licenseInfos` 中 `drmFamily` 是 `WIDEVINE` 的網址當作 license 伺服器（`video_info.py:908-912`）。

本專案的判斷方式（照 lead 決定 54、REQ-CLR-001）：

1. 播放回應的任何格式有 `drmFamilies`，或 `streamingData` 有 `licenseInfos`，整部片走 CDM。
2. 分段有 `pssh`、`tenc`、`sinf`、`encv`、`enca`、`senc` 之一，整部片走 CDM。
3. 上面 2 項都沒有，才走 libav（`path=clear`）。

本機 CDM（CDMM）：

| 欄位 | 值 |
|---|---|
| `x-cdm-codecs` | `vp8,vp09,avc1,av01` |
| `x-cdm-supported-encryption-schemes` | `cenc`、`cbcs` |

本專案的 CDM 影片初始化只支援 H.264（`src/cdm.rs:382`，`init_video_h264`）。VP9 與 AV1 的 `DecryptAndDecodeFrame` 沒有接，也沒有測過。

不確定的部分：

- 租借影片的加密模式是 `cenc` 還是 `cbcs`（T5）。**[不確定]**
- 租借影片的影片編碼。如果只有 VP9 或 AV1，本專案要先接好 CDM 的 VP9 或 AV1 解碼（T5、T7）。**[不確定]**
- Premium 專屬的「1080p Premium」高位元率格式是否加密。YD 只把它當成一般格式並提高排序（`yt/_video.py:3616`、`3824-3826`）。沒有看到加密的證據（T8）。**[不確定]**
- license 伺服器是否要求 VMP。Linux 上的 Chrome 沒有 VMP（`docs/platforms/plan.md:39`）。所以預期 YouTube 對 Linux 不要求 VMP（T6）。**[不確定]**

### 1.5 Y3-5 廣告

**結論：YouTube 同時有用戶端插入與伺服器插入的廣告。** 照原樣播放兩種廣告的工作量很大。建議第 1 版只支援 Premium（沒有廣告），由 lead 決定（第 12 節 L3）。

怎麼查：讀 YD 的廣告等待邏輯，讀 GV 的 SABR 廣告欄位，用搜尋引擎查伺服器插入廣告的現況。

查到什麼：

用戶端插入：

- 播放回應有 `adPlacements` 與 `adSlots`。片頭廣告的內容是 `instreamVideoAdRenderer`（YD `yt/_video.py:3980-4015`）。
- 片頭廣告結束前，伺服器不給正片的影音資料。YD 讀出廣告長度，在下載前等待這段時間。可以略過的廣告，等待到可略過的時間（`yt/_video.py:3995-4015`，等待在 YD `yt_dlp/downloader/common.py:463-478`）。
- YD 只等待，沒有播放廣告，等於略過廣告。**[記錄，不採用]**
- YD 只有在使用者指定時才送 `adPlaybackContext`（`yt/_video.py:2795-2798`、`3045-3047`）。

伺服器插入（YouTube 稱為 SSAP）：

- SABR 回應有 `CUEPOINT_LIST`。內容是廣告插入點的時間範圍與長度（GV `src/core/SabrStream.ts:713-752`，`protos/video_streaming/cuepoint_info.proto`）。
- 用戶端在之後的 SABR 請求回報 `ssapPlaybackInfos`（GV `SabrStream.ts:918-944`）。
- 分段的中繼資料有 `Stitched-Video-Cpn`（GV `src/utils/EmsgSegmentMetadata.ts:163-164`）。
- 第三方網頁寫 YouTube 在網頁版測試或推出伺服器插入廣告。範圍各網頁說法不同（https://alternativeto.net/news/2024/6/youtube-is-testing-server-side-ad-injection-to-counteract-ad-blockers、https://www.superchargebrowser.com/library/best-youtube-ad-blockers-chrome-2026/）。**[不確定]**

照原樣播放要做的事：

1. 讀播放回應的 `adPlacements`、`adSlots`，取得每個廣告的影片 ID。
2. 用同一個 `WEB` 用戶端取得廣告影片的串流，在正片前或插入點播放。
3. 片頭廣告播完，才開始取正片的資料。
4. SABR 回應有 `CUEPOINT_LIST` 時，照伺服器給的分段順序播放，不略過插入的分段。
5. 照網頁播放器回報廣告事件。**[不確定]** 事件格式沒有在開源程式中找到。

Premium：

- 第三方網頁寫 Premium 沒有廣告（上面 2 個網址）。**[不確定]** 沒有讀到官方說明頁。
- 照 lead 決定 54，SSAI 要照原樣播放。Premium 沒有廣告，所以沒有這個問題。

不確定的部分：

- 伺服器插入廣告在台灣網頁版的實際範圍（T4）。**[不確定]**
- 廣告事件回報的格式。沒有回報時，服務是否停止播放（T4）。**[不確定]**

### 1.6 Y3-6 使用條款

**結論：服務條款限制自動化存取與繞過保護機制。** 本專案是否違反，由使用者判斷。本節只列事實與來源。

怎麼查：讀 Open Terms Archive 保存的服務條款與開發者政策。沒有開 YouTube 的網域。

查到什麼（TOS）：

| 條款 | 原文重點 | 行號 |
|---|---|---|
| 允許 | 個人、非商業的觀看與聆聽，與嵌入式播放器 | `Terms of Service.md:132` |
| 限制 1 | 不可存取、下載、修改服務或內容，除非服務明確允許、有書面同意或法律允許 | `:136` |
| 限制 2 | 不可規避、停用或干擾服務，包含安全功能與限制複製的功能 | `:137` |
| 限制 3 | 不可用自動化方式（機器人、爬蟲）存取服務，除非符合 robots.txt、有書面同意或法律允許 | `:138` |
| 限制 9 | 只可個人、非商業使用 | `:144` |
| 軟體授權 | 不可反向工程服務提供的軟體，除非法律禁止這個限制 | `:252` |

查到什麼（DEV，只適用使用 YouTube API Services 的 API 用戶端）：

| 條款 | 原文重點 | 行號 |
|---|---|---|
| III.E.1 | 不可下載、快取、儲存影音內容 | `Developer Terms.md:240-246` |
| 不可爬取 | 不可爬取 YouTube 的應用程式 | `:324` |
| III.I.5 | 不可修改、干擾、取代或封鎖 YouTube 的廣告 | `:417` |
| III.I.6、7 | 不可修改播放器，不可分離影片的音訊與影像 | `:418-419` |
| III.I.14 | 不可用 YouTube API Services 以外的技術取得影音內容 | `:426` |

- 第三方工具的說明也提醒帳號風險：「By using your account with yt-dlp, you run the risk of it being banned」（YDW `Extractors.md:13-14`）。

不確定的部分：

- TOS 存檔的內文寫「Effective as of January 5, 2022」，有德文版連結（`Terms of Service.md:4`、`458`）。這是歐盟地區的版本。台灣適用的版本是否相同，要使用者在瀏覽器開條款頁確認（T9）。**[不確定]**
- 「自動化方式」是否包含使用者手動操作的非官方播放器。條款沒有定義。由使用者判斷。

---

## 2. 登入與 token

**結論：有條件可行。** 可以比照 `nfplay login`，由使用者在 herdr pane 貼上瀏覽器的 cookie。條件是處理 cookie 輪替（2.3 節）。不能用帳號密碼登入。

### 2.1 怎麼查

讀 YD 的登入與 cookie 程式，讀 YDW 的 cookie 說明，讀本專案的 `src/netflix.rs:32-50`。

### 2.2 查到什麼

| 項目 | 事實 | 來源 |
|---|---|---|
| 密碼登入 | YD 不支援帳號密碼登入。OAuth 登入已移除 | YD `yt/_base.py:735-741` |
| 登入狀態 | 用 cookie 判斷。要有 `LOGIN_INFO`，加上 `SAPISID`、`__Secure-1PAPISID`、`__Secure-3PAPISID` 之一 | YD `yt/_base.py:810-862` |
| 請求認證 | innertube 請求的 `Authorization` header 是 `SAPISIDHASH`。內容是時間、cookie 值、來源網址的 SHA-1 | YD `yt/_base.py:791-805`、`826-847` |
| 訪客 ID | 請求帶 `X-Goog-Visitor-Id`，值來自網頁的 `VISITOR_DATA` | YD `yt/_base.py:978`、`1019` |
| 端點 | `https://www.youtube.com/youtubei/v1/<端點>` | YD `yt/_base.py:877-893` |

本專案的 Netflix 登入：`nfplay login` 讓使用者貼上 3 個 cookie，存到 `~/.config/nfplay/cookies.json`，權限 600（`src/netflix.rs:32-50`）。YouTube 可以用相同模式。

### 2.3 cookie 輪替

- YouTube 會在開著的瀏覽器分頁經常輪替帳號 cookie（YDW `Extractors.md:21`）。
- YDW 建議：用無痕視窗登入，只開 `robots.txt` 這一頁，匯出 cookie，然後關閉無痕視窗（`Extractors.md:24-27`）。
- cookie 輪替後，YD 判定登入失效（`yt/_base.py:864-873`）。

### 2.4 不確定的部分

- 回應的 `Set-Cookie` 是否會更新 cookie，本專案是否要寫回 cookie 檔（T1）。**[不確定]**
- 用無痕視窗匯出的 cookie 能用多久（T1）。**[不確定]**

---

## 3. 串流格式

**結論：有條件可行。** 網頁身分只有 SABR。本專案要新寫 SABR 與 UMP 的用戶端。影音分段是 MP4 或 WebM。

### 3.1 怎麼查

讀 GV 的 SABR 程式與 protobuf 定義，讀 YD 的格式處理與字幕格式。

### 3.2 查到什麼

| 項目 | 事實 | 來源 |
|---|---|---|
| 協定 | SABR：POST protobuf 請求，回應是 UMP 格式 | GV `README.md:6`，`src/core/SabrStream.ts:918-955` |
| UMP | 由多個 part 組成。`MEDIA_HEADER` 描述分段，`MEDIA` 是分段的位元組，`MEDIA_END` 結束 | GV `README.md:30-102` |
| 分段資訊 | `MediaHeader` 有 `itag`、分段編號、長度、時間、是否為初始化分段 | GV `README.md:65-80` |
| 格式描述 | 播放回應的 `adaptiveFormats` 有 `mimeType`、`codecs`、寬高、位元率 | YD `yt/_video.py:3598-3634` |
| 能力宣告 | SABR 請求宣告影片與音訊的編碼、最大寬高、位元率、HDR | GV `protos/video_streaming/media_capabilities.proto` |
| 多音軌 | 格式有 `audioTrack`（語言、是否預設）與 `isDrc` | YD `yt/_video.py:3549-3550`、`3603-3605` |
| 字幕 | `json3`、`srv1`～`srv3`、`ttml`、`srt`、`vtt` | YD `yt/_video.py:143` |
| 直播 | 直播用 HLS 時不要 PO token（`ios` 例外） | YDW `PO Token Guide.md:62` |

### 3.3 本專案要新寫的部分

1. `src/sabr.rs`：SABR 請求、UMP 解析、分段排序、重新取得播放回應。
2. protobuf 的編碼與解碼。要新增相依套件（例如 `prost`），由 lead 決定。
3. WebM（VP9、Opus）的解封裝。本專案現有的 `src/mp4.rs` 只處理 MP4。
4. libav 的 VP9、AV1、Opus 解碼（REQ-CLR-002 的 `path=clear`）。

### 3.4 不確定的部分

- 網頁身分在 Linux 的 Chrome 下會不會給 HLS 或 DASH 的 manifest（T3）。**[不確定]**
- 字幕在 Premium 帳號仍要 PO token（1.2 節）。沒有 PO token 時，第 1 版可以不顯示字幕。

---

## 4. 加密

**結論：一般影片可行（沒有加密，走 libav）。租借要實測。** 判斷訊號見 1.4 節。

### 4.1 怎麼查

同 1.4 節。另外讀本機 CDM 的 manifest。

### 4.2 查到什麼

- 一般影片：YD 只略過有 `drmFamilies` 的格式（`yt/_video.py:3571-3579`）。YJ 只對有 `drm_families` 的格式加 `ContentProtection`（`DashManifest.tsx:122-126`、`182-186`）。
- 租借影片：Widevine。本機 CDM 支援 `cenc` 與 `cbcs`（CDMM）。
- 本專案的 `cbcs` 路徑沒有實測過（D0 `docs/disney/research.md` 3.2 節）。

### 4.3 不確定的部分

- 租借影片的加密模式與影片編碼（T5）。**[不確定]**
- 一般影片會不會有部分加密的格式。照決定 54，只要 1 個格式有加密訊號，整部片走 CDM。**[不確定]**

---

## 5. license

**結論：要實測。** 租借影片的 license 網址在播放回應的 `licenseInfos`。2021 年的 KD 顯示 license 回應帶授權的畫質等級。網頁身分的 license 請求格式沒有開源程式可以參考。

### 5.1 怎麼查

讀 KD 6.8.15 的 license 程式。現行的開源程式都不播 DRM 影片。

### 5.2 查到什麼

| 項目 | 事實 | 來源 |
|---|---|---|
| license 網址 | `licenseInfos` 中 `drmFamily` 是 `WIDEVINE` 的 `url` | KD `video_info.py:904-912` |
| 請求 | POST CDM 的 challenge。header 有 `Content-Type: application/x-www-form-urlencoded` 與 `Authorization: Bearer <token>` | KD `kodion/utils/http_server.py:192-213` |
| 回應 | 開頭是 header，空行之後是 license | KD `http_server.py:215-220` |
| 授權畫質 | 回應 header `Authorized-Format-Types` 的值有 `SD`、`HD720`、`HD` | KD `http_server.py:222-236` |
| 舊的 DASH 標示 | `ContentProtection schemeIdUri="http://youtube.com/drm/2012/10/10"`，內含 `yt:SystemURL type="widevine"` | KD `video_info.py:1367-1369` |

- KD 的 `Bearer` token 來自裝置碼 OAuth 登入（0.2 節）。這是電視類身分。**[記錄，不採用]**
- 網頁身分的請求可能改用 cookie 與 `SAPISIDHASH`（2.2 節）。**[不確定]**

### 5.3 不確定的部分

- 網頁身分的 license 請求格式、認證方式、回應格式（T6）。**[不確定]**
- release 機制與續期（T6、T7）。**[不確定]**
- license 伺服器是否接受 Linux 的 L3 CDM（T6）。**[不確定]**

---

## 6. 解析度

**結論：一般影片沒有 DRM 的解析度上限。實際上限由本專案宣告的解碼能力決定。** 租借影片由 license 的 `Authorized-Format-Types` 決定，Linux 的值要實測。

### 6.1 怎麼查

讀 GV 的能力宣告，讀 KD 的授權畫質處理，用搜尋引擎查 Linux 的情況。

### 6.2 查到什麼

- SABR 請求宣告每種編碼的最大寬高、幀率、位元率、10 位元、HDR（GV `media_capabilities.proto`）。伺服器依宣告選格式。
- REQ-XPL-025 不允許宣告這個平台網頁用戶端沒有的編碼能力。Linux 上 Chrome 的 Widevine CDM 宣告 `vp8,vp09,avc1,av01`（CDMM 的 `x-cdm-codecs`）。所以宣告 VP9、AV1、H.264 不算偽造。Chrome 本身的解碼器清單沒有讀公開文件確認。**[不確定]**宣告的上限不可以超過本專案 libav 路徑實際能解的值。
- KD 6.8.15 在 `HD720` 時，非 Android 平台限制在 SD（`1280×528` 以下）（`http_server.py:227-233`）。
- 搜尋結果沒有找到 YouTube 租借影片在 Linux 的解析度資料。一篇 2024 年的整理寫 YouTube 在 Linux 可到 2160p，但那是一般影片（搜尋摘要，https://www.xda-developers.com/linux-finally-working-hdr-but-still-cant-use-it-most-streaming-services/）。**[不確定]**

### 6.3 判斷方式

1. log 印出選定格式的 `itag`、寬、高、編碼。
2. qa 記錄實際值。

### 6.4 不確定的部分

- 4K 的 VP9 或 AV1 用 libav 軟體解碼的 CPU 成本。依決定 54，在開發任務用 `tools/measure.sh` 量測。
- 租借影片在 Linux 的授權畫質（T6）。**[不確定]**

---

## 7. 目錄與搜尋 API

**結論：可行。** 用網頁身分的 innertube 端點：`browse`、`search`、`next`、`player`。

### 7.1 怎麼查

讀 YD 的 `_tab.py`、`_search.py`，讀 YJ 的 `Innertube.ts`。

### 7.2 查到什麼

| 用途 | 端點與參數 | 來源 |
|---|---|---|
| 首頁 | `browse`，`browseId` 是 `FEwhat_to_watch` | YJ `src/Innertube.ts:344-346` |
| 觀看紀錄 | `browse`，`FEhistory` | YJ `Innertube.ts:361-363` |
| 訂閱 | `browse`，`FEsubscriptions` | YJ `Innertube.ts:373-375` |
| 搜尋 | `search` | YD `yt/_tab.py:1064`，YJ `Innertube.ts:201` |
| 影片詳細資料與推薦 | `next` | YD `yt/_video.py:2716` |
| 播放 | `player` | YD `yt/_video.py:3064` |
| 下一頁 | 回應中的 continuation token | YD `yt/_tab.py:519-521` |
| 觀看進度回報 | 播放回應的 `videostatsPlaybackUrl`、`videostatsWatchtimeUrl` | KD `video_info.py:869-885` |

- YouTube Data API v3 也有搜尋。但 DEV III.I.14 不允許 API 用戶端用其他技術取得影音內容（`Developer Terms.md:426`）。所以不建議混用 Data API 與 innertube。

### 7.3 不確定的部分

- 已購買與租借影片的清單的 `browseId`。開源程式沒有找到（T10）。**[不確定]**
- 觀看進度回報的格式（T10）。**[不確定]**

---

## 8. 同時播放限制

**結論：要實測。** 一般影片沒有找到同時播放的限制。Premium 的音樂類影片一次只能在 1 個裝置播放（第三方資料）。

### 8.1 怎麼查

用搜尋引擎查。沒有開 YouTube 說明中心（Google 的網域）。

### 8.2 查到什麼

- 第三方整理寫 Premium 會員的音樂類影片一次只能在 1 個裝置播放。第 2 個裝置開始播放時，第 1 個裝置顯示「Playback paused because your account is being used in another location」。同一台電腦的不同瀏覽器也算不同裝置（https://smartools.pro/fix-youtube-premium-issues-complete-guide/）。**[不確定]**
- 租借影片的同時播放數沒有找到資料。**[不確定]**

### 8.3 不確定的部分

- 實際的限制與錯誤訊息（T11）。**[不確定]**
- 本專案的 Netflix 租約工具（`tools/nflease.py`）是否也要管 YouTube。由 lead 決定。

---

## 9. 設定檔或帳號切換

**結論：可行。** YouTube 沒有 Netflix 那種設定檔。對應的是同一個 Google 帳號的多個頻道（品牌帳號），與同一瀏覽器登入的多個 Google 帳號。開源程式沒有找到 PIN 的端點或欄位，所以預期沒有 PIN（T12）。**[不確定]**

### 9.1 怎麼查

讀 YD 的認證 header 程式，讀 YJ 的帳號清單程式。

### 9.2 查到什麼

| 項目 | 事實 | 來源 |
|---|---|---|
| 列出帳號與頻道 | `getAccountsListInnertubeEndpoint`，用 `WEB` 用戶端 | YJ `src/core/managers/AccountManager.ts:34-38` |
| 切換頻道 | header `X-Goog-PageId` 帶頻道的 `DELEGATED_SESSION_ID` | YD `yt/_base.py:916-944`、`989-997` |
| 切換 Google 帳號 | header `X-Goog-AuthUser` 帶帳號的序號 | YD `yt/_base.py:911`、`996-997` |

### 9.3 不確定的部分

- 切換頻道是否影響瀏覽器那一端（T12）。**[不確定]**

---

## 10. 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| Y3-1 身分 | 可行 | `WEB` 用戶端加上 Linux 的 Chrome User-Agent。只有 SABR | T1 |
| Y3-2 證明機制 | 由 lead 決定 | 一般影片要 BotGuard。Premium 的影音可能不要 **[不確定]** | T2、T13 |
| Y3-3 網址 | 由 lead 決定 | 要執行 `base.js` 的 `n` 與 signature 函式 | T3 |
| Y3-4 加密 | 可行 | 一般影片沒有加密。租借是 Widevine | T5 |
| Y3-5 廣告 | 有條件可行 | Premium 沒有廣告。免費帳號要照原樣播放兩種廣告 | T4 |
| Y3-6 條款 | 由使用者判斷 | 事實見 1.6 節 | T9 |
| 1. 登入與 token | 有條件可行 | 使用者貼上 cookie。要處理 cookie 輪替 | T1 |
| 2. 串流格式 | 有條件可行 | 新寫 SABR、UMP、WebM 與 libav 解碼 | T3 |
| 3. 加密 | 一般影片可行，租借要實測 | 租借的模式與編碼不明 | T5 |
| 4. license | 要實測 | 只有 2021 年電視類身分的資料 | T6、T7 |
| 5. 解析度 | 一般影片可行 | 上限由本專案宣告的解碼能力決定。租借不明 | T6 |
| 6. 目錄 API | 可行 | `browse`、`search`、`next` | T10 |
| 7. 同時播放 | 要實測 | Premium 音樂類 1 個裝置 | T11 |
| 8. 設定檔 | 可行 | 頻道與 Google 帳號切換 | T12 |

---

## 11. 三種內容的判定

| 內容 | 判定 | 條件 |
|---|---|---|
| Premium 帳號的一般影片 | 有條件可行 | 1. lead 同意執行 `base.js` 的 `n` 與 signature 函式（L2）。2. 新寫 SABR 與 UMP。3. 字幕要 PO token，lead 不同意 BotGuard 時不顯示字幕。4. 使用者同意 1.6 節的條款風險。5. T13 證實 Premium 的 SABR 請求不帶 PO token 可以持續取得資料 |
| 免費帳號的一般影片 | 有條件可行 | Premium 的 4 個條件，加上：5. lead 同意在真的瀏覽器引擎執行 BotGuard（L1）。6. 照原樣播放用戶端與伺服器插入的廣告（1.5 節）。任 1 項不成立就不可行 |
| 租借影片 | 有條件可行 | 1. 網頁身分的 license 伺服器接受 Linux 的 L3 CDM（T6）。2. 影片編碼是 CDM 已接好的 H.264，或先接好 VP9、AV1（T5）。3. 加密模式是 `cenc` 或已驗證的 `cbcs`。4. 一般影片的條件 1、2 也成立。任 1 項不成立就不可行 |

- REQ-CLR-001～007 的第 1 個里程碑可以是 YouTube 一般影片。條件是 lead 同意 L2。不同意時，建議改回 Tubi。
- 建議第 1 版只支援 Premium 帳號。理由：沒有廣告，可能不要 BotGuard（T13 確認），風險最少。免費帳號顯示「不支援」。這和 D0 只支援無廣告方案的做法相同。

---

## 12. 要 lead 決定的事項

| 編號 | 事項 | 事實 | 選項 |
|---|---|---|---|
| L1 | 能不能執行 BotGuard | 混淆的虛擬機，檢查執行環境（1.2 節）。內嵌 WebKitGTK 時，BotGuard 檢查到的環境是 WebKit。innertube 請求的 User-Agent 卻寫 Chrome。這可能和決定 56「User-Agent 寫實際的瀏覽器家族」衝突 | A：不執行，只支援 Premium，不顯示字幕（前提是 T13 成立）。B：在真的瀏覽器引擎執行（例如內嵌 WebKitGTK） |
| L2 | 能不能執行 `base.js` 的函式 | `n` 與 signature 的轉換只能執行服務的 JavaScript 取得。沒有不執行的方法 | A：在沙箱的 JavaScript 引擎執行（例如 `rquickjs`，沒有檔案與網路權限）。B：不執行，判定 YouTube 不可行 |
| L3 | 廣告方案 | 用戶端插入與伺服器插入都有 | A：第 1 版只支援 Premium。B：實作兩種廣告的播放與回報 |
| L4 | 新增相依套件 | protobuf（例如 `prost`）、JavaScript 引擎（例如 `rquickjs`）、WebM 解封裝 | 依 L1、L2 的結果決定 |
| L5 | 協定維護 | SABR 與 `base.js` 沒有公開規格，服務隨時更新 | 由 lead 決定是否接受持續維護的成本 |

---

## 13. 要使用者帳號實測的項目

帳號由 coordinator 處理。實測由 qa 執行。不記錄 cookie、token、email 的值。只記錄欄位名稱、狀態碼、畫面結果。

| 編號 | 前提 | 要確認什麼 | 步驟 | 預期結果 |
|---|---|---|---|---|
| T1 | 帳號 | 網頁身分與 cookie 的期限 | 1. 用 Linux 的 Chrome 無痕視窗登入 YouTube。2. 在 DevTools「Network」分頁找 `youtubei/v1/player`，記下 `context.client` 的 `clientName`、`clientVersion`、`osName`、`browserName`。3. 匯出 cookie 後關閉無痕視窗。4. 第 2 天與第 8 天各用 1 次 | `clientName` 是 `WEB`，`osName` 是 `X11`。記下 cookie 失效的天數 |
| T2 | L1 選 B | 內嵌瀏覽器引擎的 BotGuard | 1. 在內嵌引擎產生 PO token，播放 1 部一般影片 5 分鐘。2. 記下內嵌引擎的瀏覽器家族，與 innertube 請求的 User-Agent。兩者不同時，交 lead 依決定 56 判斷 | 5 分鐘內沒有 `StreamProtectionStatus` 3。記下兩個瀏覽器家族 |
| T3 | 帳號 | `player` 回應的串流種類 | 在 T1 的請求回應中，記下 `streamingData` 的欄位名稱（`serverAbrStreamingUrl`、`hlsManifestUrl`、`dashManifestUrl`、`adaptiveFormats[0].url` 是否存在） | 只有 `serverAbrStreamingUrl` |
| T4 | 免費帳號 | 廣告 | 用 Chrome 播放 3 部一般影片各 2 分鐘。記下 `player` 回應有沒有 `adPlacements`、`adSlots`，SABR 回應有沒有 cuepoint | 記下 3 部的結果 |
| T5 | 帳號，1 部租借影片 | 租借的加密與編碼 | 1. 用 Chrome 播放租借影片 30 秒。2. 記下 `adaptiveFormats` 的 `mimeType` 與 `drmFamilies`。3. 在 `chrome://media-internals` 記下 encryption scheme | 記下編碼與 `cenc` 或 `cbcs` |
| T6 | T5 | license | 在 T5 的播放中，記下 `licenseInfos` 的網址主機名、license 請求的 header 名稱、回應的 `Authorized-Format-Types` | Linux 可以取得 license。記下授權畫質 |
| T7 | T5 | 續期與 release | 播放租借影片到結束，記下有沒有 license 續期請求 | 記下請求的時間間隔 |
| T8 | Premium 帳號 | Premium 高位元率格式 | 播放 1 部有「1080p Premium」的影片，記下該格式有沒有 `drmFamilies` | 沒有 `drmFamilies` |
| T9 | 無 | 台灣適用的條款 | 用瀏覽器開條款頁，記下生效日期與 Permissions and Restrictions 的條文 | 和 1.6 節相同或記下差異 |
| T10 | 帳號 | 已購買清單與進度回報 | 1. 在網頁版開已購買頁，記下 `browse` 請求的 `browseId`。2. 記下播放時 `videostats` 請求的路徑 | 記下 `browseId` 與路徑 |
| T11 | Premium 帳號，2 個裝置 | 同時播放 | 在 2 個裝置同時播放 1 部音樂類影片與 1 部非音樂類影片 | 記下哪一個裝置暫停與訊息 |
| T12 | 有品牌頻道的帳號 | 頻道切換與 PIN | 1. 在 Chrome 選頻道 A。2. 在另一個無痕視窗切到頻道 B。3. 重新整理第 1 個視窗。4. 記下切換時有沒有要求 PIN | 記下第 1 個視窗的頻道。沒有 PIN |
| T13 | Premium 帳號，L2 已同意 | Premium 的 SABR 是否要 PO token | 用 `WEB` 用戶端送 SABR 請求，不帶 PO token，播放 1 部一般影片 5 分鐘。記下每個 `StreamProtectionStatus` 的值與取得的資料量（MB） | 狀態都是 1，5 分鐘內資料沒有中斷 |

---

## 14. 查證紀錄

- 本研究的網路請求只有：GitHub（`git clone` 與 `gh api`）、搜尋引擎。
- 沒有請求 YouTube、Google、`googlevideo.com`、`googleapis.com` 的網域。
- 第三方網頁只讀到搜尋引擎的摘要，沒有開原文。標成 **[不確定]**。
- 原始碼放在 scratchpad，研究後不留在 repo。沒有安裝 yt-dlp 等工具，沒有執行參考實作。
