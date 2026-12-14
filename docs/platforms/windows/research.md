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

## 2. license 伺服器對非官方 Windows 用戶端的要求

**結論：路徑 A 預期不可行。路徑 B 要實測，有條件可行。** 3 個最大風險的結論在 2.6 節。

### 2.1 判斷規則

依 lead 決定 55、56 與 REQ-XPL-025，Windows 版能用的身分如下：

- 協定：Windows 上 Chrome 或 Edge 的網頁協定。和手機不同，Netflix 網頁版在 Windows 的 Chrome 與 Edge 都能播放（NFHELP **[不確定]**）。
- User-Agent：瀏覽器家族與 Windows。不可以寫 Linux 或 macOS。
- ESN：網站給這個瀏覽器的字首。Linux 版從網站的 `esnAccessor` 取得（`src/msl.rs:202`）。
- DRM：未修改的 Widevine CDM 或系統的 PlayReady。

瀏覽器家族要配合 DRM：

| DRM | 用這個 DRM 的網頁用戶端 | User-Agent |
|---|---|---|
| Widevine（路徑 A） | Windows 的 Chrome | Chrome 與 Windows |
| PlayReady SL3000（路徑 B） | Windows 11 的 Chrome 140 以上，與 Edge | Chrome 或 Edge 與 Windows。**[lead 決定]**（10.1 節 L1） |
| PlayReady SL2000（路徑 B） | Edge | Edge 與 Windows |

- Chrome 在 Windows 只支援硬體的 PlayReady（SL3000），不支援軟體的 PlayReady（CRPR）。所以只有 SL2000 的電腦不可以宣稱 Chrome。
- 本專案的 App 不是 Chrome，也不是 Edge。用 PlayReady 時，2 個家族都和實際的 DRM 一致。要選哪一個，由 lead 決定。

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
| App 的身分 | PlayReady 的文件沒有寫到 App 簽章或 VMP 這類檢查。Windows 內建的 PlayReady 用戶端讓所有 App 免費使用 | PRDEV `developing-applications.md:122-124` |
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

---

第 1、3～11 節在下一個 commit 補上（REQ-XPL-001：第 2 節先完成）。
