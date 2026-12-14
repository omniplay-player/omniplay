# iOS 原生 player 可行性研究（X0-ios）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `ios`（iPhone 與 iPad）。格式與判斷規則照 Android 的研究（分支 `X0-android` 的 `docs/platforms/android/research.md`，以下寫作 AND）。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有下載受保護的內容。沒有執行 xtool，沒有建置 App，沒有安裝到裝置。本文件沒有 token、cookie、API 金鑰、憑證或內容金鑰的實際值。

`tvos` 的研究引用本文件，只寫差異。所以第 1、3、5、7 節寫完整的共用內容。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| NFHELP | Netflix 說明中心「Netflix supported browsers and system requirements」（node 30081）與「How to use Netflix on your iPhone or iPad」（node 23927） | 只取搜尋引擎的摘要（2026-12-14），沒有開啟網頁 |
| CAD | 網頁播放器的反混淆程式 `hoonseokkim/netflix-cadmium-player`：`drm/KeySystemIds.js`、`drm/FairPlayEmeSessionAdapter.js`、`drm/FairPlayPsshBuilder.js` | https://github.com/hoonseokkim/netflix-cadmium-player commit `7d9605bcf178d2adfb70423f340bdab42099b472`（2026-03-28） |
| WK | WebKit 原始碼 `Source/WebCore/platform/graphics/avfoundation/objc/` 的 `CDMInstanceFairPlayStreamingAVFObjC.mm`、`SourceBufferPrivateAVFObjC.mm` | https://github.com/WebKit/WebKit commit `106b5f50b9c3f5b19045f0920134603e8abf1b78`（2026-12-14） |
| ACKS | Apple 開發者文件 AVFoundation：`AVContentKeySession`、`AVContentKeyRecipient`、`AVSampleBufferDisplayLayer`、`AVSampleBufferVideoRenderer`、`AVSampleBufferAudioRenderer`、`AVSampleBufferRenderSynchronizer`、`AVSampleBufferAttachContentKey`、`AVContentKey.externalContentProtectionStatus`、`AVPlayer.isOutputObscuredDueToInsufficientExternalProtection`、`AVAssetResourceLoaderDelegate`、`AVMediaSelectionGroup` | https://developer.apple.com/documentation/avfoundation （2026-12-14 讀取各頁的 JSON 版，例如 `https://developer.apple.com/tutorials/data/documentation/avfoundation/avcontentkeysession.json`） |
| TN2454 | Apple Technical Note TN2454「Debugging FairPlay Streaming」 | https://developer.apple.com/library/archive/technotes/tn2454/_index.html |
| FPSF | Apple 開發者論壇「What stops pirates from extracting the key from the CKC?」（FPS 憑證是公開金鑰的說明） | https://developer.apple.com/forums/thread/117504 |
| ALU | `alumbra` 專案 issue #20「Apple playback path: AVSampleBuffer* pipeline vs AVPlayer」 | https://github.com/LuisAhumadaMartens/alumbra/issues/20 |
| UA | iPadOS Safari 預設送出 Mac 的 User-Agent | https://51degrees.com/blog/missing-ipad-tablet-web-traffic 、https://www.flyn.to/blog/ipad-safari-mac-user-agent |
| ASRG | App Store 審查準則 5.2.2、5.2.3 | https://developer.apple.com/app-store/review/guidelines/ （2026-12-14 讀取摘要） |
| EU | Apple「Changes for apps in the European Union」與 2026-08 的公告 | https://developer.apple.com/support/apps-in-the-eu/ 、https://www.apple.com/newsroom/2026/08/apple-announces-changes-for-apps-in-the-european-union/ |
| FREE | 免費 Apple ID 的開發版限制（7 天、3 個 App） | Apple DTS 在論壇的回覆 https://developer.apple.com/forums/thread/724896 ，與第三方整理 https://mirrage.app/blog/sideload-apps-free-apple-id-7-days/ |
| RIOS | rustc 平台文件「`*-apple-ios`」 | https://doc.rust-lang.org/beta/rustc/platform-support/apple-ios.html |
| XT | xtool | https://github.com/xtool-org/xtool 最新 release `1.24.0`（2026-10-26）。本機是 `1.22.2` 與 `~/.claude/skills/xtool` 的修正版 |
| UNIFFI | UniFFI | https://github.com/mozilla/uniffi-rs 最新標籤 `v0.33.0` |
| DPLUS | Disney+ 手機瀏覽器不支援播放的第三方說明 | https://www.tomsguide.com/uk/news/disney-plus-app 、https://wdwnt.com/2025/11/disney-app-not-supported-older-apple-devices/ |
| D0 | 本專案的 Disney+ 研究 | `docs/disney/research.md`（分支 `D0`） |
| 本 repo | `src/msl.rs`、`src/nfsource.rs`、`src/events.rs`、`src/subs.rs`、`Cargo.toml`、`Cargo.lock` | 分支 `X0-ios` 的起點 `f188899` |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。說明中心的內容只取自搜尋引擎的摘要，標 **[不確定]**。
- CAD 是第三方整理的網頁播放器程式。本研究只用它理解網頁版在 Safari 用的 DRM 種類與 init data 的格式。
- 官方 App 的做法只當背景，標 **[背景]**。

### 0.2 標記

- **[不確定]**：文件或原始碼沒有直接證明。第 9 節有對應的實測項目。
- **[背景]**：官方 App 或其他專案的做法。只用來理解伺服器，不列為可採用的方案。
- **[lead 決定]**：本研究不能自己判定，要 lead 決定。第 10.1 節列出。

---

## 1. DRM 路徑與可用的 API

