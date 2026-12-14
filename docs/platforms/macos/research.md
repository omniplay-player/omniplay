# macOS 原生 player 可行性研究（X0-macos）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `macos`（Apple 晶片的 Mac 與 Intel 的 Mac）。

本文件只寫和前面 2 份研究不同的部分。相同的部分用下列代號引用：

- IOS：分支 `X0-ios` 的 `docs/platforms/ios/research.md`（lead 決定 62）。
- WIN：分支 `X0-windows` 的 `docs/platforms/windows/research.md`（lead 決定 63）。

判斷規則照 lead 決定 55、56、61～63。身分跟著實際使用的 DRM 與引擎走（決定 63 L1）。選路徑與瀏覽器家族的理由不可以是解析度或 HDR。

研究方式：只讀公開文件、開源程式與本機已有的 macOS SDK 標頭檔。研究期間沒有送請求到任何串流服務的網域。沒有登入，沒有下載受保護的內容或 CDM。沒有建置 macOS 版，沒有使用 VM。本文件沒有 token、cookie、API 金鑰、憑證或內容金鑰的實際值。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| IOS、WIN | 本專案的 iOS 與 Windows 研究。兩者的來源表也適用本文件（CAD、WK、ACKS、TN2454、FPSF、ECSVMP、ECS199、KNF、ISA919、CRCDM、ASRG、DPLUS） | 分支 `X0-ios`、`X0-windows` |
| NFMAC | 第三方報導：Netflix 在 Mac 的 4K 條件。2020 年的報導與 2026 年的整理 | https://appleinsider.com/articles/20/09/30/mac-with-t2-security-chip-required-to-play-4k-netflix-streams-in-macos-big-sur 、https://9to5mac.com/2020/10/01/4k-netflix-streaming/ 、https://www.online-tech-tips.com/fix-netflix-poor-video-quality/ （只取搜尋引擎的摘要，2026-12-14） |
| SDK | 本機的 macOS SDK 標頭檔：`AVContentKeySession.h`、`AVSampleBufferDisplayLayer.h`、`AVSampleBufferAudioRenderer.h`、`AVSampleBufferVideoRenderer.h`、`AVSampleBufferRenderSynchronizer.h`、`AVPlayer.h` | `~/.swiftpm/swift-sdks/darwin.artifactbundle` 的 `MacOSX.sdk`，`SDKSettings.json` 的版本 27.0 |
| LV | library validation：Apple 文件「Disable Library Validation Entitlement」，BrowserOS issue #3010 與 PR #3239 | https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.disable-library-validation 、https://github.com/browseros-ai/BrowserOS/issues/3010 、https://github.com/browseros-ai/BrowserOS/pull/3239 |
| OBJC2 | `objc2` 的交叉編譯說明。crates.io 的 `objc2` 0.6.5、`objc2-av-foundation` 0.3.2（有 `AVContentKeySession`、`AVSampleBufferDisplayLayer`、`AVSampleBufferAudioRenderer`、`AVPlayerLayer` 這些 feature） | https://docs.rs/objc2/latest/objc2/topics/cross_compiling/index.html 、https://crates.io （2026-12-14 讀取） |
| ZIG | `cargo-zigbuild` 0.25.0（2026-12-13）的 README | https://github.com/rust-cross/cargo-zigbuild |
| RCS | `apple-codesign`（`rcodesign`）0.29.0 的文件：簽章與公證 | https://gregoryszorc.com/docs/apple-codesign/stable/apple_codesign_rcodesign_notarizing.html |
| ARM | Apple「macOS Big Sur 11.0.1 Universal Apps Release Notes」：Apple 晶片上的 arm64 程式碼必須有簽章，ad-hoc 簽章也可以 | https://developer.apple.com/documentation/macos-release-notes/macos-big-sur-11_0_1-universal-apps-release-notes |
| GK | macOS 15 起不能用 Control 加按一下略過 Gatekeeper，改用「系統設定 > 隱私權與安全性 > 強制打開」 | https://www.idownloadblog.com/2024/08/07/apple-macos-sequoia-gatekeeper-change-install-unsigned-apps-mac/ |
| ADP | Apple Developer Program：每年 99 美元。Developer ID 憑證與公證只給付費會員 | https://flaviocopes.com/apple-developer-free-vs-paid/ 、https://developer.apple.com/support/compare-memberships/ |
| DDEV | 第三方的原生 macOS FairPlay 播放器實作紀錄 | https://dev.to/himanshukadian/why-encrypted-audio-silently-disappeared-in-kodi-on-macos-and-how-i-built-a-native-apple-fairplay-jmh （只取搜尋引擎的摘要） |
| 本 repo | `src/lib.rs`、`src/msl.rs`、`Cargo.toml`、`Cargo.lock` | 分支 `X0-macos` 的起點 `e2cfbd5` |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。說明中心的內容只取自第三方報導與搜尋引擎的摘要，標 **[不確定]**。
- DDEV 是其他專案的做法，標 **[背景]**。

### 0.2 標記

- **[不確定]**：文件或原始碼沒有直接證明。第 9 節有對應的實測項目。
- **[背景]**：官方 App 或其他專案的做法。只用來理解伺服器，不列為可採用的方案。
- **[lead 決定]**：本研究不能自己判定，要 lead 決定。第 10.1 節列出。

---

## 1. DRM 路徑與可用的 API

**結論：有條件可行。** 建議用路徑 B：AVContentKeySession 加 AVFoundation（FairPlay）。路徑 A（Widevine CDM）在技術上可行，但第 2.2 節判斷 license 伺服器預期拒絕。

### 1.1 2 條路徑

| 路徑 | 內容 | 解密與解碼 | 畫面 | 判斷 |
|---|---|---|---|---|
| A | 載入 Chrome 的 Widevine CDM（`libwidevinecdm.dylib`），呼叫 `DecryptAndDecodeFrame`。和 Linux 版相同 | CDM 在本程序中 | 在本程序記憶體中 | 技術上可行。license 預期被拒（第 2.2 節） |
| B | AVContentKeySession 加 `AVPlayer`（做法 A），或加 `AVSampleBufferDisplayLayer` 與 `AVSampleBufferAudioRenderer`（做法 B） | 系統 | 不回到本程序。系統直接畫到 Core Animation 的圖層 | 建議 |

- 做法 A 與做法 B 的內容同 IOS 第 1.3 節。lead 決定 62 L2 已把做法 B 列為受保護的播放管線，只在做法 A 失敗時使用。這個決定也適用 macOS。
- 不內嵌瀏覽器引擎（`WKWebView`、ECS）。理由同 lead 決定 63 L2：播放器是瀏覽器引擎，Rust 核心不在播放管線中。

### 1.2 路徑 A：和 Windows 的差異

路徑 A 的介面與 VMP 檢查同 WIN 第 1.2 節。macOS 的差異如下：

