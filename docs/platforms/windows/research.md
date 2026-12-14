# Windows 原生 player 可行性研究（X0-windows）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `windows`（Windows 10 與 Windows 11 的 x64 電腦）。格式與判斷規則照 Android 的研究（分支 `X0-android` 的 `docs/platforms/android/research.md`，以下寫作 AND）與 iOS 的研究（分支 `X0-ios` 的 `docs/platforms/ios/research.md`，以下寫作 IOS），也照 lead 決定 61、62。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有下載受保護的內容或 CDM。沒有建置 Windows 版，沒有使用 VM。本文件沒有 token、cookie、API 金鑰、憑證或內容金鑰的實際值。

`macos` 的研究可以引用本文件的第 1.2 節（路徑 A）與第 2.2 節（VMP），只寫差異。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| NFHELP | Netflix 說明中心「Netflix supported browsers and system requirements」 | 只取搜尋引擎的摘要（2026-12-14），沒有開啟網頁 |
| NF4K | 第三方報導：Netflix 在 2026-07 把 Windows 11 的 Chrome 改成最高 4K | https://windowsforum.com/news/netflix-adds-chrome-4k-on-windows-11-but-not-hdr.441848/ 、https://blog.son-video.com/en/2026/07/watching-netflix-in-4k-on-chrome-is-finally-possible/ （只取搜尋引擎的摘要） |
| NFAPP | 第三方報導：Netflix 的 Windows App 在 2024-07 改成以 Edge 為基礎的網頁 App | https://www.pcworld.com/article/2410849/netflixs-new-app-for-windows-lacks-features.html |
| CAD | 網頁播放器的反混淆程式 `hoonseokkim/netflix-cadmium-player`：`drm/KeySystemIds.js`、`drm/EdgePlatformConfig.js`、`drm/PlayReadyCapabilityDetector.js`、`drm/ManifestRequestBuilder.js`、`cadmium-playercore-6.0055.939.911.js` | https://github.com/hoonseokkim/netflix-cadmium-player commit `7d9605bcf178d2adfb70423f340bdab42099b472`（2026-03-28） |
| CRCDM | Chromium 原始碼 `media/cdm/cdm_host_files.cc`、`chrome/common/media/cdm_host_file_path.cc` | https://github.com/chromium/chromium commit `089e237f7229d7f1966a71947172edcba0012d31`（2026-12-14） |
| ECSVMP | castLabs Electron for Content Security（ECS）的 Wiki「VMP」與「EVS」 | https://github.com/castlabs/electron-releases/wiki/VMP 、https://github.com/castlabs/electron-releases/wiki/EVS （2026-12-14 讀取） |
| ECS199 | ECS issue #199「netflix e100 error」 | https://github.com/castlabs/electron-releases/issues/199 （2025-04-02 開啟） |
| KNF | Kodi 附加元件 `plugin.video.netflix` 的 README 與 issue #1627、#1585 | https://github.com/CastagnaIT/plugin.video.netflix |
| KFORUM | Kodi 論壇的 Netflix 附加元件討論串第 225 頁 | https://forum.kodi.tv/showthread.php?tid=329767&page=225 |
| ISA919 | `inputstream.adaptive` issue #919（VMP 的說明，2022-03-24） | https://github.com/xbmc/inputstream.adaptive/issues/919 |
| MFCDM | Microsoft Learn：`IMFMediaEngineClassFactory4::CreateContentDecryptionModuleFactory`、`IMFContentDecryptionModule::CreateTrustedInput`、`IMFMediaEngineEx::EnableWindowlessSwapchainMode` | https://learn.microsoft.com/en-us/windows/win32/api/mfmediaengine/ 、https://learn.microsoft.com/en-us/windows/win32/api/mfcontentdecryptionmodule/ （2026-12-14 讀取） |
| PRSL | Microsoft Learn「Security Level - PlayReady」 | https://learn.microsoft.com/en-us/playready/overview/security-level （2026-08-18 更新） |
| PRDEV | PlayReady 文件「Developing Applications using PlayReady」 | https://github.com/MicrosoftDocs/PlayReady/blob/main/Docs/Overview/developing-applications.md commit `fc24573c8d6d62db06759dbe6ade3cd3f66772cd`（2025-06-18） |
| CRPR | Chrome 在 Windows 的 PlayReady SL3000：DoveRunner 的指南、StaZhu 的指南、Chromium issue 378869813 | https://docs.doverunner.com/content-security/multi-drm/advanced-guides/playready-sl3000-windows-chrome/ 、https://github.com/StaZhu/enable-chromium-hevc-hardware-decoding 、https://issues.chromium.org/issues/378869813 |
| EXO | 開源專案 `UhhErix/Exo-Launcher` PR #183：Rust 用 Media Foundation 播放 PlayReady | https://github.com/UhhErix/Exo-Launcher/pull/183 ，merge commit `7f12ab69a24200db1eeb98555509381c69742d8f`（2026-11-24），檔案 `apps/launcher/native-ui/crates/exo-ui/src/native_media.rs` |
| WV2 | WebView2 的 DRM：WebView2Feedback issue #4828，與第三方專案 OmniDeck 的測試紀錄 | https://github.com/MicrosoftEdge/WebView2Feedback/issues/4828 。OmniDeck 的紀錄只取搜尋引擎的摘要（原頁面已無法開啟） |
| MSP | Microsoft Store Policies 7.20 | https://learn.microsoft.com/en-us/windows/apps/publish/store-policies （2026-09-15 發布） |
| CSO | Microsoft Learn「Code signing options for Windows app developers」 | https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options （2026-11-10 更新） |
| WGPU | wgpu 的 `Dx12SwapchainKind` 文件與 PR #7550 | https://wgpu.rs/doc/wgpu/enum.Dx12SwapchainKind.html 、https://github.com/gfx-rs/wgpu/pull/7550 |
| XWIN | `cargo-xwin` `v0.25.0`（2026-12-13）、`xwin` `0.10.0`（2026-08-12）、`BtbN/FFmpeg-Builds` | https://github.com/rust-cross/cargo-xwin 、https://github.com/Jake-Shadle/xwin 、https://github.com/BtbN/FFmpeg-Builds |
| CRATES | crates.io 的最新版本：`windows` 0.101.0、`wgpu` 31.0.1、`cpal` 0.18.2、`eframe` 0.38.0 | https://crates.io （2026-12-14 讀取） |
| D0 | 本專案的 Disney+ 研究 | `docs/disney/research.md`（分支 `D0`，commit `248ee07`） |
| 本 repo | `src/cdm.rs`、`cdm/shim.cpp`、`src/msl.rs`、`src/lib.rs`、`build.rs`、`Cargo.toml`、`Cargo.lock` | 分支 `X0-windows` 的起點 `f188899` |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。說明中心的內容只取自搜尋引擎的摘要，標 **[不確定]**。
- CAD 是第三方整理的網頁播放器程式。本研究只用它理解網頁版在 Windows 用的 DRM 種類與 profiles 的名稱。
- KNF、ISA919、ECS199 是第三方專案的紀錄。本研究只用它們理解伺服器對 VMP 的要求。