**結論：有條件可行。** 用 plan.md 第 2 節的路徑 B：AVContentKeySession 加 AVFoundation 的播放管線。解密與解碼都在系統中，影片畫面不回到本程序。條件有 2 個：

1. Netflix 的串流是 fMP4 檔，不是 HLS。要選 1.3 節的做法 A 或 B。
2. 做法 B 用 `AVSampleBufferDisplayLayer`，不是 `AVPlayer`。這個 API 是否算在 lead 決定 55 的「AVContentKeySession 加 AVPlayer」中，要 lead 決定。**[lead 決定]**（10.1 節 L2）

### 1.1 API

| API | 用途 | 最低版本 | 來源 |
|---|---|---|---|
| `AVContentKeySession`（key system `.fairPlayStreaming`） | 建立與追蹤內容金鑰的請求。用 `makeStreamingContentKeyRequestData(forApp:contentIdentifier:options:completionHandler:)` 產生 SPC，用 `AVContentKeyResponse` 放入 CKC | iOS 10.3 | ACKS |
| `processContentKeyRequest(withIdentifier:initializationData:options:)` | App 主動送入 init data，開始 1 個金鑰請求。做法 B 用它送入 FairPlay PSSH | iOS 10.3 | ACKS |
| `AVContentKeyRecipient` | 接收金鑰的物件。Apple 文件列出的實作類別是 `AVURLAsset` 與 `AVFragmentedAsset` | iOS 10.3 | ACKS |
| `AVPlayer` 加 `AVURLAsset` | 播放 HLS。FairPlay 的金鑰由 `EXT-X-KEY` 的 `skd://` 網址觸發 | iOS 10.3（搭配 AVContentKeySession） | ACKS、TN2454 |
| `AVAssetResourceLoaderDelegate` | 由 App 提供自訂網址的資料。做法 A 用它提供本機產生的 HLS 播放清單 | iOS 6 | ACKS |
| `AVSampleBufferDisplayLayer`、`AVSampleBufferVideoRenderer` | App 送入壓縮的影片樣本，系統解密、解碼、顯示。`AVSampleBufferVideoRenderer` 從 iOS 17 | iOS 8／iOS 17 | ACKS |
| `AVSampleBufferAudioRenderer` | App 送入壓縮的音訊樣本，系統解密、解碼、播放 | iOS 11 | ACKS |
| `AVSampleBufferRenderSynchronizer` | 讓影片與音訊用同一條時間軸 | iOS 11 | ACKS |
| `AVSampleBufferAttachContentKey` | 把 `AVContentKey` 附加到加密的樣本。系統用它解密 | iOS 14.5（ALU）。Apple 文件的版本欄寫 iOS 8，不一致 **[不確定]** | ACKS、ALU |

### 1.2 播放管線

1. Swift 層建立播放器（1.3 節的做法 A 或 B），影片輸出到系統的圖層。
2. 共用核心（Rust）處理登入、目錄、manifest、license 請求的組裝與解析、播放進度回報。
3. AVContentKeySession 產生 SPC。Swift 層把 SPC 交給核心。核心送 MSL 請求，傳回 CKC。Swift 層用 `AVContentKeyResponse` 把 CKC 交給系統。
4. 系統下載或接收加密的樣本，在系統內解密與解碼。畫面直接顯示在圖層。

- SPC 與 CKC 是不透明的位元組。核心只轉送，不解析內容金鑰。這和 Linux 版轉送 Widevine 的 challenge 與 license 相同。
- FPS 憑證照 2.4 節的方式取得，交給 `makeStreamingContentKeyRequestData(forApp:)`。

### 1.3 Netflix 的 fMP4 串流交給 AVFoundation

Netflix 的 manifest 是 JSON，每條串流是 1 個 fMP4 檔（`src/nfsource.rs` 的 `NfStream`）。網頁版在 Safari 用 MSE 送入分段（2.3 節）。AVPlayer 只用 HLS 播放 FairPlay 內容。所以有 2 種做法：

| 做法 | 內容 | 優點 | 風險 |
|---|---|---|---|
| A. 本機產生 HLS 播放清單，交給 `AVPlayer` | 核心讀每個 fMP4 檔的 `sidx`，產生 media playlist：`EXT-X-MAP` 指到 init 分段，每個分段用 `EXT-X-BYTERANGE` 指到 CDN 的原網址。`EXT-X-KEY:METHOD=SAMPLE-AES,URI="skd://…",KEYFORMAT="com.apple.streamingkeydelivery"`。主播放清單用 `EXT-X-MEDIA` 列出音軌與字幕。播放清單用自訂網址，由 `AVAssetResourceLoaderDelegate` 提供 | 符合 lead 決定 55 的「AVContentKeySession 加 AVPlayer」。音軌、字幕、AirPlay、子母畫面都由 AVPlayer 處理 | **[不確定]** AVPlayer 是否接受「播放清單用自訂網址，分段用 https」的組合。**[不確定]** Netflix 的 `cbcs` 樣本與 PSSH 是否符合 HLS 的 FairPlay 規格 |
| B. App 解析 fMP4，把加密的樣本送進 `AVSampleBufferDisplayLayer` 與 `AVSampleBufferAudioRenderer` | 核心下載分段，切成樣本（仍是加密狀態），Swift 層包成 `CMSampleBuffer`，附加 `AVContentKey`，送入圖層 | 和 Safari 的 MSE 做法相同（WK 的 `SourceBufferPrivateAVFObjC` 用 AVContentKeySession 與 sample buffer 圖層）。init data 照網頁版的 FairPlay PSSH 格式（CAD） | 不是 `AVPlayer`，要 lead 決定。字幕、音軌、同步要自己做。樣本解析要新寫（`src/mp4.rs` 是桌面用的） |