| 項目 | 內容 | 來源 |
|---|---|---|
| CDM 的位置 | Chrome 的 App 套件中：`Google Chrome Framework.framework/Libraries/WidevineCdm/_platform_specific/mac_arm64/`。旁邊有 `.sig` 檔 | LV（issue #3010） |
| library validation | 啟用 hardened runtime 的程式只能載入 Apple 或同一個 Team ID 簽章的函式庫。CDM 的簽章者是 Google。本專案的程式要有 `com.apple.security.cs.disable-library-validation` entitlement 才能載入 CDM | LV |
| VMP 的簽章順序 | macOS 先做 VMP 簽章，再做 Apple 的程式碼簽章。Windows 的順序相反 | ECSVMP |

- `disable-library-validation` 是本專案自己的 entitlement，不是使用者關閉系統的安全機制。Chromium 的 Plugin Helper 也用它（LV）。路徑 A 預期不可行，所以本專案不需要用它。
- **[不確定]** macOS 版的 CDM 是否支援 `DecryptAndDecodeFrame`。同 WIN 第 1.2 節。

### 1.3 路徑 B：macOS 的 API 版本

API 的用途同 IOS 第 1.1 節。下表只列 macOS 的最低版本，來自本機 SDK 的 `API_AVAILABLE` 標記。

| API | macOS 最低版本 | 來源 |
|---|---|---|
| `AVContentKeySession`、`AVContentKeySystemFairPlayStreaming` | 10.12.4 | SDK |
| `AVSampleBufferDisplayLayer` | 10.8 | SDK |
| `AVSampleBufferAudioRenderer`、`AVSampleBufferRenderSynchronizer` | 10.13 | SDK |
| `AVSampleBufferVideoRenderer` | 14.0 | SDK |
| `contentKeySession:didProvideContentKey:`（做法 B 取得 `AVContentKey`） | 11.3 | SDK |
| `AVSampleBufferAttachContentKey` | 標頭檔寫 10.10。macOS 27 起改用 `CMReadySampleBuffer.attach(contentKey:)` | SDK |
| `AVContentKey.externalContentProtectionStatus` | 14.4 | SDK |
| `AVPlayer.outputObscuredDueToInsufficientExternalProtection` | 10.12 | SDK |

- 做法 B 實際要 macOS 11.3 以上，因為要用上表的 `didProvideContentKey`。IOS 第 1.1 節的版本差異（ALU）在 macOS 也一樣。
- 本專案建議最低版本是 macOS 14.4。理由：可以用 `externalContentProtectionStatus` 查詢外接螢幕的保護狀態（第 4 節）。**[lead 決定]**（10.1 節 L3）
- Rust 可以直接呼叫上表的 API。`objc2-av-foundation` 0.3.2 有這些類別（OBJC2）。這和 iOS 不同。iOS 的 UI 是 Swift，macOS 的 UI 沿用 eframe（第 5 節）。

### 1.4 硬界線在 macOS 的做法

| 規則 | 做法 |
|---|---|
| 不用交回解密樣本的 API | 同 IOS 第 1.4 節：不用 `AVAssetReader`、`AVPlayerItemVideoOutput`、`MTAudioProcessingTap`、`AVAudioEngine` 的 tap 讀加密內容。路徑 A 照 Linux 版，影片只走 `DecryptAndDecodeFrame` |
| 不讀回解碼後的畫面 | 影片只輸出到 `AVPlayerLayer` 或 `AVSampleBufferDisplayLayer`。UI 圖層疊在上面（第 5.3 節），不讀影片圖層的內容。不用 ScreenCaptureKit 擷取本程式的視窗 |
| 音訊 | 路徑 B 的 PCM 不經過本程序。同 IOS 第 1.4 節 |
| 不取出金鑰 | 同 IOS 第 1.4 節：核心只轉送 SPC 與 CKC，不用持久金鑰，不做離線下載 |
| 不偽造身分 | 用系統的 FairPlay，不修改。bundle id 用本專案自己的值。路徑 A 不把 Chrome 的檔案交給 `VerifyCdmHost_0`（WIN 第 1.2 節）。不要求使用者關閉 SIP 或 Gatekeeper |

---

## 2. license 伺服器對非官方 macOS 用戶端的要求

**結論：路徑 A 預期不可行。路徑 B 要實測，有條件可行。** 3 個最大風險的結論在 2.5 節。

### 2.1 判斷規則

規則同 WIN 第 2.1 節：身分跟著實際使用的 DRM 與引擎走。

| 路徑 | 實際使用的 DRM | User-Agent | 對照決定 56 |
|---|---|---|---|
| A | Chrome 的 Widevine CDM | Chrome 與 macOS | 「用 Chrome 的 CDM 時寫 Chrome」 |
| B | 系統的 FairPlay。這是 Safari 網頁版使用的 DRM | Safari 與 macOS | 「寫實際使用的瀏覽器家族」。Safari 是用系統 FairPlay 的瀏覽器家族 |

- 和 iOS 不同，macOS 的 Safari 是 Netflix 網頁版支援的瀏覽器（NFMAC **[不確定]**）。所以 macOS 有網頁用戶端的身分可以用。
- macOS 的 Safari 在所有 Mac 上都送出 `Macintosh; Intel Mac OS X 10_15_7`，Apple 晶片的 Mac 也一樣（IOS 第 2.3 節的 UA）。這是 Safari 在 macOS 實際送出的字串，作業系統是 macOS，不是宣稱其他作業系統。lead 決定 62 L1 禁止的是在 iPad 用這個字串。本專案在 Mac 照抄 Safari 的字串。**[lead 決定]**（10.1 節 L1）
- Safari 網頁版有 4K 與 HDR（第 4 節）。本專案選 Safari 身分的理由是 FairPlay，不是 4K。處理方式同 WIN 第 2.1 節：manifest 的 profiles 只宣告路徑 B 在這台 Mac 實際支援而且 T1-S 記錄到的項目。HDR 與 4K 的 profiles 預設不宣告，要 lead 另外確認。

### 2.2 Netflix：路徑 A（Widevine 與 VMP）

內容同 WIN 第 2.2 節。macOS 的差異如下：

| 項目 | 內容 | 來源 |
|---|---|---|
| macOS 要求 VMP | castLabs 寫明：macOS 沒有 VMP 時，正式的串流服務通常不能播放。`PLATFORM_UNVERIFIED` 在 Linux 是正常狀態，在 macOS 表示正式服務不能用 | ECSVMP |
| Netflix 在 macOS | castLabs 的維護者實測：ECS 經 EVS 簽章後，Netflix 在 Windows 與 macOS 可以播放。沒有簽章時出現錯誤 | ECS199（WIN 第 2.2 節） |
| 合法取得 VMP 簽章的方式 | 同 WIN 第 2.2 節：Google 的授權合約、castLabs EVS、castLabs 3PL。3 種都不能用在本專案的 Rust 主程式 | ECSVMP |