### 0.2 標記

- **[不確定]**：文件或原始碼沒有直接證明。第 9 節有對應的實測項目。
- **[背景]**：官方 App 或其他專案的做法。只用來理解伺服器，不列為可採用的方案。
- **[lead 決定]**：本研究不能自己判定，要 lead 決定。第 10.1 節列出。

---

## 1. DRM 路徑與可用的 API

**結論：有條件可行。** 建議用 plan.md 第 2 節的路徑 B：Media Foundation 加 PlayReady。lead 決定 55 已把這條路徑列入。路徑 A（Widevine CDM）在技術上可行，但第 2.2 節判斷 license 伺服器預期拒絕。第 3 種做法（WebView2 或 ECS 的 EME）不在決定 55 的 Windows 清單中，要 lead 決定。**[lead 決定]**（10.1 節 L2）

### 1.1 3 種做法

| 做法 | 內容 | 解密與解碼 | 畫面 | 判斷 |
|---|---|---|---|---|
| 路徑 A | 載入 Chrome 的 Widevine CDM（`widevinecdm.dll`），呼叫 `DecryptAndDecodeFrame`。和 Linux 版相同 | CDM 在本程序中 | 在本程序記憶體中 | 技術上可行。license 預期被拒（第 2.2 節） |
| 路徑 B | Media Foundation 的 Media Engine 加 PlayReady 的 CDM（`IMFContentDecryptionModule`） | 系統的受保護程序（PMP） | 不回到本程序。系統直接畫到 DirectComposition 的圖層 | 建議 |
| 做法 C | 內嵌瀏覽器引擎（WebView2 或 ECS），用 EME 與 `<video>` 播放 | 瀏覽器引擎與它的 CDM | 由瀏覽器引擎顯示 | 不在決定 55 的 Windows 清單。不建議（1.4 節） |

### 1.2 路徑 A：Widevine CDM

| 項目 | 內容 | 來源 |
|---|---|---|
| CDM 介面 | 和 Linux 相同：`InitializeCdmModule_4`、`CreateCdmInstance`、`ContentDecryptionModule_10`、`Host_10` | 本 repo `src/cdm.rs:142-160`、`cdm/shim.cpp:109-177` |
| 影片 | `DecryptAndDecodeFrame` | 本 repo `cdm/shim.cpp:280` |
| 音訊 | `Decrypt` 後用 libav 解碼。和 Linux 版相同 | 本 repo `cdm/shim.cpp:305` |
| VMP 的檢查 | Chrome 在載入 CDM 前呼叫 CDM 的 `VerifyCdmHost_0`。參數是主程式與它的 `.sig` 簽章檔 | CRCDM `cdm_host_files.cc:63`、`cdm_host_file_path.cc:53-65` |

- 本專案的主程式沒有 Google 簽的 `.sig` 檔，所以 CDM 回報的狀態是 `PLATFORM_UNVERIFIED`（ECSVMP）。
- 本專案不可以把 Chrome 的 `chrome.exe` 與 `chrome.exe.sig` 交給 `VerifyCdmHost_0`。這是宣稱本程式是 Chrome，屬於偽造 VMP 簽章（決定 55 第 3 點、REQ-XPL-025）。
- **[不確定]** Windows 版的 CDM 是否支援 `DecryptAndDecodeFrame`。Chrome 在桌面上自己解碼，不一定用這個函式。Linux 版的 CDM 支援它。X1 的探測任務用 Sintel 確認。

### 1.3 路徑 B：Media Foundation 加 PlayReady

| API | 用途 | 最低版本 | 來源 |
|---|---|---|---|
| `IMFMediaEngineClassFactory4::CreateContentDecryptionModuleFactory` | 用 key system 字串建立 PlayReady 的 CDM 工廠 | Windows 10 2004（build 19041） | MFCDM |
| `IMFContentDecryptionModule`、`IMFContentDecryptionModuleSession` | 和 EME 相同的流程：`GenerateRequest` 產生 license 請求，`Update` 放入 license | Windows 10 2004 | MFCDM |
| `IMFContentDecryptionModule::CreateTrustedInput` | 建立負責解密的物件。init data 用 PSSH 格式 | Windows 10 2004 | MFCDM |
| `IMFMediaEngine` 加 `IMFMediaSourceExtension` | 本程序用 MSE 的方式送入加密的 fMP4 分段 | Windows 8 | MFCDM、EXO |
| `IMFMediaEngineEx::EnableWindowlessSwapchainMode`、`GetVideoSwapchainHandle` | Media Engine 自己建立交換鏈，本程序把它接到 DirectComposition 的圖層 | Windows 8 | MFCDM |
| `MF_MEDIA_ENGINE_OPM_HWND` | 輸出保護（HDCP）綁定的視窗 | Windows 8 | EXO |

- key system 字串：`com.microsoft.playready.recommendation`（SL2000）與 `com.microsoft.playready.recommendation.3000`（SL3000）。網頁版用同樣的字串（CAD `KeySystemIds.js:27-36`）。
- EXO 是開源的 Rust 實作。它用 `windows` crate 組成上表的管線，證明 Rust 可以直接呼叫這些 COM 介面。它的 PlayReady 播放用 DASH 的 `.mpd`，和 Netflix 的流程不同。
- Chromium 的 `MediaFoundationRenderer` 也用這條管線。Chrome 與 Edge 在 Windows 11 用它播放 SL3000（CRPR）。

播放管線：

1. 共用核心（Rust）處理登入、目錄、manifest、license 請求的組裝與解析、播放進度回報。
2. Windows 層建立 Media Engine 與 PlayReady 的 CDM。CDM 的 `GenerateRequest` 產生 challenge。
3. 核心把 challenge 放進 MSL 的 license 請求（`src/msl.rs` 的 `license`），傳回 license。Windows 層用 `Update` 交給 CDM。
4. 核心下載加密的 fMP4 分段，原樣送進 MSE 的 `SourceBuffer`。
5. 系統在受保護程序中解密與解碼。畫面送到交換鏈，由 DirectComposition 顯示。聲音由系統直接播放。