- 2 種做法都不把解密後的樣本交回程式：
  - 做法 A：分段由 AVPlayer 直接從 CDN 下載。
  - 做法 B：送入的樣本是加密的。系統在圖層內解密，圖層不提供讀回畫面的 API。
- 建議：X1 的探測任務先試做法 A。做法 A 失敗時，lead 決定能不能用做法 B。
- 本專案的 HLS `SAMPLE-AES` 與 AGENTS.md 的規則不衝突。AGENTS.md 判定「不支援」的是播放器自己拿金鑰解密的 HLS 加密。做法 A 的 `SAMPLE-AES` 只用 FairPlay 的 `skd://`，金鑰由系統的 FairPlay 處理，本專案拿不到。

### 1.4 硬界線在 iOS 的做法

| 規則 | 做法 |
|---|---|
| 不用交回解密樣本的 API | 不用 `AVAssetReader` 讀加密內容（FairPlay 內容也不允許）。不用 `AVPlayerItemVideoOutput` 讀畫面。不用 `AVAudioEngine` 的 tap、`MTAudioProcessingTap` 讀音訊 |
| 不讀回解碼後的畫面 | 影片只輸出到 `AVPlayerLayer` 或 `AVSampleBufferDisplayLayer`。不擷取畫面。FairPlay 內容在螢幕錄影與截圖中是黑色，由系統處理 |
| 音訊 | 做法 A 由 AVPlayer 播放。做法 B 由 `AVSampleBufferAudioRenderer` 解密與播放。2 種做法的 PCM 都不經過本程序。這比 Android 的 Media3（PCM 經過本程序，AND 第 1.4 節）更嚴格 |
| 不取出金鑰 | 核心只轉送 SPC 與 CKC。不印出它們的內容。不使用持久金鑰（`init(keySystem:storageDirectoryAt:)` 與 `makeSecureTokenForExpirationDate`），不做離線下載 |
| 不偽造身分 | 用系統的 FairPlay，不修改。bundle id 用本專案自己的值，不用官方 App 的值。不越獄 |

---

## 2. license 伺服器對非官方 iOS 用戶端的要求

**結論：iPhone 預期不可行。iPad 要實測，有條件可行。** 3 個最大風險的結論在 2.6 節。

### 2.1 判斷規則

依 lead 決定 55、56 與 REQ-XPL-025，iOS 版能用的身分只有 1 種：

- 協定：iOS 或 iPadOS 上的 Safari 使用的網頁協定。
- User-Agent：Safari 與 iOS（iPhone）或 iPadOS（iPad）。不可以寫 macOS。
- ESN：網站給這個 Safari 的字首。
- DRM：系統的 FairPlay（AVContentKeySession），不修改。Safari 也用 AVContentKeySession 播放 EME 內容（WK），所以 DRM 部分和瀏覽器相同。

不可以用的身分：

- 官方 App 的 bundle id、簽章、憑證、ESN 字首、API 金鑰。
- macOS Safari 的 User-Agent。這個 User-Agent 宣稱 macOS，屬於「宣稱其他作業系統」。2.3 節說明 iPad 的特殊情況。

### 2.2 Netflix：iPhone

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援的平台 | 支援的瀏覽器清單沒有 iPhone | NFHELP 的搜尋結果摘要 **[不確定]** |
| iPhone 的說明 | 說明中心的 iPhone 頁面只寫安裝 App。最新版 App 要 iOS 26 以上 | NFHELP node 23927 的搜尋結果摘要 **[不確定]** |
| 手機瀏覽器的行為 | 網站要求下載 App，不播放 | 第三方：https://pointerclicker.com/can-you-use-netflix-without-the-app/ |
| 唯一的繞過方式 | 開啟「要求桌面版網站」。這時 Safari 送出 Mac 的 User-Agent，違反 REQ-XPL-025，不採用 | UA |

- 判斷：iPhone 沒有網頁用戶端的身分可用。預期不可行。T1-P 確認。

### 2.3 Netflix：iPad

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援 | iPad 的 Safari 在支援清單中。條件是 iPadOS 14 以上，最高 1080p。直播要 Safari 15 以上 | NFHELP node 30081 的搜尋結果摘要 **[不確定]** |
| 其他 iPad 瀏覽器 | 清單只有 Safari | 第三方：https://www.keeprix.com/netflix/watch-netflix-without-app.htm |
| iPadOS Safari 的預設 User-Agent | iPadOS 13 起，Safari 預設「要求桌面版網站」，User-Agent 和 Mac 的 Safari 相同（`Macintosh; Intel Mac OS X 10_15_7`）。改成「要求行動版網站」時，User-Agent 寫 `iPad; CPU OS ...` | UA |
| 網頁版的 DRM | 網頁播放器用 EME 的 FairPlay（key system `com.apple.fps.3_0`）。init data 是播放器自己組成的 FairPlay PSSH（`fpsd` 方框），加密方式 `cbcs` | CAD `KeySystemIds.js:20-21`、`FairPlayPsshBuilder.js:94-175` |
| 網頁版的串流 | 網頁播放器用 MSE 送入 fMP4 分段，不是 HLS | CAD 的 README 與 `drm/` 目錄 |

- iPad 的問題在 User-Agent。iPad 的 Safari 預設宣稱 macOS。Netflix 可能用 User-Agent 以外的訊號（例如多點觸控）分辨 iPad，也可能把它當作 Mac。**[不確定]**
- 本專案的規則：User-Agent 只寫 iPadOS 的字串（「要求行動版網站」的格式）。T1-A 測試 iPad 的 Safari 在「要求行動版網站」時能不能播放。
  - 可以播放：iPad 有網頁用戶端的身分可用，繼續 2.4、2.5 節。
  - 只有桌面版的 User-Agent 能播放：本專案判定**不可行**，除非 lead 另外決定。理由：這個 User-Agent 宣稱 macOS。Safari 預設送出它，但 REQ-XPL-025 依實際的作業系統判斷。**[lead 決定]**（10.1 節 L1）。