- 判斷：路徑 A 預期不可行。本專案不偽造 VMP 簽章，不借用 Chrome 的簽章檔。**[不確定]** T3-W 確認。T3-W 是可選項目（第 9 節）。

### 2.3 Netflix：路徑 B（FairPlay）

FPS 憑證、license 網址、license 回應的格式、MSL 金鑰交換同 IOS 第 2.4 節。macOS 的差異如下：

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援 | Mac 的 Safari 在支援清單中，最高 4K | NFMAC **[不確定]** |
| 網頁版的 DRM | 網頁播放器用 EME 的 FairPlay（`com.apple.fps.3_0`），用 MSE 送入 fMP4 分段。和 iPad 的 Safari 相同 | CAD（IOS 第 2.3 節） |
| Safari 的實作 | WebKit 的 FairPlay 也呼叫系統的 AVContentKeySession。所以 DRM 部分和本專案的路徑 B 相同 | WK（IOS 第 2.1 節） |
| 4K 的條件 | Apple 晶片或 T2 晶片的 Mac 才有 4K。條件是硬體，不是 User-Agent。這表示 license 伺服器依 SPC 中的裝置資訊決定解析度 **[不確定]** | NFMAC |
| 原生 App 的先例 **[背景]** | 第三方在 macOS 用 AVContentKeySession 寫原生 FairPlay 播放器，用自己的 KSM | DDEV |

- FPS 憑證是公開金鑰，網頁用戶端本來就會下載，屬於公開協定（IOS 第 2.4 節）。本專案照網頁用戶端的方式取得，不從官方 App 取出，不寫死在程式碼。
- **[不確定]** KSM 能不能分辨原生 App 與 Safari 產生的 SPC。和 iOS 的風險相同（IOS 第 2.4 節）。KSM 拒絕時，本平台判定不可行，不嘗試讓 SPC 像 Safari 的 SPC。T3-F 確認。
- **[不確定]** Netflix 是否檢查 Safari 特有的訊號（例如網頁的指紋）。本專案只照公開協定送出請求，不模仿瀏覽器的指紋（同 WIN 第 2.3 節）。

### 2.4 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| Mac 的 Safari | 支援。行動瀏覽器不支援，但 macOS 的 Safari 支援 | DPLUS（IOS 第 2.5 節）**[不確定]** |
| 網頁版的 DRM | Safari 只有 FairPlay，所以預期用 FairPlay **[不確定]** | 推論 |
| 解析度 | 電腦瀏覽器最高 720p | D0 第 5 節（WIN 第 2.4 節） |

- Disney+ 在本專案還在研究階段（D0），沒有實作。結論：要實測。T1-D 的步驟和 T1-S 相同，等 Disney+ 的帳號與租約準備好再做。

### 2.5 3 個最大風險的結論

| 風險 | 結論 | 實測與停止條件 |
|---|---|---|
| R1. 路徑 A 的 VMP | 預期不可行。本專案沒有合法的 VMP 簽章。和 Windows 相同 | T3-W（可選）。停止條件：license 伺服器拒絕 → 路徑 A 不可行，不重試 |
| R2. 路徑 B 的 FPS 憑證與 license | 有條件可行。Mac 的 Safari 有網頁用戶端的身分。FPS 憑證與 license 網址屬於網頁協定。風險在 KSM 是否接受原生 App 的 SPC | T1-S 記錄網頁版的 DRM、profiles 與憑證的取得方式。T3-F 送 1 次 license 請求。停止條件：KSM 拒絕 → 路徑 B 不可行，macOS 判定不可行 |
| R3. 安裝 | Mac App Store 預期不可行（準則 5.2.2、5.2.3）。不經商店的安裝可行。Developer ID 簽章與公證要付費的開發者帳號，但不是必要條件 | 不需要實測。第 6 節 |

- 伺服器拒絕 T3-F 時：本平台判定不可行。pm 依 REQ-XPL-002 在 roadmap 記錄。研究停止。
- 本文件的第 1、3～7 節照 issue #110 的要求寫完。理由：路徑 B 的結論還不是「不可行」。

---

## 3. DRM 元件

**結論：路徑 B 可行。路徑 A 的元件可以取得，但沒有 VMP。**

| 元件 | 取得方式與授權 | 來源 |
|---|---|---|
| FairPlay（路徑 B） | 同 IOS 第 3 節：系統內建，App 經 AVContentKeySession 的公開 API 使用。不需要授權，不需要特殊的 entitlement | IOS、SDK |
| 4K 的硬體 | Apple 晶片或 T2 晶片的 Mac。其他 Intel Mac 預期拿到較低的解析度 | NFMAC **[不確定]** |
| Widevine CDM（路徑 A） | 從使用者已安裝的 Chrome 讀取 `libwidevinecdm.dylib`。本專案不散布。載入時要 `disable-library-validation`（第 1.2 節） | LV |
| Widevine 的 VMP | 沒有合法的取得方式（第 2.2 節） | ECSVMP |

- 本專案不修改 FairPlay 與 CDM，不要求關閉 SIP 或 Gatekeeper（REQ-XPL-020）。
- 和 Linux 版的差異：路徑 B 不載入任何 CDM 函式庫。`src/cdm.rs` 與 `cdm/shim.cpp` 不進 macOS 的建置。

---

## 4. 最高解析度與條件

**結論：要實測。** 解析度由服務依身分決定。本專案照服務給的規格播放（lead 決定 56），不另外要求較高的解析度。

| 條件 | 內容 | 來源 |
|---|---|---|
| Netflix 網頁版在 Mac 的 Safari | 最高 4K。條件：macOS 11 以上、Apple 晶片或 T2 晶片、4K 60 Hz 的螢幕、外接螢幕要 HDCP 2.2、含 4K 的方案 | NFMAC **[不確定]** |
| HDR | macOS 10.15.4 以上、支援 HDR 的 Mac 與螢幕。Dolby Vision 與 HDR10 | NFMAC **[不確定]** |
| Netflix 網頁版在 Mac 的 Chrome、Firefox | 最高 1080p。較早的資料寫 720p | NFMAC **[不確定]** |
| 外接螢幕的保護 | 同 IOS 第 4 節：保護不足時系統遮住畫面。macOS 10.12 起可以查 `outputObscuredDueToInsufficientExternalProtection`，14.4 起可以查 `externalContentProtectionStatus`。App 只能查詢，不可以宣告 | SDK |
| 路徑 A | Widevine 軟體 CDM（L3）。即使拿到 license，解析度預期最高 1080p **[不確定]** | NFMAC |
| Disney+ | 電腦瀏覽器最高 720p | D0 第 5 節 |
| 編碼 | profiles 只用 T1-S 記錄的 Safari 清單中、這台 Mac 實際支援的項目。HDR 與 4K 預設不宣告（2.1 節） | REQ-XPL-025 |