- challenge 與 license 是不透明的位元組。核心只轉送，不解析內容金鑰。這和 Linux 版轉送 Widevine 的 challenge 與 license 相同。

### 1.4 做法 C：內嵌瀏覽器引擎

| 選項 | 內容 | 來源 |
|---|---|---|
| WebView2 | Edge 的內嵌引擎。執行環境附有 Widevine CDM 與 VMP 簽章檔，也有 PlayReady SL2000。沒有硬體 DRM | WV2 **[不確定]** |
| ECS | castLabs 的 Electron 版本，附 Widevine CDM。可以用免費的 EVS 服務取得正式的 VMP 簽章 | ECSVMP |
| 官方 App **[背景]** | Netflix 的 Windows App 從 2024-07 起是以 Edge 為基礎的網頁 App | NFAPP |

- 做法 C 的播放器是瀏覽器引擎，不是本專案的 Rust 程式。共用核心只能在引擎外面處理目錄，或改用 JavaScript。
- 決定 55 只把 EME 加 `<video>` 列給 Tizen 與 webOS。本研究建議 Windows 不用做法 C。只在路徑 B 失敗時，才請 lead 考慮。

做法 C 的身分（lead 判斷，2026-12-14，對照決定 56）：

| 選項 | User-Agent | 判斷 | 理由 |
|---|---|---|---|
| WebView2 | 預設的 Edge User-Agent 與 Windows | 不算假冒瀏覽器 | App 嵌入的就是 Edge 引擎。決定 56 的「可以」欄寫「User-Agent 寫實際使用的瀏覽器家族」。Edge 就是實際的家族 |
| ECS | Chrome 與 Windows | 不算假冒瀏覽器 | ECS 是 Chromium。和 Linux 版「用 Chrome 的 CDM 時寫 Chrome」相同 |

- 2 個選項都不可以改寫 User-Agent 去宣稱別的家族。ECS199 也記錄：自訂 User-Agent 會讓 DRM 播放失敗。
- 做法 C 能不能用，仍由 lead 決定（10.1 節 L2）。上表只回答身分的問題。

### 1.5 硬界線在 Windows 的做法

| 規則 | 做法 |
|---|---|
| 不用交回解密樣本的 API | 路徑 B 不用 `IMFMediaEngine::TransferVideoFrame` 讀畫面。不用 `IMFSourceReader` 讀加密內容。不用 PlayReady 的解密 MFT 輸出到本程序。路徑 A 照 Linux 版，影片只走 `DecryptAndDecodeFrame` |
| 不讀回解碼後的畫面 | 路徑 B 的畫面只在 Media Engine 的交換鏈中。本程序只拿交換鏈的控制代碼，接到 DirectComposition，不讀內容 |
| 音訊 | 路徑 B 的音訊在受保護程序中解密、解碼、播放，PCM 不經過本程序。這比 Linux 版更嚴格 |
| 不取出金鑰 | 核心只轉送 challenge 與 license，不印出內容。只用暫時的工作階段（`MF_MEDIAKEYSESSION_TYPE_TEMPORARY`），不做離線下載 |
| 不偽造身分 | 用系統的 PlayReady 或 Chrome 的 Widevine CDM，不修改。不把 Chrome 的檔案交給 `VerifyCdmHost_0`。不宣稱較高的安全等級。User-Agent 見第 2.1 節 |

---

## 2. license 伺服器對非官方 Windows 用戶端的要求

**結論：路徑 A 預期不可行。路徑 B 要實測，有條件可行。** 3 個最大風險的結論在 2.6 節。

### 2.1 判斷規則

依 lead 決定 55、56 與 REQ-XPL-025，Windows 版能用的身分如下。規則：身分跟著實際使用的 DRM 與引擎走。這和 Linux 版「用 Chrome 的 CDM 時寫 Chrome」是同一條規則（lead 判斷，2026-12-14）。

- 協定：Windows 上 Chrome 或 Edge 的網頁協定。和手機不同，Netflix 網頁版在 Windows 的 Chrome 與 Edge 都能播放（NFHELP **[不確定]**）。
- User-Agent：瀏覽器家族與 Windows。不可以寫 Linux 或 macOS。
- ESN：網站給這個瀏覽器的字首。Linux 版從網站的 `esnAccessor` 取得（`src/msl.rs:202`）。
- DRM：未修改的 Widevine CDM 或系統的 PlayReady。

瀏覽器家族跟著 DRM 與引擎走：

| 做法 | 實際使用的 DRM 或引擎 | User-Agent | 對照決定 56 |
|---|---|---|---|
| 路徑 A | Chrome 的 Widevine CDM | Chrome 與 Windows | 「用 Chrome 的 CDM 時寫 Chrome」 |
| 路徑 B | 系統的 PlayReady。這是 Edge 網頁版使用的 DRM | Edge 與 Windows | 「寫實際使用的瀏覽器家族」。Edge 是用系統 PlayReady 的瀏覽器家族 |
| 做法 C（WebView2） | Edge 引擎 | 預設的 Edge User-Agent | 1.4 節 |
| 做法 C（ECS） | Chromium 引擎 | Chrome 與 Windows | 1.4 節 |

- Windows 11 的 Chrome 143 以上也預設用 PlayReady SL3000（CRPR）。Chrome 只支援硬體的 PlayReady，不支援 SL2000（CRPR）。路徑 B 在 SL2000 與 SL3000 都要能用，所以寫 Edge。
- 選路徑與家族的理由不可以是解析度或 HDR。決定 56 的「不可以」欄禁止「宣稱不同的作業系統或瀏覽器，換取較高的解析度或不同的待遇」。

Edge 網頁版的待遇和 Chrome 不同（第 4 節：Edge 有 HDR）。處理方式：

- manifest 的 profiles 只宣告 2 個條件都成立的項目：路徑 B 在這台電腦上實際支援，而且 T1-E 記錄的 Edge 網頁版清單中有。
- HDR 與 4K 的 profiles 預設不宣告。要用時，先由 lead 另外確認。
- 伺服器依這個身分回傳的串流與 license，照單全收（決定 56）。

### 2.2 Netflix：路徑 A（Widevine 與 VMP）