- 解析度：網頁版在 iPad 最高 1080p（NFHELP **[不確定]**）。本專案照服務給的規格播放。
- **[不確定]** iPad 的 Safari 拿到的 ESN 字首。Linux 版從網站的 `esnAccessor` 取前 2 段（`src/msl.rs:301-311`）。T1-A 記錄字首。

### 2.4 FairPlay 的 FPS 憑證與 license 網址

| 項目 | 內容 | 來源 |
|---|---|---|
| FPS 憑證是什麼 | 服務向 Apple 申請的應用程式憑證。內容是公開金鑰，對所有使用者相同。私鑰與 ASk 只在服務的金鑰伺服器（KSM）上 | FPSF、TN2454 |
| 網頁用戶端怎麼拿到 | EME 的 `setServerCertificate` 需要它，所以網頁用戶端本來就會下載。下載的位置與方式（MSL 回應、固定網址或內嵌在程式）**[不確定]** | WK、CAD |
| license 網址 | Linux 版的 license 請求經 MSL 送到 `license` 端點（`src/msl.rs:524-545`）。網頁版在 Safari 用同一個 MSL 協定的機率高，`drmType` 與 profiles 不同 **[不確定]** | 本 repo、CAD |
| license 回應的格式 | 網頁播放器收到 JSON，`RESPONSES` 陣列中每把金鑰有 1 個 `PAYLOAD`。播放器把它改成 WebKit 的格式再交給 CDM | CAD `FairPlayEmeSessionAdapter.js:98-150` |
| MSL 金鑰交換 | Linux 版用 `ASYMMETRIC_WRAPPED`，不依賴 Widevine（`src/msl.rs:321`）。iOS 可以沿用 | 本 repo |

- 判斷：FPS 憑證與 license 網址屬於網頁用戶端的公開協定。網頁用戶端每次播放都會取得它們。本專案照網頁用戶端的方式取得，不從官方 App 取出，不寫死在程式碼。
- 這不違反「不取出金鑰」：憑證是公開金鑰，不是內容金鑰。內容金鑰只在 CKC 中，由系統的 FairPlay 解開，本專案拿不到。
- **[不確定]** 原生 App 的 AVContentKeySession 產生的 SPC，和 Safari 產生的 SPC 有沒有差別。公開文件沒有寫 SPC 的完整內容（SPC 格式在 NDA 的 FPS Server SDK 中）。如果 KSM 能分辨原生 App 與 Safari 並拒絕原生 App，本平台判定不可行。T3 確認。
- 本研究不分析 SPC 與 CKC 的內容。本專案只轉送它們，和 Linux 版轉送 Widevine 的 challenge 與 license 相同。

### 2.5 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 手機與平板瀏覽器 | 不支援在行動瀏覽器播放，要求安裝 App。Safari 只支援 macOS 版 | DPLUS **[不確定]** |
| 官方 App 的版本要求 **[背景]** | iOS 16.5 以上 | DPLUS |
| 串流格式 | HLS 加 fMP4 分段 | D0 第 2 節 |

- Disney+ 在本專案還在研究階段（D0），沒有實作。
- 結論：iPhone 與 iPad 都要實測，預期不可行。iPad 的 Safari 在桌面版模式可能可以播放，但那是 macOS 的身分，照 2.3 節的規則不採用。
- T1-D 的步驟和 T1-A 相同，等 Disney+ 的帳號與租約準備好再做。

### 2.6 3 個最大風險的結論

| 風險 | 結論 | 實測與停止條件 |
|---|---|---|
| R1. 網頁用戶端的身分 | iPhone 預期不可行。iPad 要實測：網頁版支援 iPad 的 Safari，但預設的 User-Agent 宣稱 macOS | T1-P、T1-A。停止條件：iPad 在「要求行動版網站」時不能播放，而且 lead 不另外決定 → 本平台不可行 |
| R2. FairPlay 的 FPS 憑證 | 憑證是公開金鑰，網頁用戶端本來就會下載，屬於公開協定。風險在 KSM 是否接受原生 App 的 SPC | T1-A 記錄憑證的取得方式（不記錄內容）。T3 送 1 次 license 請求。停止條件：KSM 拒絕 → 本平台不可行 |
| R3. 上架與安裝 | App Store 與 TestFlight 外部測試預期不可行（準則 5.2.2、5.2.3）。開發版安裝可行 | 不需要實測。第 6 節 |

- T1-A 的結果是「不能播放」時：本平台判定不可行。pm 依 REQ-XPL-002 在 roadmap 記錄。研究停止。
- 本文件的第 1、3～7 節照 issue #97 的要求寫完。理由：`tvos` 的研究會引用這些內容，而且 T1-A 之前結論還不是「不可行」。

---

## 3. DRM 元件

**結論：可行。** FairPlay Streaming 內建在 iOS 與 iPadOS 中。App 經 AVContentKeySession 的公開 API 使用，不需要向 Apple 取得授權，不需要自己帶 DRM 函式庫，不需要特殊的 entitlement。

| 項目 | 內容 | 來源 |
|---|---|---|
| 取得方式 | 系統內建。所有 iOS 10.3 以上的裝置都有 | ACKS |
| App 端要的東西 | 服務的 FPS 憑證（公開金鑰）與 license 網址。2 項都來自網頁用戶端的公開協定（2.4 節） | FPSF、2.4 節 |
| 服務端要的東西 | Apple 發給服務的 FPS 憑證私鑰、ASk 與 KSM。這是服務自己的事 | FPSF、TN2454 |
| 授權 | App 端不需要授權。FPS Server SDK 的開發用憑證不能播放受保護的內容，本專案也不需要它 | https://developer.apple.com/library/archive/qa/qa1967/_index.html |
| 安全等級 | FairPlay 沒有 Widevine 那樣的 L1、L3 分級。所有裝置都在系統的受保護管線中解密 | TN2454 **[不確定]** |