- 播放中的實際解析度：做法 A 從 `AVPlayerItem.presentationSize` 讀，做法 B 從送入的樣本格式讀。寫進 log，不讀畫面。

---

## 5. 共用核心的接法與建置工具

**結論：有條件可行。** 和 Windows 相同，現有的 Rust 程式（eframe、wgpu、cpal、libav）可以整個編成 macOS 版，不需要 UniFFI。路徑 B 的播放模組用 Rust 經 `objc2` 呼叫 AVFoundation。建置與簽章可以在 Linux 做，條件是使用者確認 Apple SDK 的使用條款（10.1 節 L2）。執行與播放測試要使用者的 Mac。

### 5.1 接法

| 部分 | macOS 的做法 |
|---|---|
| 核心（`msl`、`netflix`、`catalog`、`browse`、`nfsource`、`events`、`playreport`、`subs`、`poster`） | 沿用 |
| UI（`ui`、`subs_render`） | 沿用。eframe 的 wgpu 在 macOS 用 Metal 後端 |
| 音訊（`audio`，cpal） | 沒有加密的內容沿用。cpal 在 macOS 用 CoreAudio |
| 加密內容的播放 | 新模組 `avplay`：AVContentKeySession 加 `AVPlayer` 或 sample buffer 圖層。用 `objc2-av-foundation` 0.3.2（OBJC2）。放在平台目錄，用 `#[cfg(target_os = "macos")]` 編譯（REQ-XPL-024） |
| 沒有加密的內容 | `ffdec`（libav）照 lead 決定 54 沿用 |
| 路徑 A（`cdm`、`cdm/shim.cpp`） | 不進 macOS 的建置 |

- 和 iOS 的差異：iOS 的 App 是 Swift，核心經 UniFFI 接上（IOS 第 5.1 節）。macOS 的 App 本身就是 Rust，不需要 Swift 層。
- `TD-CORE-SPLIT` 對 macOS 不是必要條件。同 WIN 第 5.1 節。
- **[不確定]** 做法 A 要用 `AVAssetResourceLoaderDelegate` 提供本機的 HLS 播放清單。用 `objc2` 在 Rust 實作 Objective-C 的 delegate，比呼叫一般的方法複雜。X1 的探測任務確認。

### 5.2 要改的 Linux 專用程式碼

清單同 WIN 第 5.2 節。macOS 是 Unix，所以要改的比 Windows 少：

| 項目（WIN 第 5.2 節） | macOS |
|---|---|
| `XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME` | 改用 `~/Library/Application Support` 與 `~/Library/Caches` |
| `std::os::unix::fs::OpenOptionsExt` 的 `mode(0o600)` | 沿用 |
| `libc::sigaction`、`SIGHUP`、`libc::_exit` | 沿用 |
| `libc::mmap`、`libc::getrusage` | 沿用 |
| X11 的視窗處理（`src/ui.rs`） | macOS 不走這段 |
| `DEFAULT_CDM`（`src/lib.rs`） | 路徑 B 不用 CDM |
| `build.rs` 用 `pkg-config` 找 libav | 交叉編譯時指到 macOS 版的 FFmpeg（5.4 節） |
| `Cargo.toml` 的 eframe feature `wayland`、`x11` | 改成只在 Linux 啟用 **[不確定]** 這 2 個 feature 在 macOS 是否自動略過 |

- X1 的建置任務用 `cargo build --target aarch64-apple-darwin` 找出其他的錯誤。

### 5.3 路徑 B 的畫面合成

- `AVPlayerLayer` 與 `AVSampleBufferDisplayLayer` 都是 Core Animation 的圖層。wgpu 在 macOS 畫在 `CAMetalLayer` 上。2 個圖層放在同一個 `NSView` 的圖層樹中：影片在下，UI（字幕、控制列）在上。
- UI 圖層要設成不透明度可變（`CAMetalLayer` 的 `opaque` 設成 false），背景透明。
- 和 Windows 的 DirectComposition 相比，這是 macOS 的標準做法，不需要特殊的交換鏈。
- **[不確定]** eframe 0.38 是否讓 App 取得 `NSView` 並加入自己的圖層。不能時，改用 `egui-wgpu` 加 `winit` 自己建立視窗（同 WIN 第 5.3 節）。X1 的建置任務確認。

### 5.4 在 Linux 上建置與簽章

| 工具 | 本機現況（2026-12-14） | 用途 |
|---|---|---|
| Rust 目標 `aarch64-apple-darwin`、`x86_64-apple-darwin` | 沒有安裝 | Apple 晶片與 Intel 的 Mac |
| macOS SDK | 有。xtool 環境中的 `MacOSX.sdk` 27.0（`~/.swiftpm/swift-sdks/darwin.artifactbundle`） | `SDKROOT`。AVFoundation、Metal、CoreAudio 的標頭檔與 `.tbd` |
| `clang` | 23.1.5 | 編譯 `ring` 的 C 程式、`coreaudio-sys` 的 bindgen |
| 連結器 | `ld64.lld` 在 `/usr/bin`。也可以用 `rust-lld` | 連結 Mach-O |
| `cargo-zigbuild` | 沒有安裝。上游 0.25.0 | 替代做法。可以產生 `universal2-apple-darwin` |
| osxcross | 沒有安裝 | 替代做法 |
| `rcodesign` | 沒有安裝。上游 0.29.0 | 在 Linux 簽章與公證 |
| macOS 版 FFmpeg | 沒有 | 用 clang 加 SDK 從原始碼交叉編譯 LGPL 版 **[不確定]** |

建議的設定（OBJC2 的說明）：

- `rustup target add aarch64-apple-darwin`。
- `SDKROOT` 指到上表的 `MacOSX.sdk`。
- 連結器用 `rust-lld` 或 `ld64.lld`。C 程式用 `clang --target=arm64-apple-macos`。
- `PKG_CONFIG_PATH` 指到交叉編譯的 FFmpeg。

不確定的部分：

- **[不確定]** `ring` 0.17.14、`coreaudio-sys` 0.2.18 的 bindgen、libav 的 bindgen 在這個設定下是否成功。X1 的建置任務確認。
- **[不確定]** FFmpeg 能不能在 Linux 交叉編譯成 macOS 版。不能時，`ffdec` 在 macOS 先用 feature 關閉。Netflix 的內容都有加密，不經過 `ffdec`。這要改程式碼，由 lead 決定。
- Apple SDK 在非 Apple 硬體上使用的授權有爭議。同 IOS 第 5.3 節。**[lead 決定]**（10.1 節 L2）

簽章（RCS、ARM）：