| 項目 | 內容 | 來源 |
|---|---|---|
| VMP 是什麼 | Widevine 用簽章確認播放程式沒有被修改。CDM 檢查主程式的 `.sig` 檔，把結果放進 license 請求 | ECSVMP、CRCDM |
| 狀態 | `PLATFORM_UNVERIFIED`：沒有簽章。`PLATFORM_TAMPERED`：簽章壞掉。`PLATFORM_SOFTWARE_VERIFIED`：簽章有效 | ECSVMP |
| 哪些平台要求 | castLabs 寫明 Windows 與 macOS 的正式串流服務通常要求 VMP。Linux 的 Widevine 沒有 VMP | ECSVMP、ECS199 |
| Netflix 在 Windows | Kodi 附加元件在 Windows 拿不到 license。開發者在 2024-04 寫明問題在 license 請求，可能是新的 VMP 保護。附加元件已停止開發，能播放的只有部分 Linux 與 Android 裝置 | KNF issue #1627、README，KFORUM |
| 其他專案的說明 | 服務可以設定只播給通過 VMP 的用戶端。自己編譯的瀏覽器與 Kodi 都不能通過 | ISA919 |
| ECS 的結果 | castLabs 的維護者在 2025-04 實測：ECS 經 EVS 簽章後，Netflix 在 Windows 與 macOS 可以播放。沒有簽章時出現錯誤 `e100` | ECS199 |

- 判斷：Netflix 在 Windows 要求 VMP 的機率高。本專案的 Rust 主程式沒有合法的 VMP 簽章，狀態是 `PLATFORM_UNVERIFIED`。預期 license 伺服器拒絕。**[不確定]** T3-W 確認。

合法取得 VMP 簽章的方式：

| 方式 | 條件 | 本專案能不能用 | 來源 |
|---|---|---|---|
| 和 Google 簽 Widevine 授權，取得自己的 VMP 憑證 | 公司對 Google 的授權合約 | 不能。個人專案不適用 | ECSVMP |
| castLabs EVS | 免費，要註冊帳號。只簽 ECS 正式版衍生的 Windows 與 macOS 套件 | 不能用在 Rust 主程式。只能用在做法 C 的 ECS | ECSVMP 的「EVS」頁 |
| castLabs 3PL | 付費。castLabs 稽核自訂的 Chromium 或 Electron 版本後，開放 EVS 簽章 | 不能。本專案不是 Chromium 或 Electron | ECSVMP 的「EVS」頁 |

- 結論：路徑 A 沒有合法的 VMP 簽章可用。Netflix 要求 VMP 時，路徑 A 判定不可行。本專案不偽造簽章，不借用 Chrome 的簽章檔。
- T3-W 只送 1 次 license 請求。伺服器拒絕時，不重試，不改身分。

### 2.3 Netflix：路徑 B（PlayReady）

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版用 PlayReady | 網頁播放器有 PlayReady 的 key system（SL2000、SL3000、SL3000 clear lead）與 Edge 專用的設定 | CAD `KeySystemIds.js:27-45`、`EdgePlatformConfig.js` |
| manifest 請求 | `drmType` 是 `playready` 時，`drmVersion` 是 30 | CAD `ManifestRequestBuilder.js:89-90` |
| PlayReady 的 profiles | 網頁播放器有 PlayReady 專用的 profile 名稱，例如 `playready-h264mpl30-dash`、`playready-h264hpl30-dash` | CAD `cadmium-playercore-6.0055.939.911.js:13600-13607` |
| 伺服器怎麼判斷用戶端 | license 請求附上用戶端憑證。伺服器看憑證的安全等級（SL2000 或 SL3000）決定給哪種 license。license 的 `MinimumSecurityLevel` 由伺服器設定 | PRSL |
| App 的身分 | PlayReady 的文件沒有寫到 App 簽章或 VMP 這類檢查。Windows 內建的 PlayReady 用戶端經高階 API 讓 UWP App 免費使用。原文沒有直接寫到 Win32 桌面程式經 `IMFContentDecryptionModule` 的用法 **[不確定]** | PRDEV `developing-applications.md:122-124` |
| Chrome 的 4K | Chrome 在 2026-07 起可以在 Windows 11 播放 4K（NF4K **[不確定]**）。Chrome 146 起停用 Windows 的 Widevine L1，改用 PlayReady SL3000（CRPR） | NF4K、CRPR |

- 判斷：PlayReady 的 license 依用戶端憑證的安全等級判斷。證據顯示伺服器不檢查呼叫 PlayReady 的 App。本專案用 Windows 內建的 PlayReady，憑證和 Edge、Chrome 用的相同。所以伺服器接受的機率高。**[不確定]** T3-P 確認。
- **[不確定]** Netflix 的 MSL 在 PlayReady 用戶端用的金鑰交換方式。Linux 版用 `ASYMMETRIC_WRAPPED`，不依賴 Widevine（IOS 第 2.4 節）。T1-E 記錄。
- **[不確定]** Netflix 是否也檢查 Chrome 或 Edge 特有的訊號（例如網頁的指紋）。本專案只照公開協定送出請求，不模仿瀏覽器的指紋。

### 2.4 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版的 DRM | Widevine。電腦瀏覽器的上限是 720p | D0 第 3、5 節 |
| VMP | Disney+ 在 Windows 是否要求 VMP，沒有查到公開資料 **[不確定]** | 無 |
| PlayReady | Disney+ 網頁版在 Edge 是否用 PlayReady，沒有查到公開資料 **[不確定]** | 無 |

- Disney+ 在本專案還在研究階段（D0），沒有實作。
- 結論：要實測。如果 Disney+ 只用 Widevine 並要求 VMP，Windows 判定不可行。T1-D 的步驟和 T1-E 相同，等 Disney+ 的帳號與租約準備好再做。

### 2.5 Microsoft Store 的上架

- 上架不影響 license 的判斷。第 6 節寫結論。

### 2.6 3 個最大風險的結論

| 風險 | 結論 | 實測與停止條件 |
|---|---|---|
| R1. Widevine 的 VMP | 預期不可行。本專案沒有合法的 VMP 簽章。EVS 只簽 ECS，3PL 只稽核 Chromium 與 Electron | T3-W。停止條件：license 伺服器拒絕 → 路徑 A 不可行，不重試 |
| R2. PlayReady 經 Media Foundation | 有條件可行。PlayReady 依用戶端憑證判斷，Windows 內建的用戶端讓 App 免費使用 | T1-E 記錄網頁版的 DRM 與 profiles。T3-P 送 1 次 license 請求。停止條件：拒絕 → 路徑 B 不可行，Windows 判定不可行（10.1 節 L2 的決定除外） |
| R3. Microsoft Store 上架 | 預期不可行（Store 政策 10.1）。直接安裝可行 | 不需要實測。第 6 節 |

- 伺服器拒絕 T3-W 與 T3-P 時：本平台判定不可行。pm 依 REQ-XPL-002 在 roadmap 記錄。研究停止。
- 本文件的第 1、3～7 節照 issue #99 的要求寫完。理由：路徑 B 的結論還不是「不可行」。

