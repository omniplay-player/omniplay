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
| ACKS | Apple 開發者文件 AVFoundation「AVContentKeySession」與「AVSampleBufferDisplayLayer」 | https://developer.apple.com/documentation/avfoundation/avcontentkeysession （2026-12-14 讀取摘要） |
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