| 方式 | 需要什麼 | 結果 |
|---|---|---|
| ad-hoc 簽章 | 不需要帳號。連結器或 `rcodesign sign` 產生 | Apple 晶片上的 arm64 程式碼必須有簽章，ad-hoc 也可以（ARM）。可以在使用者自己的 Mac 執行 |
| Developer ID 簽章加公證 | 付費的開發者帳號、Developer ID Application 憑證、App Store Connect 的 API 金鑰。要啟用 hardened runtime | 從網路下載後，Gatekeeper 顯示一般的確認對話方塊 |

- `rcodesign` 可以在 Linux 做 Developer ID 簽章與公證（`notary-submit`），不需要 Mac（RCS）。公證只能送 `.app` 或 zip，不能送單一的 Mach-O 檔。
- RCS 建議第一次公證用 Apple 的工具做。**[不確定]** 沒有 Mac 時，第一次公證能不能只用 `rcodesign` 完成。
- 執行與播放測試不能在 Linux 做。Linux 不能執行 macOS 程式，本研究也不用 VM。單元測試在 Linux 執行，播放測試在使用者的 Mac 上做。

### 5.5 Linux 建置探測的結果（X1-macos-buildprobe）

**結論：可行。** 在 Linux 上用 xtool 環境中的 `MacOSX.sdk` 27.0，可以產出連結 `AVFoundation.framework` 的 `aarch64-apple-darwin` 執行檔，組成 `.app`，再做 ad-hoc 簽章。不需要 Mac，不需要 Apple 帳號。執行、Gatekeeper 與公證不能在 Linux 驗證。

本探測只建置 1 個最小的程式。主專案的相依套件（`ring`、`coreaudio-sys` 的 bindgen、libav）不在範圍內。5.4 節的 **[不確定]** 項目照舊。

#### 5.5.1 程式與腳本

| 檔案 | 內容 |
|---|---|
| `tools/macos/probe/` | 獨立的 Cargo 專案，不在主 workspace 中。用 `objc2-av-foundation` 0.3.2 建立 1 個沒有項目的 `AVPlayer`，印出 `rate`。不播放內容 |
| `tools/macos/probe/.cargo/config.toml` | 預設目標 `aarch64-apple-darwin`。連結器 `ld64.lld` |
| `tools/macos/build-probe.sh` | 建置、組 `.app`、簽章、檢查。輸出 `tools/macos/out/Probe.app` |

環境（2026-12-14）：

| 項目 | 版本或路徑 |
|---|---|
| Rust | `rustc` 1.100.1。目標 `aarch64-apple-darwin` 用 `rustup target add` 安裝 |
| SDK | `~/.swiftpm/swift-sdks/darwin.artifactbundle` 的 `MacOSX.sdk` 27.0（`darwin-sdk-version.txt`：`epoch=4,darwinTools=1.1.0,oam=1.4.1`） |
| 連結器 | SDK 的 `toolset/bin/ld64.lld`（LLD 21.1.6）。系統的 `/usr/bin/ld64.lld`（LLD 23.1.5）也可以用 |
| 簽章工具 | `rcodesign` 0.29.0。安裝指令：`cargo install apple-codesign --version 0.29.0 --locked --bin rcodesign` |
| xtool | 1.22.2。原始碼 `~/Projects/xtool/xtool-testflight` 的 commit `5ecb327` |

#### 5.5.2 建置步驟

1. 安裝 Rust 目標：`rustup target add aarch64-apple-darwin`。
2. 把 `SDKROOT` 設成 `MacOSX.sdk` 的路徑。rustc 把它傳給連結器，成為 `-syslibroot`。
3. 把連結器設成 `ld64.lld` 的完整路徑：`CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER`。
4. 把連結器的類型設成 `-C linker-flavor=ld64.lld`：`CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS`。
5. 執行 `cargo build --release --target aarch64-apple-darwin`。
6. 組 `Probe.app/Contents/`：`MacOS/probe`、`Info.plist`、`PkgInfo`。
7. 執行 `rcodesign sign Probe.app`。沒有給憑證時，`rcodesign` 做 ad-hoc 簽章。

`tools/macos/build-probe.sh` 做完上面 7 步，再做 5.5.4 節的檢查。要改用系統的連結器時，設定 `LD64=/usr/bin/ld64.lld`。

試過的連結設定：

| 設定 | 結果 |
|---|---|
| 只設 `linker = "ld64.lld"` | 失敗。rustc 把它當成 `cc` 介面，傳 `-mmacosx-version-min=11.0.0`、`-Wl,-dead_strip`、`-nodefaultlibs`。`ld64.lld` 回報 `unknown argument`、`must specify -platform_version`、`missing or unsupported -arch arm64` |
| `-C linker-flavor=darwin-lld` | 失敗。stable 的 rustc 回報 `the linker flavor darwin-lld is unstable` |
| `-C linker-flavor=ld64` | 失敗。rustc 回報這個值無效 |
| `-C linker-flavor=ld64.lld` | 成功。rustc 傳 `-arch arm64`、`-platform_version macos 11.0.0 11.0.0`、`-syslibroot <SDKROOT>` |

連結器的警告：

- SDK 的 `ld64.lld`（LLD 21.1.6）印出 18 行 `This version of lld does not support linking for platform macOS. Proceed at your own risk.`。連結成功，輸出的檔案通過 5.5.3、5.5.4 節的檢查。
- 系統的 `ld64.lld`（LLD 23.1.5）沒有這個警告。
- **[不確定]** 原因：SDK 27.0 的 `.tbd` 列出 `arm64e.x1-macos` 等目標（例如 `usr/lib/libobjc.A.tbd`）。推測 LLD 21 不認得這些目標。
- 建議：主專案的 macOS 建置用 LLD 23 以上的 `ld64.lld`。

#### 5.5.3 執行檔（驗收條件 1）

`file` 的輸出：

```
Probe.app/Contents/MacOS/probe: Mach-O 64-bit arm64 executable, flags:<NOUNDEFS|DYLDLINK|TWOLEVEL|PIE|HAS_TLV_DESCRIPTORS>
```

`llvm-objdump --macho --dylibs-used` 的輸出：

```
/System/Library/Frameworks/AVFoundation.framework/Versions/A/AVFoundation (compatibility version 1.0.0, current version 2.0.0)
/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation (compatibility version 300.0.0, current version 5027.0.69)
/usr/lib/libobjc.A.dylib (compatibility version 1.0.0, current version 228.0.0)
/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1359.0.0)
```

`llvm-objdump --macho --bind` 的輸出（節錄）：

```
__DATA   __objc_classrefs   0x10004C268 pointer         0 AVFoundation     _OBJC_CLASS_$_AVPlayer
```

- `LC_BUILD_VERSION`：`platform macos`、`minos 11.0`、`sdk 11.0`。
- `objc2` 的預設做法在執行時用 `objc_getClass` 找類別。這時執行檔不參照 AVFoundation 的符號。探測程式啟用 `objc2` 的 `unstable-static-class` feature，所以連結器要從 `AVFoundation.tbd` 解析 `_OBJC_CLASS_$_AVPlayer`。上面的 bind 輸出證明連結器讀了 SDK 的 AVFoundation。
- 主專案不一定要啟用這個 feature。