---

## 3. CDM 與 DRM 元件

**結論：路徑 B 可行。路徑 A 的元件可以取得，但沒有 VMP。**

| 元件 | 取得方式 | 授權 | 來源 |
|---|---|---|---|
| PlayReady（路徑 B） | Windows 內建。Windows 10 2004 以上有 Media Foundation 的 CDM 介面 | PRDEV 寫明 App 經高階 API 使用內建的用戶端時，不用和 Microsoft 簽約，不用 PlayReady 憑證，不用付費。原文寫的是 UWP App。Win32 桌面程式經 `IMFContentDecryptionModule` 的用法，原文沒有直接寫到 **[不確定]**。Chrome、Edge 與 EXO 都是 Win32 程式，也用這個介面 | PRDEV、MFCDM、CRPR、EXO |
| SL3000 | 要 GPU 與驅動支援。Chrome 的條件是 Windows 11 21H2（build 22000）以上、x64。VM 與遠端桌面不支援 | 同上 | CRPR |
| HEVC 解碼 | Media Foundation 播放 HEVC 要安裝 Microsoft Store 的「HEVC Video Extensions」 | 使用者自己從 Store 安裝 | CRPR |
| Widevine CDM（路徑 A） | 從使用者電腦上已安裝的 Chrome 讀取 `widevinecdm.dll`。位置在 Chrome 的使用者資料夾 **[不確定]** | 和 Linux 版相同：用使用者自己的 Chrome 安裝的 CDM，本專案不散布 | 本 repo `src/lib.rs` 的 `DEFAULT_CDM` |
| Widevine 的 VMP | 沒有合法的取得方式（第 2.2 節） | 不適用 | ECSVMP |

- 本專案不修改 PlayReady 與 CDM，不要求關閉安全機制（REQ-XPL-020）。
- 和 Linux 版的差異：路徑 B 不載入任何 CDM 函式庫。`src/cdm.rs` 與 `cdm/shim.cpp` 只在路徑 A 使用。
- 不在 VM 中測試路徑 B（CRPR 寫明 SL3000 不支援 VM 與遠端桌面）。實測在使用者的實體電腦上做。

---

## 4. 最高解析度與條件

**結論：要實測。** 解析度由服務依身分決定。本專案照服務給的規格播放（lead 決定 56），不另外要求較高的解析度。

| 條件 | 內容 | 來源 |
|---|---|---|
| Netflix 網頁版在 Windows 的 Edge | 最高 4K，有 HDR | NFHELP、NF4K **[不確定]** |
| Netflix 網頁版在 Windows 的 Chrome | 2026-07 起最高 4K，沒有 HDR。之前是 720p | NF4K **[不確定]** |
| Netflix 網頁版在 Windows 的 Firefox | 最高 1080p | NF4K **[不確定]** |
| 4K 的條件 | 最新版 Windows 11、含 4K 的方案、15 Mbps 以上的網路、支援 4K 60 Hz 與 HDCP 2.2 的螢幕 | NF4K **[不確定]** |
| SL3000 | 4K 要 SL3000（硬體 DRM）。只有 SL2000 的電腦預期拿到較低的解析度 | PRSL、CRPR |
| HDCP | 由系統依 license 執行。App 只指定輸出的視窗（`MF_MEDIA_ENGINE_OPM_HWND`），不可以宣告 HDCP 等級 | EXO、REQ-XPL-025 |
| 路徑 A | Widevine 軟體 CDM（L3）。即使拿到 license，解析度預期最高 720p 或 1080p **[不確定]** | KNF README |
| Disney+ | 電腦瀏覽器最高 720p | D0 第 5 節 |
| 編碼 | 路徑 B 的 profiles 只宣告路徑 B 實際支援而且 T1-E 記錄到的項目。路徑 A 只用 T1-C 記錄的清單（REQ-XPL-025）。HDR 與 4K 預設不宣告，要 lead 另外確認（2.1 節） | CAD、REQ-XPL-025 |

- **[不確定]** 本專案以 PlayReady 身分播放時的實際解析度。只有 T3-P 證實可以播放時才有意義。
- 播放中的實際解析度：用 `IMFMediaEngine::GetNativeVideoSize` 讀取。寫進 log，不讀畫面。

---

## 5. 共用核心的接法與建置工具

**結論：有條件可行。** Windows 是桌面平台。現有的 Rust 程式（含 eframe 的 UI）可以整個編成 Windows 版，不需要 FFI。條件有 3 個：改掉 Linux 專用的程式碼、路徑 B 要新寫 Media Foundation 的播放模組、在 Linux 確認交叉編譯。

### 5.1 接法

| 部分 | 路徑 A | 路徑 B |
|---|---|---|
| 核心（`msl`、`netflix`、`catalog`、`browse`、`nfsource`、`events`、`playreport`、`subs`、`poster`） | 沿用 | 沿用 |
| UI（`ui`、`subs_render`，eframe 加 wgpu） | 沿用 | 沿用。影片圖層改成 DirectComposition（5.3 節） |
| 播放（`cdm`、`engine`、`audio`、`video_out`、`ffdec`、`mp4`） | 沿用 | 加密內容改用新模組 `mfplay`（Media Engine 加 PlayReady）。`ffdec` 只留給沒有加密的內容（lead 決定 54） |
| Windows API | 不需要 | `windows` crate（最新 0.101.0，CRATES） |

- 不需要 UniFFI 或 C ABI。這和 Android、iOS 不同（AND、IOS 第 5.1 節）。
- `TD-CORE-SPLIT` 對 Windows 不是必要條件。但 REQ-XPL-024 要求平台專用的程式碼放在各平台的目錄，所以 `mfplay` 放在平台目錄，用 `#[cfg(windows)]` 編譯。

### 5.2 要改的 Linux 專用程式碼