- 本專案不修改 FairPlay，不要求越獄，不要求關閉安全機制（REQ-XPL-020）。
- 和 Linux 版的差異：Linux 版載入 Chrome 的 Widevine CDM 函式庫（路徑 A）。iOS 版不載入任何 CDM 函式庫，`src/cdm.rs` 與 `cdm/shim.cpp` 不進 iOS 的建置。
- FPS Server SDK 26 在 2026-09 起把憑證從 RSA-1024 改成 RSA-2048，SPC 改成 v3（https://www.forasoft.com/learn/video-streaming/articles-streaming/fairplay-streaming-deep-dive ）。這是服務端與系統的事，App 只轉送。**[不確定]** 新舊 SPC 對本專案沒有影響。

---

## 4. 最高解析度與條件

**結論：要實測。** 解析度由服務依身分決定。本專案照服務給的規格播放（lead 決定 56），不另外要求較高的解析度。

| 條件 | 內容 | 來源 |
|---|---|---|
| Netflix 網頁版在 iPad 的 Safari | 最高 1080p | NFHELP **[不確定]** |
| Netflix 網頁版在 Mac 的 Safari **[背景]** | 最高 2160p。這是 macOS 的身分，本專案不用 | NFHELP **[不確定]** |
| Disney+ 網頁版在電腦 | 720p | D0 第 5 節 |
| HDCP 與外接螢幕 | license 可以要求外接螢幕有 HDCP。保護不足時系統遮住畫面，`AVPlayer.isOutputObscuredDueToInsufficientExternalProtection` 變成 true。iOS 17.4 起可以用 `AVContentKey.externalContentProtectionStatus` 查詢。App 只能查詢，不可以宣告 | ACKS |
| AirPlay | 做法 A：AVPlayer 支援 AirPlay，FairPlay 內容由系統處理。做法 B：sample buffer 圖層不支援 AirPlay 影片輸出 **[不確定]** | ACKS |
| 編碼 | manifest 請求的 profiles 只用 iPad Safari 請求的清單（REQ-XPL-025） | T1-A 記錄 |

- **[不確定]** 以 iPad Safari 身分播放時的實際解析度。只有 T1-A 證實可以播放時才有意義。
- 播放中的實際解析度：做法 A 從 `AVPlayerItem.presentationSize` 讀，做法 B 從送入的樣本格式讀。寫進 log，不讀畫面。

---

## 5. 共用核心的接法與建置工具

**結論：有條件可行。** Rust 核心編成 iOS 的靜態函式庫，包成 XCFramework 或 SwiftPM 的 binary target，經 UniFFI 產生 Swift 介面。條件有 2 個：先做 `TD-CORE-SPLIT`，並在 Linux 確認 Rust 的 iOS 交叉編譯。App 本體可以在 Linux 用 xtool 建置。

### 5.1 接法

| 做法 | 內容 | 判斷 |
|---|---|---|
| UniFFI | 從 Rust 定義產生 Swift 介面與 C 標頭 | 建議。和 Android 用同一份介面定義（AND 第 5.1 節）。最新標籤 `v0.33.0`（UNIFFI） |
| 手寫 C ABI | `extern "C"` 加 `cbindgen` 產生標頭 | 介面少時可用。目錄、播放、事件的介面多，維護成本高 |
| 用 Swift 重寫 | 重寫 MSL、目錄等 | 不建議。要維護 2 份協定程式碼 |

- Rust 目標：`aarch64-apple-ios`（裝置）。模擬器目標 `aarch64-apple-ios-sim` 在 Linux 沒有用，因為 Linux 不能執行 iOS 模擬器。
- 輸出：`staticlib`（`.a`）。xtool 的 App 是 SwiftPM 套件，用 `binaryTarget` 引用 XCFramework，或用 `linkerSettings` 連結 `.a`。**[不確定]** xtool 是否支援 `binaryTarget`。X1 的建置任務確認。

### 5.2 核心要移出的部分

和 AND 第 5.2 節相同。差異如下：

| 類別 | 模組或套件 | iOS |
|---|---|---|
| 核心 | `msl`、`netflix`（去掉 CDM 部分）、`catalog`、`catalog_gql`、`browse`、`nfsource`、`events`、`playreport`、`subs`、`poster` | 使用 |
| 做法 A 要新增 | HLS 播放清單產生器（讀 `sidx`，寫 media playlist） | 新增。可以放在核心，因為它是純文字處理 |
| 做法 B 要新增 | fMP4 樣本切割（加密的樣本，含 `senc` 的子樣本資訊） | 新增。不解密 |
| 桌面播放 | `cdm`、`engine`、`audio`、`video_out`、`ffdec`、`mp4`、`seek_index` | 不使用 |
| 桌面介面 | `ui`、`subs_render`、`rpassword`、`ctrlc` | 不使用，改用 SwiftUI 或 UIKit |

- 核心的加密套件（`rsa`、`aes`、`cbc`、`hmac`、`sha1`、`sha2`）是純 Rust。
- `ureq` 用 `rustls` 0.23.49 與 `ring` 0.17.14（`Cargo.lock`）。`ring` 有 C 與組合語言的程式，建置時要用 clang 編成 iOS 目標。
- REQ-XPL-024：核心用 `cargo build --target aarch64-apple-ios` 建置成功。