#### 5.5.4 `.app` 與 ad-hoc 簽章（驗收條件 2）

結構：

```
Probe.app/Contents/Info.plist
Probe.app/Contents/MacOS/probe
Probe.app/Contents/PkgInfo
Probe.app/Contents/_CodeSignature/CodeResources
```

`rcodesign print-signature-info Probe.app` 的輸出（節錄）：

```
flags: CodeSignatureFlags(ADHOC)
identifier: dev.omniplay.probe
executable_segment_flags: ExecutableSegmentFlags(MAIN_BINARY)
- 'Info (1): 95d10e1fc3eca4f3137bf1c12081d5b13c8ef445a0e3f6e1ec4005d6ee4924d4'
- 'Resources (3): 6686de10a28a2fe11b36cbb86dcbacc827cfc4ea116b4dabf1845e5aee629e9b'
cms: null
```

`rcodesign verify` 的結果：**不能直接得到「通過」**。原因是 `rcodesign` 0.29.0 的 2 個限制：

- `verify` 只接受 Mach-O 檔，不接受 `.app`。`rcodesign verify tools/macos/out/Probe.app` 回報 `verify command only works on Mach-O binaries; provided path is a Bundle`。來源：`apple-codesign` 0.29.0 的 `src/cli/mod.rs` 第 1797～1803 行。
- ad-hoc 簽章有 1 個空的 CMS 區塊。`verify` 把空的區塊交給 CMS 解析器，所以一定回報 `CMS error: missing further values (at position 0)`，結束碼是 1。來源：`src/verify.rs` 第 273～275 行。同一個套件的 `signed_data()` 把空的區塊當成沒有 CMS（`src/embedded_signature.rs` 第 1524～1526 行），`verify` 沒有這樣做。`verify` 自己也印出警告：`the verify command is known to be buggy`。

對執行檔執行 `rcodesign verify Probe.app/Contents/MacOS/probe` 的輸出：

```
(the verify command is known to be buggy and gives misleading results; we highly recommend using Apple's tooling until this message is removed)
CMS error: missing further values (at position 0)
Error: problems reported during verification
```

為了證明 `verify` 有檢查程式碼的雜湊，把執行檔的副本改 1 個位元組（位移 20000）再執行 `verify`。它多回報 1 行：

```
code digest mismatch for entry 4; recorded digest 3d2caaf1…, actual 13dc02cb…
```

所以原本的檔案只有 CMS 那 1 個問題，程式碼的雜湊全部相符。

`build-probe.sh` 的檢查方式：

- 執行 `rcodesign verify`。輸出只有上面 3 行時算通過。多出任何一行就失敗。
- 用 `sha256sum` 算 `Info.plist` 與 `_CodeSignature/CodeResources` 的雜湊，和 code directory 的 `Info (1)`、`Resources (3)` 比對。2 個都相符才通過。

Apple 的 `codesign --verify` 只能在 Mac 執行。第一次在 Mac 測試時，執行 `codesign --verify --deep --strict -vv Probe.app` 確認。

#### 5.5.5 xtool 能不能打包 macOS 的 `.app`（驗收條件 3）

**結論：不能。** 用手動的方式組 `.app`（5.5.2 節第 6 步）。理由：

- `xtool help dev build` 的說明：`This command builds the SwiftPM-based iOS app in the current directory`。`--triple` 的預設值是 `arm64-apple-ios`。
- xtool 只建置 SwiftPM 的專案。`Packer.pack()` 從 `.build/<triple>/<configuration>` 取出 SwiftPM 的產物（`Sources/PackLib/Packer.swift` 第 176～224 行）。Cargo 的專案不在這個流程中。
- 主程式放在 `.app` 的根目錄，這是 iOS 的扁平結構（`Sources/PackLib/Planner.swift` 第 334～345 行）。macOS 的 `.app` 要放在 `Contents/MacOS/`。
- `cfBundleSupportedPlatforms` 認得 `macos`，但只改 `Info.plist` 的 `CFBundleSupportedPlatforms` 值（`Sources/PackLib/Packer.swift` 第 376～394 行）。目錄結構不變。

#### 5.5.6 不能在 Linux 驗證的部分

- 啟動：dyld 能不能載入 AVFoundation，`AVPlayer` 能不能建立。Linux 不能執行 Mach-O，本任務也不用 Darling 等相容層。
- Gatekeeper：ad-hoc 簽章的 App 從網路下載後，Gatekeeper 會擋下。使用者要在「系統設定 > 隱私權與安全性」按「強制打開」（GK）。用 `scp` 或 USB 複製、沒有隔離屬性的檔案不受影響 **[不確定]**。
- 公證：要付費的 Apple Developer Program（ADP），本任務沒有做。
- Apple 的 `codesign --verify`：只能在 Mac 執行。
- `x86_64-apple-darwin`（Intel 的 Mac）：本任務沒有建置。SDK 有 `x86_64-apple-macosx` 目標。

#### 5.5.7 不能在 Linux 建置時的替代做法

- 使用者的 Mac：安裝 Xcode 的 Command Line Tools、`rustup` 與 FFmpeg（Homebrew），直接執行 `cargo build --release`。
- 建置在使用者的 Mac 上做，所以 swe 不能自己建置，每次都要使用者執行。本探測證明 Linux 建置可行，所以這只在主專案的相依套件不能交叉編譯時使用。

---

## 6. 安裝方式

**結論：Mac App Store 不可行。不經商店的安裝可行。** 開發者帳號不是必要條件。

### 6.1 Mac App Store 與 TestFlight

- 準則 5.2.2、5.2.3 同 IOS 第 6.1 節。Mac App Store 用同一份準則（ASRG）。判斷：不送審查。
- Mac 的 TestFlight 內部測試要付費的開發者帳號，而且 App 要照 Mac App Store 的格式（App Sandbox）打包。本專案不需要 TestFlight，6.2 節的方式比較簡單。
- **[不確定]** 串流服務的使用條款是否禁止非官方用戶端。本研究沒有開啟服務的網域讀條款。

### 6.2 不經商店的安裝

| 方式 | 帳號 | 使用者的步驟 | 來源 |
|---|---|---|---|
| ad-hoc 簽章的 `.app`，用 USB 隨身碟或 `scp` 傳到 Mac | 不需要 | 複製到「應用程式」資料夾，按兩下開啟 | ARM |
| ad-hoc 簽章的 `.app`，從瀏覽器下載 | 不需要 | Gatekeeper 擋下第 1 次開啟。到「系統設定 > 隱私權與安全性」按「強制打開」，輸入密碼。macOS 15 起不能用 Control 加按一下略過 | GK |
| Developer ID 簽章加公證的 `.app` 或 `.dmg` | 付費的開發者帳號（每年 99 美元） | 按兩下開啟，在確認對話方塊按「打開」 | ADP、RCS |