| 檔案 | Linux 專用的部分 | Windows 的做法 |
|---|---|---|
| `src/lib.rs:36-43` | `DEFAULT_CDM` 的路徑、`XDG_DATA_HOME` 與 `HOME` | 路徑 B 不用 CDM。資料夾改用 `%LOCALAPPDATA%` |
| `src/msl.rs:54-66` | `XDG_CONFIG_HOME`、`HOME`、`std::os::unix::fs::OpenOptionsExt` 的 `mode(0o600)` | 改用 `%APPDATA%`。權限改用使用者資料夾預設的 ACL |
| `src/poster.rs:93-96` | `XDG_CACHE_HOME` | 改用 `%LOCALAPPDATA%` |
| `src/player.rs:373-399` | `libc::sigaction`、`SIGHUP` | 改用 `ctrlc` crate（已在 `Cargo.toml`） |
| `src/browse.rs:1561`、`src/player.rs:373` | `libc::_exit` | 改用 `std::process::exit` 或 Windows 的 `ExitProcess` |
| `src/subs_render.rs:137-173` | `libc::mmap` | 改用 `memmap2` crate 或直接讀檔 |
| `src/bench.rs:18-26` | `libc::getrusage` | 改用 `GetProcessTimes`，或在 Windows 停用 |
| `src/ui.rs:2009` 等 | X11 的視窗處理 | Windows 不走這段 |
| `build.rs:12-14` | 用 `pkg-config` 找 libav | 交叉編譯時設定 `PKG_CONFIG_PATH` 指到 Windows 版的 FFmpeg |

- 這份清單來自 `rg 'libc::|std::os::unix|XDG_|"HOME"|pkg_config' src build.rs`。X1 的建置任務用 `cargo build --target` 找出其他的錯誤。

### 5.3 路徑 B 的畫面合成

- Media Engine 的畫面在自己的交換鏈中（MFCDM）。UI 由 wgpu 畫。2 個圖層要用 DirectComposition 疊在一起：影片在下，UI（字幕、控制列）在上。
- wgpu 30 的 DX12 後端有 `Dx12SwapchainKind::DxgiFromVisual`。App 可以用 `SurfaceTargetUnsafe::CompositionVisual` 傳入自己的 DirectComposition 圖層（WGPU）。本專案的 `Cargo.lock` 是 wgpu 30.0.2。
- **[不確定]** eframe 0.38 是否能傳入自訂的 wgpu surface。不能時，Windows 版的 UI 改用 `egui-wgpu` 加 `winit` 自己建立視窗。X1 的建置任務確認。
- UI 圖層要用 premultiplied alpha，視窗不可以有 redirection bitmap（WGPU 列出的其他專案 issue）。

### 5.4 在 Linux 上建置

| 工具 | 本機現況（2026-12-14） | 用途 |
|---|---|---|
| Rust 目標 `x86_64-pc-windows-msvc` | 已安裝 | 建議的目標 |
| Rust 目標 `x86_64-pc-windows-gnu` | 已安裝 | 替代的目標 |
| `cargo-xwin` | 沒有安裝。上游最新 `v0.25.0` | 下載 MSVC 的 CRT 與 Windows SDK，用 `clang-cl` 與 `lld-link` 建置 MSVC 目標 |
| `clang-cl`、`lld-link` | 已安裝（`/usr/bin`） | `cc` crate 編譯 `cdm/shim.cpp`、`ring` 的 C 程式 |
| `mingw-w64-gcc` | 16.2.0 | `-gnu` 目標的連結器 |
| Windows 版 FFmpeg | 沒有 | `BtbN/FFmpeg-Builds` 的 win64 LGPL 共享版 |

- 建議用 `x86_64-pc-windows-msvc` 與 `cargo-xwin`。理由：`widevinecdm.dll` 與系統的 COM 元件都是 MSVC 的 ABI。`cdm/shim.cpp` 實作 C++ 的 vtable 介面，用 MSVC 的 ABI 比較安全。**[不確定]** mingw 的 g++ 產生的 vtable 和 CDM 相容。
- `xwin` 下載的 MSVC CRT 與 Windows SDK 有 Microsoft 的授權條款。使用前要由使用者確認接受條款。**[lead 決定]**（10.1 節 L3）
- **[不確定]** `ring` 0.17.14、bindgen 產生 libav 的綁定，在 `cargo-xwin` 下是否成功。X1 的建置任務確認。
- 執行與測試不能在 Linux 做。Wine 不支援 PlayReady 與受保護的播放管線（**[不確定]**），本研究也不用 VM。單元測試在 Linux 執行，播放測試在使用者的 Windows 電腦上做。
- 本研究依 issue #99 的限制，沒有建置，沒有安裝 `cargo-xwin`。

---

## 6. 安裝方式

**結論：Microsoft Store 預期不可行。直接安裝可行。**

### 6.1 Microsoft Store

| 政策 | 內容 | 來源 |
|---|---|---|
| 10.1 | App 使用、存取或顯示第三方服務的內容時，必須有服務使用條款的明確許可 | MSP 第 10.1 節 |
| 11.2 | App 中的名稱、logo 與內容必須是自己的、有授權的，或權利人允許的 | MSP 第 11.2 節 |

- 判斷：本專案沒有服務的許可，不送 Store 審查。
- **[不確定]** 串流服務的使用條款是否禁止非官方用戶端。本研究沒有開啟服務的網域讀條款。

### 6.2 直接安裝

| 方式 | 內容 | 來源 |
|---|---|---|
| zip 加 `.exe` | 不用安裝程式。下載的檔案沒有簽章時，SmartScreen 顯示警告 | CSO |
| MSIX | 必須簽章。自簽的憑證要先安裝到電腦的信任清單 | CSO |
| Azure Artifact Signing | 每月約 9.99 美元。個人只限美國與加拿大 | CSO |
| OV 憑證 | 每年約 150～300 美元。全球都可以申請。私鑰必須放在硬體 | CSO |

- 建議：開發與 qa 用 zip 加 `.exe`。只裝在使用者自己的電腦，不公開散布。
- SmartScreen 的警告用「其他資訊 > 仍要執行」通過。這是單一檔案的確認，不是關閉安全機制。
- 安裝說明不可以有關閉 SmartScreen、Smart App Control 或 Defender 的步驟（REQ-XPL-020）。**[不確定]** Smart App Control 開啟時，是否擋下沒有簽章的 `.exe`。擋下時，改用自簽憑證，或由使用者決定是否購買憑證。
- 路徑 A 的 VMP 簽章要在 Authenticode 簽章之後（ECSVMP）。路徑 A 不可行，所以本專案不需要處理這個順序。

---

## 7. 播放進度回報、字幕、音軌

**結論：可行。** 協定部分沿用核心。路徑 B 的播放器部分要新寫。路徑 A 完全沿用 Linux 版。

### 7.1 播放進度回報

- 核心的 `events.rs` 已處理 start、keepAlive、engage、stop 的時機與內容。
- 路徑 B：用 `IMFMediaEngine::GetCurrentTime` 取得位置，用 `IMFMediaEngineNotify` 的事件取得播放、暫停、結束、錯誤。
- 播放結束時，核心送 license 的 release（`src/msl.rs` 的 `release`），Windows 層關閉 CDM 的工作階段。
- 視窗關閉或程式結束時：核心送 stop 與 release，以免占住播放名額（E123）。
- 硬體情境重設（睡眠、換螢幕）時，系統關閉 SL3000 的工作階段（CRPR）。Windows 層重建工作階段，核心重新取得 license。**[不確定]** 重新取得 license 是否占用新的播放名額。