### 5.3 在 Linux 上建置

| 工具 | 現況 | 用途 |
|---|---|---|
| xtool | 本機有 `1.22.2` 與修正版（`~/.claude/skills/xtool`）。上游最新 `1.24.0` | 建置 SwiftPM 的 App、簽章、安裝到裝置、上傳 TestFlight |
| Darwin SDK | xtool 從 Xcode 的 `.xip` 取出。本機有 `iPhoneOS.sdk` 27.1（`~/.swiftpm/swift-sdks/darwin.artifactbundle`） | Swift 與 Rust 的 sysroot |
| 連結器 | SDK 套件附 `ld64.lld` | 連結 App |
| clang | 本機 23.1.5 | 編譯 `ring` 的 C 程式 |
| Rust 目標 `aarch64-apple-ios` | 本機沒有安裝。`rustup target add aarch64-apple-ios` | 編譯核心 |

- rustc 文件寫明 iOS 目標是交叉編譯，要 iOS SDK，在非 macOS 主機要設定 `SDKROOT`（RIOS）。
- 建議的設定：`SDKROOT` 指到 xtool 的 `iPhoneOS.sdk`。`CC_aarch64_apple_ios` 用 `clang --target=arm64-apple-ios -isysroot <SDK>`。`staticlib` 不需要 Rust 端的連結器，最後由 xtool 的 swiftc 與 `ld64.lld` 連結。
- **[不確定]** `ring` 用 Linux 的 clang 加 iOS SDK 編譯是否成功。X1 的建置任務確認。失敗時的替代做法：TLS 改用 Apple 的 `URLSession`，由 Swift 層代送 HTTP 請求（核心只組裝請求與解析回應）。
- 本研究依 issue #97 的限制，沒有執行 xtool，沒有安裝 Rust 目標。
- Apple SDK 的授權條款是否允許在非 Apple 硬體上使用，有爭議（https://github.com/axodotdev/cargo-dist/issues/74 ）。**[不確定]** 這是 xtool 整體的問題，本專案沿用使用者現有的 xtool 環境。

---

## 6. 安裝方式

**結論：App Store 不可行。TestFlight 內部測試有條件可行。開發版安裝可行。**

### 6.1 App Store 與 TestFlight

| 方式 | 判斷 | 來源 |
|---|---|---|
| App Store | 不可行。準則 5.2.2 要求 App 使用第三方服務時，有服務條款的明確許可，Apple 可以要求出示。準則 5.2.3 寫明串流影音可能違反使用條款 | ASRG |
| TestFlight 外部測試 | 不可行。外部測試要送 Beta App Review，適用同一份準則 | ASRG、`~/.claude/skills/xtool` |
| TestFlight 內部測試 | 有條件可行。內部群組不用送 Beta App Review，成員要是 App Store Connect 的使用者。條件：付費的開發者帳號 | `~/.claude/skills/xtool` 的「新 App 的 Apple 設定」第 7 步 |

- App 名稱、圖示不可以用服務的商標（REQ-XPL-023）。xtool skill 記錄 TestFlight 審查會擋商標名稱。
- **[不確定]** 串流服務的使用條款是否禁止非官方用戶端。本研究沒有開啟服務的網域讀條款。

### 6.2 開發版安裝與替代商店

| 方式 | 內容 | 來源 |
|---|---|---|
| xtool `dev run`，免費 Apple ID | profile 7 天後失效，要重新安裝。同一台裝置最多 3 個 App。每 7 天最多建 10 個 App ID | FREE |
| xtool `dev run`，付費開發者帳號（每年 99 美元） | profile 1 年。裝置要加入 Team 的裝置清單 | FREE、`~/.claude/skills/xtool` |
| 裝置設定 | 開啟「開發者模式」（iOS 16 起）。不需要越獄 | `~/.claude/skills/xtool` |
| 歐盟替代商店與網頁發布 | 只在歐盟的裝置。要付費開發者帳號、同意 Alternative Terms Addendum、通過 Notarization。網頁發布另有財務條件 | EU |

- xtool 把 bundle id 改成 `XTL-<帳號代碼>.<bundle ID>`。這是本專案自己的 bundle id，不是官方 App 的值。
- 建議：開發與 qa 用 xtool `dev run`。使用者已有付費開發者帳號時，用它避免 7 天的限制。
- 替代商店：使用者不在歐盟時不適用。不列入任務。
- 安裝說明不可以有越獄或關閉安全機制的步驟（REQ-XPL-020）。開發者模式不算關閉安全機制。

---

## 7. 播放進度回報、字幕、音軌

**結論：可行。** 做法 A 用 AVPlayer 的標準功能。做法 B 要自己做字幕與音軌切換。協定部分都沿用核心。

### 7.1 播放進度回報

- 核心的 `events.rs` 已處理 start、keepAlive、engage、stop 的時機與內容。
- 做法 A：Swift 層用 `AVPlayer.addPeriodicTimeObserver` 每 1 秒取得位置，用 `timeControlStatus` 的 KVO 取得播放與暫停，用 `AVPlayerItemDidPlayToEndTime` 取得結束。
- 做法 B：用 `AVSampleBufferRenderSynchronizer.currentTime()` 取得位置。
- 播放結束時，核心送 license 的 release（`src/msl.rs:555`），Swift 層釋放 AVContentKeySession。
- App 進入背景時：影片停止。核心送 stop 與 release，以免占住播放名額（E123）。

### 7.2 字幕