- 建議：開發與 qa 用 ad-hoc 簽章的 `.app`，只裝在使用者自己的 Mac，不公開散布。
- **[不確定]** 用 USB 隨身碟或 `scp` 傳的檔案沒有 quarantine 屬性，不經 Gatekeeper 檢查。有 quarantine 屬性時，照上表第 2 列做。
- 安裝說明不可以有關閉 Gatekeeper、關閉 SIP，或用 `spctl` 改系統政策的步驟（REQ-XPL-020）。「強制打開」是單一 App 的確認，不是關閉安全機制。
- **[不確定]** 安裝說明能不能用 `xattr -d com.apple.quarantine` 移除 quarantine 屬性。本研究建議不用，改用「強制打開」。
- 路徑 A 的 VMP 簽章要在 Apple 簽章之前做（ECSVMP）。路徑 A 不可行，所以本專案不需要處理這個順序。

---

## 7. 播放進度回報、字幕、音軌

**結論：可行。** 同 IOS 第 7 節，差異如下。

| 項目 | macOS 的差異 |
|---|---|
| 播放進度回報 | 同 IOS 第 7.1 節。App 進入背景時 macOS 不停止播放。核心在視窗關閉或程式結束時送 stop 與 release，以免占住播放名額（E123）。睡眠時暫停 |
| 字幕 | 做法 A 與做法 B 都可以沿用核心的 `subs` 與 `subs_render`，畫在 UI 圖層（5.3 節）。這和 Windows 相同（WIN 第 7.2 節）。理由：沿用 Linux 版的樣式與位置 |
| 音軌 | 同 IOS 第 7.3 節。做法 A 用 `AVMediaSelectionGroup`，做法 B 清空 `AVSampleBufferAudioRenderer` 再送入另一條音訊串流 |
| 外接螢幕 | 換到沒有 HDCP 的螢幕時，系統遮住畫面。App 查 `outputObscuredDueToInsufficientExternalProtection`，在 UI 顯示原因（第 4 節） |

- **[不確定]** Netflix 網頁版在 Mac 的 Safari 用的音訊 profiles（HE-AAC、Dolby Digital Plus、Atmos）。T1-S 記錄。

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 有條件可行 | 路徑 B：AVContentKeySession 加 AVPlayer（做法 A）。做法 B 已由決定 62 L2 認可 | X1 探測 |
| 2. license 要求 | 路徑 A 預期不可行。路徑 B 要實測 | Mac 的 Safari 有網頁用戶端的身分。風險在 KSM 是否接受原生 App 的 SPC | T1-S、T3-F、T3-W（可選） |
| 3. DRM 元件 | 可行 | 系統內建的 FairPlay，公開 API | X1 探測 |
| 4. 解析度 | 要實測 | 服務決定。Safari 網頁版最高 4K。HDR 與 4K 預設不宣告 | T1-S、T3-F |
| 5. 共用核心 | 有條件可行 | 整個 Rust 程式編成 macOS 版。新寫 `avplay`（`objc2`）。在 Linux 交叉編譯與簽章要確認 | X1 建置 |
| 6. 安裝 | 不經商店可行。Mac App Store 不可行 | ad-hoc 簽章的 `.app`。開發者帳號可選 | 無 |
| 7. 進度、字幕、音軌 | 可行 | 核心與 `subs_render` 沿用 | X1 探測 |
| 整體 | 要實測，有條件可行 | 決定因素是 T3-F | T3-F |

### 8.2 任務拆分

T1 之前只派不需要帳號、不送請求到服務的任務。照決定 61、63，T1 之前不派 macOS 的開發任務。

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | T0 檢查（使用者） | Mac | 第 9 節。不需要帳號 |
| 2 | T1-S、T1-C 實測（使用者，照決定 61） | Netflix 租約、Mac | 第 9 節 |
| 3 | lead 決定 L1～L3 | T1 的結果 | 10.1 節 |
| 4 | `X1-macos-build` | 3 | 改 5.2 節的程式碼。在 Linux 建置 `aarch64-apple-darwin`，用 ad-hoc 簽章。在使用者的 Mac 播放 Sintel（沒有加密的路徑） |
| 5 | `X1-macos-avprobe` | 4 | `avplay` 模組：AVContentKeySession、做法 A 的本機 HLS 播放清單、Core Animation 的圖層合成。用 Sintel 確認做法 A（T2） |
| 6 | T3-F 實測（使用者） | 5、Netflix 租約 | 第 9 節 |
| 7 | T3-W 實測（可選） | 4、Netflix 租約 | 第 9 節。只為記錄路徑 A 的結論。路徑 A 要先加回 CDM 的建置，成本高。建議不做 |
| 8 | `X1-macos-play` | T3-F 可行 | Netflix 的 manifest、license、進度回報、release |
| 9 | `X1-macos-ui` | 8 | 字幕、音軌切換、外接螢幕的保護狀態 |

- 第 4 項不需要服務的帳號。照決定 61 的做法，T1 之前不派。
- 做法 A 的本機 HLS 播放清單產生器和 iOS 的 `X1-ios-drmprobe` 相同。先做的平台寫在核心，後做的平台沿用。

### 8.3 和 iOS、Windows 的共用

- FairPlay 的流程（SPC、CKC 的轉送）、做法 A 的播放清單產生器和 iOS 共用。
- Linux 專用程式碼的整理（設定檔的資料夾、`build.rs`）和 Windows 共用。

---

## 9. 要實測的項目與使用者要準備的條件

### 9.1 使用者要準備的裝置與帳號

不需要帳號的項目：

| 項目 | 條件 | 用在 |
|---|---|---|
| Mac 1 台 | 實體的 Mac，不是 VM。macOS 14.4 以上（10.1 節 L3）。Apple 晶片或 T2 晶片的 Mac 可以測 4K，其他 Mac 也可以測 1080p 以下。沒有關閉 SIP 或 Gatekeeper | T0、T1、T2、T3、X1 |
| Safari 與 Chrome | Safari 是內建。Chrome 只在 T1-C 與 T3-W 使用 | T0、T1 |
| 螢幕（可選） | 4K 與 HDCP 2.2。只用來確認最高解析度與外接螢幕的保護 | T3-F |
| 傳檔方式 | 把 Linux 建置的 `.app` 傳到 Mac，例如 USB 隨身碟或 `scp` | T2、T3、X1 |

需要帳號的項目：

| 項目 | 條件 | 用在 |
|---|---|---|
| Netflix 帳號 | 現有的帳號。由 lead 發租約。4K 要含 4K 的方案 | T1-S、T1-C、T3 |
| Disney+ 帳號 | D1 之後 | T1-D |
| Apple ID | 不需要。ad-hoc 簽章的 App 不用登入。Mac 本身的 Apple ID 和本專案無關 | 無 |
| Apple 開發者帳號（付費，可選） | 只在要 Developer ID 簽章與公證時需要。本機的 xtool 已登入 1 個付費帳號（IOS 第 9.1 節）。能否給本專案用，由使用者決定 | 公開散布時 |