### 7.2 字幕

- Netflix 的字幕是 WebVTT（`src/msl.rs:474` 的 profile `webvtt-lssdh-ios8`）。
- 沿用核心的 `subs` 解析，用現有的 `subs_render` 畫在 UI 圖層。UI 圖層在影片圖層上面（5.3 節）。
- 不用 Media Engine 的文字軌。理由：沿用 Linux 版的樣式與位置。

### 7.3 音軌

- Netflix 每種語言是 1 條音訊串流。
- 路徑 B：切換時，從音訊的 `SourceBuffer` 移除目前的資料，從目前位置送入另一條音訊串流的分段。**[不確定]** Media Engine 的 MSE 是否允許同一個 `SourceBuffer` 換成另一種編碼（例如 HE-AAC 換成 Dolby Digital Plus）。不允許時，重建 `SourceBuffer`。
- **[不確定]** Netflix 網頁版在 Edge 的音訊 profiles。T1-E 記錄。CAD 顯示 Edge 會查詢 Dolby Atmos（`DD+JOC`）的支援（`MicrosoftDrmCapabilities.js:40-51`）。

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 有條件可行 | 路徑 B：Media Engine 加 PlayReady 的 CDM。路徑 A 技術上可行 | X1 探測 |
| 2. license 要求 | 路徑 A 預期不可行。路徑 B 要實測 | 路徑 A 沒有合法的 VMP 簽章。PlayReady 依用戶端憑證判斷 | T1-C、T1-E、T3-W、T3-P |
| 3. DRM 元件 | 可行 | Windows 內建 PlayReady。Win32 程式的授權條件 **[不確定]** | X1 探測 |
| 4. 解析度 | 要實測 | 服務決定。網頁版在 Edge 最高 4K。照單全收 | T1-E、T3-P |
| 5. 共用核心 | 有條件可行 | 整個 Rust 程式編成 Windows 版。改 Linux 專用程式碼，新寫 `mfplay`，確認 `cargo-xwin` | X1 建置 |
| 6. 安裝 | 直接安裝可行。Store 預期不可行 | zip 加 `.exe` | 無 |
| 7. 進度、字幕、音軌 | 可行 | 核心與 `subs_render` 沿用 | X1 探測 |
| 整體 | 要實測，有條件可行 | 決定因素是 T3-P | T3-P |

### 8.2 任務拆分

T1 之前只派不需要帳號、不送請求到服務的任務。

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | T0 檢查（使用者） | Windows 電腦 | 第 9 節。不需要帳號 |
| 2 | T1-C、T1-E 實測（使用者，照決定 61） | Netflix 租約、Windows 電腦 | 第 9 節 |
| 3 | lead 決定 L3、L4 | T1 的結果 | 10.1 節。L1 已決定 |
| 4 | `X1-windows-build` | 3 | 改 5.2 節的 Linux 專用程式碼。用 `cargo-xwin` 建置 `x86_64-pc-windows-msvc`。Sintel 在 Windows 用現有的路徑 A 播放（Sintel 的 license 代理不檢查 VMP **[不確定]**） |
| 5 | `X1-windows-mfprobe` | 4 | `mfplay` 模組：Media Engine、MSE、PlayReady 的 CDM、DirectComposition。用 Microsoft 的公開 PlayReady 測試內容確認流程（T2） |
| 6 | T3-P 實測（qa 或使用者） | 5、Netflix 租約 | 第 9 節 |
| 7 | T3-W 實測（可選） | 4、Netflix 租約 | 第 9 節。只為記錄路徑 A 的結論 |
| 8 | `X1-windows-play` | T3-P 可行 | Netflix 的 manifest、license、進度回報、release |
| 9 | `X1-windows-ui` | 8 | 字幕、音軌切換、DirectComposition 的 UI 圖層 |

- 第 4 項不需要服務的帳號。可以在 T1 之前派，但伺服器拒絕 T3-P 時會浪費。照決定 61 的做法，T1 之前不派。
- Windows 版的建置與單元測試在 Linux 做。播放測試要使用者的 Windows 電腦。AGENTS.md 的 `tools/headless.sh` 不適用於 Windows。

### 8.3 對 `macos` 的影響

- 第 1.2 節與第 2.2 節適用 macOS：Chrome 的 Widevine CDM 在 macOS 也檢查 VMP（ECSVMP）。路徑 A 在 macOS 預期也不可行。
- macOS 的路徑 B 是 FairPlay，可以引用 IOS 第 1、3 節。Netflix 網頁版在 Mac 的 Safari 最高 4K（IOS 第 4 節 **[背景]**）。

---

## 9. 要實測的項目與使用者要準備的條件

### 9.1 使用者要準備的裝置與帳號

不需要帳號的項目：

| 項目 | 條件 | 用在 |
|---|---|---|
| Windows 電腦 1 台 | 實體電腦，不是 VM。Windows 11 x64（21H2 以上）。沒有修改系統的安全設定 | T0、T1、T2、T3、X1 |
| GPU 與驅動 | 支援 PlayReady SL3000。沒有時，只能測 SL2000 | T0、T3-P |
| 螢幕（可選） | 4K 與 HDCP 2.2。只用來確認最高解析度 | T3-P |
| Edge 與 Chrome | 最新版。Edge 是 Windows 內建 | T0、T1 |
| HEVC Video Extensions（可選） | Microsoft Store 上的付費擴充功能。只在網頁版宣告 HEVC 時需要 | T3-P |
| 傳檔方式 | 把 Linux 建置的 zip 傳到 Windows 電腦，例如 USB 隨身碟或網路分享資料夾 | T2、T3、X1 |

需要帳號的項目：

| 項目 | 條件 | 用在 |
|---|---|---|
| Netflix 帳號 | 現有的帳號。由 lead 發租約。4K 要含 4K 的方案 | T1-C、T1-E、T3 |
| Disney+ 帳號 | D1 之後 | T1-D |
| Microsoft 帳號（可選） | 只在安裝 HEVC Video Extensions 時需要 | T3-P |

### 9.2 實測項目