- Netflix 的字幕是 WebVTT（profile `webvtt-lssdh-ios8`，`src/msl.rs:474`）。
- 做法 A：主播放清單用 `EXT-X-MEDIA:TYPE=SUBTITLES` 列出字幕。HLS 要求分段的 WebVTT 播放清單。整個 WebVTT 檔可以當作 1 個分段。AVPlayer 用 `AVMediaSelectionGroup` 切換，由系統顯示，也支援系統的字幕樣式設定。**[不確定]** Netflix 字幕的位置與樣式在 AVPlayer 中的顯示結果。
- 做法 B：核心的 `subs` 解析 WebVTT，Swift 層在影片圖層上面畫文字。

### 7.3 音軌

- Netflix 每種語言是 1 條音訊串流。
- 做法 A：主播放清單用 `EXT-X-MEDIA:TYPE=AUDIO` 列出每種語言。AVPlayer 用 `AVMediaSelectionGroup` 切換。
- 做法 B：切換時清空 `AVSampleBufferAudioRenderer`，從目前位置送入另一條音訊串流的樣本。
- **[不確定]** Netflix 的音訊格式（HE-AAC、Dolby Digital Plus）在 iPad Safari 的 profiles 中有哪些。T1-A 記錄。

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 有條件可行 | AVContentKeySession 加 AVPlayer（做法 A）。做法 B 要 lead 決定 | X1 探測 |
| 2. license 要求 | iPhone 預期不可行。iPad 要實測 | iPhone 的 Safari 不播放。iPad 的 Safari 在支援清單中，但預設宣稱 macOS | T1-P、T1-A、T3 |
| 3. DRM 元件 | 可行 | 系統內建的 FairPlay，公開 API | X1 探測 |
| 4. 解析度 | 要實測 | 服務決定，iPad 網頁版最高 1080p。照單全收 | T1-A、T3 |
| 5. 共用核心 | 有條件可行 | UniFFI 加 `aarch64-apple-ios` 靜態函式庫。先做 `TD-CORE-SPLIT`。`ring` 的交叉編譯要確認 | X1 建置 |
| 6. 安裝 | 開發版可行。TestFlight 內部有條件可行。App Store 不可行 | xtool `dev run` | 無 |
| 7. 進度、字幕、音軌 | 可行 | 做法 A 用 AVPlayer 的標準功能 | X1 探測 |
| 整體 | iPhone 預期不可行。iPad 要實測 | 技術上可行。決定因素是第 2 節 | T1-A |

### 8.2 任務拆分

T1-A 之前只派不需要帳號、不送請求到服務的任務。

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | T1-A、T1-P 實測（qa） | Netflix 租約、iPad、iPhone（可選） | 第 9 節 |
| 2 | 依 T1-A 結果 | | 不可行：pm 在 roadmap 記錄，sa 修改條目，研究停止。可行：繼續下列任務。只有 iPad 可行時，平台範圍改成 iPadOS |
| 3 | `TD-CORE-SPLIT` | T1-A 可行（或 Android 先可行） | 依 5.2 節分出核心 crate。和 Android 共用 |
| 4 | `X1-ios-build` | 3 | SwiftPM 專案、`aarch64-apple-ios` 靜態函式庫、UniFFI 的 Swift 介面。xtool `dev build` 成功 |
| 5 | `X1-ios-drmprobe` | 4 | 用 Apple 的公開 FairPlay 測試串流或本專案自建的測試串流，確認 AVContentKeySession 的流程（T2）。用 Sintel 確認做法 A 的本機 HLS 播放清單能播放 |
| 6 | T3 實測（qa） | 5、Netflix 租約 | 第 9 節 |
| 7 | `X1-ios-play` | T3 可行 | Netflix 的 manifest、license、進度回報、release |
| 8 | `X1-ios-ui` | 7 | 目錄、設定檔、字幕、音軌的原生 UI |

- 第 5 項的測試串流：Sintel（`src/testcontent.rs`）是 Widevine 的 DASH，不能用 FairPlay 播放。它只能測沒有加密的 HLS 播放清單產生器。FairPlay 的流程要有提供 FPS 測試憑證的公開測試服務。**[不確定]** 有沒有不需要帳號的公開 FairPlay 測試串流。沒有時，FairPlay 的流程只能在 T3 確認。

### 8.3 對 `tvos` 的影響

- 第 1、3、5、7 節適用 tvOS。tvOS 也有 AVContentKeySession、AVPlayer 與 sample buffer 圖層（ACKS 的平台欄）。
- 第 2 節的判斷規則相同：tvOS 沒有 Safari。**[不確定]** tvOS 上是否有任何網頁用戶端的身分可用。預期不可行，由 `X0-tvos` 查證。
- 第 6 節：tvOS 的開發版安裝與 TestFlight 另外研究。

---

## 9. 要實測的項目與使用者要準備的條件

### 9.1 使用者要準備的裝置與帳號

不需要帳號的項目：

| 項目 | 條件 | 用在 |
|---|---|---|
| iPad 1 台 | iPadOS 17.4 以上（`externalContentProtectionStatus` 要 17.4）。沒有越獄 | T1-A、T2、T3、X1 |
| iPhone 1 台（可選） | iOS 17.4 以上。沒有越獄 | T1-P |
| USB 傳輸線或同一個網段 | xtool 安裝用 | T2、X1 |
| Linux 建置機 | xtool 與 Darwin SDK 已在目前的開發機上 | X1 |
| Mac 1 台（可選） | 用 Safari 的「網頁檢閱器」連到 iPad，記錄 T1-A 第 7 步的資料。沒有 Mac 時，改用開源的 `ios-webkit-debug-proxy`（https://github.com/google/ios-webkit-debug-proxy ）在 Linux 連線 **[不確定]**。2 種都不能用時，T1-A 只記錄第 6 步的結果 | T1-A |

需要帳號的項目：