### 9.2 實測項目

| 編號 | 前提 | 要確認什麼 | 步驟 | 停止條件與預期結果 |
|---|---|---|---|---|
| T0 | Mac，不需要帳號 | Mac 支援哪些 DRM | 1. 在 Safari 開啟 Shaka Player 的支援頁 https://shaka-player-demo.appspot.com/support.html 。2. 記下 `com.apple.fps`、`com.apple.fps.3_0`、`com.widevine.alpha` 的結果。3. 在 Chrome 重複步驟 1～2。4. 記下 macOS 的版本與 Mac 的型號（晶片） | 預期 Safari 有 FairPlay，Chrome 有 Widevine。這個頁面不是串流服務 |
| T1-S | Netflix 租約，Mac | Netflix 網頁版在 Safari 用的 DRM、解析度、profiles、FPS 憑證的取得方式 | 1. 向 lead 申請租約。2. 在 Safari 開啟 Netflix 網站並登入。3. 選 1 部電影，按播放，等 60 秒。4. 按 `Ctrl+Option+Shift+D` 開啟播放資訊，記下 DRM 種類與解析度。5. 開啟「網頁檢閱器」的「網路」，記下 manifest 請求的 `drmType`、`drmVersion`、profiles 名稱、`esnAccessor` 的前 2 段、FPS 憑證請求的路徑。6. 關閉分頁，歸還租約，確認 license 已釋放 | 不記錄 cookie、token、憑證、license 與 ESN 的完整值。預期 DRM 是 FairPlay。**[不確定]** 播放資訊的按鍵在 Safari 是否相同 |
| T1-C | Netflix 租約，Mac | Netflix 網頁版在 Chrome 用的 DRM 與解析度 | T1-S 的步驟 1～6，用 Chrome | 只為記錄路徑 A 的身分。預期 DRM 是 Widevine |
| T1-D | Disney+ 租約，Mac | Disney+ 網頁版在 Safari 用的 DRM | T1-S 的步驟 1～6 | 等 Disney+ 的帳號與租約工具準備好 |
| T2 | `X1-macos-avprobe`，不需要服務的帳號 | AVPlayer 能不能播放本機產生的 HLS 播放清單 | 1. 把探測程式的 `.app` 傳到 Mac。2. 播放 Sintel 的本機 HLS 播放清單 60 秒。3. 記下有沒有畫面、UI 圖層是否疊在影片上 | 60 秒內出現畫面。log 沒有 SPC 與 CKC 的內容 |
| T3-F | T1-S、T2 通過、Netflix 租約 | Netflix 的 KSM 是否接受本專案的 SPC | 1. 向 lead 申請租約。2. 用探測程式以 Safari 與 macOS 的身分取得 manifest。3. 送 1 次 license 請求。4. 記下結果：CKC 或錯誤碼。5. 有 CKC 時播放 60 秒，記下解析度。6. 送 release，歸還租約，確認 license 已釋放 | 停止條件：第 4 步是錯誤 → 不重試，不改身分，macOS 判定不可行。最多送 1 次 license 請求 |
| T3-W（可選） | `X1-macos-build` 加 CDM、Netflix 租約 | Netflix 是否把 Widevine 的 license 發給沒有 VMP 的用戶端 | 同 WIN 第 9.2 節的 T3-W，身分改成 Chrome 與 macOS | 停止條件：拒絕 → 不重試，路徑 A 判定不可行。預期被拒 |

- T1、T3 由使用者在自己的 Mac 做（決定 61、63 L4）。會取 license 的項目經 coordinator 向 lead 申請租約。qa 依使用者交回的 log 寫報告。
- 使用者沒有 Mac 時，研究保留，開發不派（plan.md 第 4 節第 6 點）。

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| Netflix 要求 VMP | 路徑 A 不可行 | 路徑 B。不偽造簽章，不借用 Chrome 的簽章檔 |
| KSM 拒絕原生 App 的 SPC | 路徑 B 不可行，macOS 不可行 | 沒有替代做法。不嘗試讓 SPC 像 Safari 的 SPC。不內嵌 `WKWebView`（決定 63 L2 的理由） |
| AVPlayer 不接受本機 HLS 播放清單 | 做法 A 不可行 | 做法 B（決定 62 L2） |
| Mac 不是 Apple 晶片或 T2 晶片 | 解析度較低 | 照服務給的規格播放。不宣稱較高的能力 |
| Mac App Store 拒絕 | 不能上架 | ad-hoc 簽章的 `.app`，或 Developer ID 加公證 |
| Linux 交叉編譯失敗 | 不能在 Linux 建置 | 在使用者的 Mac 建置（5.5.7 節） |
| FFmpeg 不能交叉編譯 | `ffdec` 不能建置 | macOS 版先關閉 `ffdec`。要 lead 決定 |
| eframe 不能加入自己的圖層 | UI 與影片疊不起來 | 改用 `egui-wgpu` 加 `winit` |
| Disney+ 在 Safari 不用 FairPlay | Disney+ 在 macOS 不可行 | 沒有替代做法 |

### 10.1 要 lead 決定的項目

| 編號 | 問題 | 本研究的建議 |
|---|---|---|
| L1 | 路徑 B 的 User-Agent 照抄 Mac 的 Safari 字串。這個字串在 Apple 晶片的 Mac 也寫 `Intel Mac OS X 10_15_7` | 照抄。理由：這是 Safari 在 macOS 實際送出的字串，作業系統是 macOS。決定 56 允許更新版本號，作業系統與瀏覽器家族不變。決定 62 L1 禁止的是在 iPad 用這個字串。HDR 與 4K 的 profiles 預設不宣告，同決定 63 L1 |
| L2 | 在 Linux 交叉編譯要用 xtool 環境中的 `MacOSX.sdk`。Apple SDK 在非 Apple 硬體上使用的授權有爭議 | 由使用者確認。不接受時，在使用者的 Mac 建置（5.5.7 節） |
| L3 | macOS 的最低版本 | macOS 14.4。理由：可以用 `externalContentProtectionStatus`。做法 B 最低要 11.3 |

---

## 11. 查證紀錄

- 本研究的網路請求只有：GitHub、Apple 開發者文件、crates.io、docs.rs、第三方網頁、搜尋引擎。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 本機的只讀檢查：`rustup target list --installed`、`which rcodesign zig cargo-zigbuild clang ld64.lld`、`clang --version`、`MacOSX.sdk` 的 `SDKSettings.json` 與 AVFoundation 標頭檔的 `API_AVAILABLE`、`Cargo.toml` 與 `Cargo.lock` 的版本。沒有執行建置。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