| 編號 | 前提 | 要確認什麼 | 步驟 | 停止條件與預期結果 |
|---|---|---|---|---|
| T0 | Windows 電腦，不需要帳號 | 電腦支援哪些 DRM | 1. 在 Edge 開啟 Shaka Player 的支援頁 https://shaka-player-demo.appspot.com/support.html 。2. 記下 `com.microsoft.playready.recommendation`、`com.microsoft.playready.recommendation.3000`、`com.widevine.alpha` 的結果。3. 在 Chrome 重複步驟 1～2。4. 記下 Windows 的版本與 GPU 型號 | 預期 Edge 有 SL2000。GPU 支援時有 SL3000。這個頁面不是串流服務 |
| T1-E | Netflix 租約，Windows 電腦 | Netflix 網頁版在 Edge 用的 DRM、解析度與 profiles | 1. 向 lead 申請租約。2. 在 Edge 開啟 Netflix 網站並登入。3. 選 1 部電影，按播放，等 60 秒。4. 按 `Ctrl+Alt+Shift+D` 開啟播放資訊，記下 DRM 種類與解析度。5. 開啟開發人員工具的「網路」，記下 manifest 請求的 `drmType`、`drmVersion`、profiles 名稱、`esnAccessor` 的前 2 段。6. 關閉分頁，歸還租約，確認 license 已釋放 | 不記錄 cookie、token、license 與 ESN 的完整值。預期 DRM 是 PlayReady |
| T1-C | Netflix 租約，Windows 電腦 | Netflix 網頁版在 Chrome 用的 DRM、解析度與 profiles | T1-E 的步驟 1～6，用 Chrome | 記下 Chrome 用 Widevine 還是 PlayReady。結果用在路徑 A 的 profiles 與 T3-W |
| T1-D | Disney+ 租約，Windows 電腦 | Disney+ 網頁版在 Edge 與 Chrome 用的 DRM | T1-E 的步驟 1～6 | 等 Disney+ 的帳號與租約工具準備好 |
| T2 | `X1-windows-mfprobe`，不需要服務的帳號 | Media Engine、MSE、PlayReady 的流程 | 1. 把探測程式的 zip 傳到 Windows 電腦。2. 播放 Microsoft 的公開 PlayReady 測試內容 60 秒（https://test.playready.microsoft.com ）。3. 記下 license 取得成功與否、安全等級、解析度 | 60 秒內出現畫面。log 沒有 challenge 與 license 的內容。**[不確定]** 測試伺服器提供 SL3000 的內容 |
| T3-P | T2 通過、Netflix 租約 | Netflix 是否把 PlayReady 的 license 發給本專案 | 1. 向 lead 申請租約。2. 用探測程式以 Edge 與 Windows 的身分取得 manifest（L1）。3. 送 1 次 license 請求。4. 記下結果：license 或錯誤碼。5. 有 license 時播放 60 秒，記下解析度與安全等級。6. 送 release，歸還租約，確認 license 已釋放 | 停止條件：第 4 步是錯誤 → 不重試，不改身分，路徑 B 判定不可行。最多送 1 次 license 請求 |
| T3-W | `X1-windows-build`、Netflix 租約 | Netflix 是否把 Widevine 的 license 發給沒有 VMP 的用戶端 | 1. 向 lead 申請租約。2. 用 Windows 版的 nfplay 以 Chrome 與 Windows 的身分取得 manifest。3. 送 1 次 license 請求。4. 記下結果。5. 送 release，歸還租約，確認 license 已釋放 | 停止條件：第 4 步是錯誤 → 不重試，路徑 A 判定不可行。預期被拒 |

- T1 由使用者在自己的電腦做（決定 61、62）。經 coordinator 向 lead 申請租約。
- T3 的探測程式不在 qa 的 Linux 主機上執行。由使用者在 Windows 電腦上執行，qa 依使用者回報的 log 寫報告。**[lead 決定]** 由誰執行。

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| Netflix 要求 VMP | 路徑 A 不可行 | 路徑 B。不偽造簽章，不借用 Chrome 的簽章檔 |
| Netflix 拒絕本專案的 PlayReady 請求 | 路徑 B 不可行 | 沒有原生的替代做法。做法 C（ECS 加 EVS）要 lead 決定 L2 |
| 電腦沒有 SL3000 | 解析度較低 | 用 SL2000，照服務給的規格播放。不宣稱 SL3000 |
| Disney+ 只用 Widevine 並要求 VMP | Disney+ 在 Windows 不可行 | 沒有替代做法 |
| Microsoft Store 拒絕 | 不能上架 | 直接安裝 zip |
| eframe 不能傳入自訂的 wgpu surface | UI 與影片疊不起來 | 改用 `egui-wgpu` 加 `winit` |
| `cargo-xwin` 建置失敗 | 不能在 Linux 建置 | 改用 `x86_64-pc-windows-gnu` 與 mingw。路徑 A 不用時，`cdm/shim.cpp` 不進 Windows 的建置 |
| 硬體情境重設 | 播放中斷 | 重建工作階段，重新取得 license |

### 10.1 要 lead 決定的項目

| 編號 | 問題 | 本研究的建議 |
|---|---|---|
| L1 | 路徑 B 的 User-Agent 寫 Chrome 還是 Edge | 已決定（lead，2026-12-14）：寫 Edge 與 Windows。理由見 2.1 節：身分跟著實際使用的 DRM 走，系統的 PlayReady 是 Edge 網頁版使用的 DRM。理由不是解析度或 HDR。profiles 只宣告路徑 B 實際支援而且 T1-E 記錄到的項目。HDR 與 4K 預設不宣告 |
| L2 | 路徑 B 被拒時，做法 C（WebView2 或 ECS 加 EVS 的 VMP 簽章）能不能用 | 身分已有結論（1.4 節）：WebView2 寫 Edge，ECS 寫 Chrome，都不算假冒瀏覽器。能不能用，本研究建議不用。理由：做法 C 的播放器是瀏覽器引擎，Rust 核心不在播放管線中。EVS 的簽章合法，但只能簽 ECS 的套件 |
| L3 | `cargo-xwin` 下載的 MSVC CRT 與 Windows SDK 要接受 Microsoft 的授權條款 | 由使用者確認接受。不接受時，改用 `x86_64-pc-windows-gnu` 與 mingw |
| L4 | T3 的探測程式由誰執行 | 由使用者在 Windows 電腦上執行，qa 依 log 寫報告。理由：qa 的環境是 Linux |

---

## 11. 查證紀錄

- 本研究的網路請求只有：GitHub（`gh api` 與網頁）、Microsoft Learn、crates.io、第三方網頁、搜尋引擎。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 本機的只讀檢查：`rustup target list --installed`、`which x86_64-w64-mingw32-gcc clang-cl lld-link`、`pacman -Q mingw-w64-gcc`、`Cargo.lock` 的版本。沒有執行建置。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