| 項目 | 條件 | 用在 |
|---|---|---|
| Netflix 帳號 | 現有的帳號。由 lead 發租約 | T1-A、T1-P、T3 |
| Disney+ 帳號 | D1 之後 | T1-D |
| Apple ID | 安裝開發版要登入 xtool。免費帳號可以用，但 7 天後要重新安裝 | T2、T3、X1 |
| Apple 開發者帳號（付費，可選） | 避開 7 天的限制。TestFlight 內部測試要有。本機的 xtool 已登入 1 個付費帳號（`~/.claude/skills/xtool`）。能否給本專案用，由使用者決定 | X1 之後 |

### 9.2 實測項目

| 編號 | 前提 | 要確認什麼 | 步驟 | 停止條件與預期結果 |
|---|---|---|---|---|
| T1-A | Netflix 租約，iPad | Netflix 網頁版能不能在 iPad 的 Safari 以 iPadOS 的 User-Agent 播放 | 1. 向 lead 申請租約。2. 在 iPad 開啟「設定 > App > Safari > 要求桌面版網站」，確認關閉。3. 開啟 Netflix 網站並登入。4. 在網址列的選單確認目前是行動版網站。5. 選 1 部電影，按播放，等 30 秒。6. 記下畫面：播放、要求下載 App，或錯誤碼。7. 如果可以播放，用 Mac 的 Safari「網頁檢閱器」連到 iPad，記下 `esnAccessor` 的前 2 段、manifest 請求的 `drmType` 與 profiles、FPS 憑證的取得方式（請求的路徑，不記錄內容）。8. 關閉分頁，歸還租約，確認 license 已釋放 | 停止條件：第 6 步不能播放 → 本平台判定不可行（10.1 節 L1 的決定除外）。不記錄 cookie、token、憑證與 license 的內容 |
| T1-P | Netflix 租約，iPhone | Netflix 網頁版能不能在 iPhone 的 Safari 播放 | T1-A 的步驟 1～6、8 | 預期要求下載 App。iPhone 判定不可行 |
| T1-D | Disney+ 租約，iPad | Disney+ 網頁版能不能在 iPad 的 Safari 以 iPadOS 的 User-Agent 播放 | T1-A 的步驟 1～6、8 | 預期要求安裝 App |
| T2 | `X1-ios-build`，不需要服務的帳號 | AVContentKeySession 的流程與本機 HLS 播放清單 | 1. 用 xtool `dev run` 安裝探測 App。2. 播放沒有加密的測試 HLS（由 Sintel 的 fMP4 產生播放清單）60 秒。3. 如果有公開的 FairPlay 測試串流，播放 60 秒，記下 SPC 產生成功與否 | Sintel 在 60 秒內出現畫面。log 沒有 SPC 與 CKC 的內容 |
| T3 | T1-A 可行、T2 通過、Netflix 租約、iPad | Netflix 的 KSM 是否接受原生 App 的 SPC | 1. 向 lead 申請租約。2. 用探測 App 以 T1-A 記錄的身分取得 manifest。3. 送 1 次 license 請求。4. 記下結果：CKC 或錯誤碼。5. 有 CKC 時播放 60 秒，記下解析度。6. 送 release，歸還租約，確認 license 已釋放 | 停止條件：第 4 步是錯誤 → 不重試，不改身分，本平台判定不可行。最多送 1 次 license 請求 |

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| 服務不在 iPhone 的 Safari 播放 | iPhone 沒有網頁用戶端的身分 | 沒有替代做法。不用官方 App 的身分，不用「要求桌面版網站」的 User-Agent，不用 `WKWebView` 載入網站（`WKWebView` 也是 iOS 的瀏覽器，結果相同） |
| iPad 只在桌面版 User-Agent 播放 | 這個 User-Agent 宣稱 macOS | 沒有替代做法，除非 lead 決定 L1 |
| KSM 拒絕原生 App 的 SPC | 平台不可行 | 沒有替代做法。不嘗試讓 SPC 像 Safari 的 SPC |
| AVPlayer 不接受本機 HLS 播放清單 | 做法 A 不可行 | 做法 B，要 lead 決定 L2 |
| App Store 與 TestFlight 外部測試 | 違反準則 5.2.2、5.2.3 | xtool `dev run` 或 TestFlight 內部測試 |
| 免費 Apple ID 7 天失效 | qa 要每週重新安裝 | 付費開發者帳號 |
| `ring` 不能在 Linux 交叉編譯 | 核心建置失敗 | TLS 改由 Swift 的 `URLSession` 處理 |

### 10.1 要 lead 決定的項目

| 編號 | 問題 | 本研究的建議 |
|---|---|---|
| L1 | iPad 的 Safari 預設送出 Mac 的 User-Agent。如果 Netflix 只在這個 User-Agent 播放，本專案能不能用它 | 不能用。REQ-XPL-025 依實際的作業系統判斷，這個 User-Agent 宣稱 macOS。判定不可行 |
| L2 | `AVSampleBufferDisplayLayer` 加 `AVSampleBufferAudioRenderer` 加 AVContentKeySession（做法 B）算不算 lead 決定 55 的「AVContentKeySession 加 AVPlayer」 | 算在平台的受保護播放管線中。送入的樣本是加密的，系統解密與解碼，不交回程式。Safari 的 MSE 也用這個做法（WK）。建議 lead 把它加入決定 55 的清單，只在做法 A 失敗時使用 |

---

## 11. 查證紀錄

- 本研究的網路請求只有：GitHub（`gh api`）、Apple 開發者文件、第三方網頁、搜尋引擎。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 本機的只讀檢查：`~/.swiftpm/swift-sdks/darwin.artifactbundle` 的目錄與 `SDKSettings.json`、`clang --version`、`xtool --version`、`rustup target list --installed`。沒有執行建置。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
