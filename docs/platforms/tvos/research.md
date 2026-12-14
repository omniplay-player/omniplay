# tvOS 原生 player 可行性研究（X0-tvos）

本文件照 `docs/platforms/plan.md` 第 5 節的範本，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `tvos`（Apple TV HD 與 Apple TV 4K）。

tvOS 和 iOS 同一組（plan.md 第 5 節）。和 iOS 相同的內容只引用 iOS 研究，本文件只寫差異。iOS 研究在分支 `X0-ios`，路徑是 `docs/platforms/ios/research.md`，以下寫作 IOS。判斷規則照 lead 決定 55、56、62。另外照「決定 61～65 補充」：預期不可行時直接無限延期，不排實測。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入。沒有執行 xtool，沒有建置 App，沒有安裝到裝置。本文件沒有 token、cookie、API 金鑰、憑證或內容金鑰的實際值。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| IOS | 本專案的 iOS 研究 | 分支 `X0-ios` 的 `docs/platforms/ios/research.md`（PR #98 PASS，lead 決定 62） |
| RK | 本專案的 Roku 研究（同樣沒有瀏覽器的電視平台） | 分支 `X0-roku` 的 `docs/platforms/roku/research.md` |
| ADOC | Apple 開發者文件的平台欄：`WKWebView`、`WebKit`、`UIWebView`、`TVMLKit`、`TVApplicationController`、`JavaScriptCore`、`AVContentKeySession`、`AVPlayerViewController` | https://developer.apple.com/documentation （2026-12-14 讀取各頁的 JSON 版，例如 `https://developer.apple.com/tutorials/data/documentation/webkit/wkwebview.json`） |
| TVSDK | tvOS SDK 的框架目錄與標頭 | 本機 xtool 的 Darwin SDK：`AppleTVOS27.0.sdk`（`~/.swiftpm/swift-sdks/darwin.artifactbundle/Xcode.app/Contents/Developer/Platforms/AppleTVOS.platform/Developer/SDKs/`）。只讀目錄與標頭 |
| TVB | 用私有 API 的 tvOS 瀏覽器範例 `tvOSBrowser` 與它的分支 | https://github.com/steventroughtonsmith/tvOSBrowser 、https://github.com/MichelLopez/tvOS-Browser （搜尋引擎的摘要與 README） |
| ASRG | App Store 審查準則 2.5.1（只用公開 API）、5.2.2、5.2.3 | https://developer.apple.com/app-store/review/guidelines/ |
| NFATV | Apple TV 上的 Netflix：只有官方 tvOS App，Apple TV 沒有瀏覽器 | App Store 的官方 App 頁面 https://apps.apple.com/us/app/netflix/id363590051 ，第三方 https://pigeoncast.com/blogs/apple-tv-web-browser 、https://www.vidikeep.com/netflix-tips/use-netflix-on-apple-tv.html （搜尋引擎的摘要） |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。
- 官方 App 的做法只當背景，標 **[背景]**。
- 標記 **[不確定]**、**[背景]** 的意思同 IOS 第 0.2 節。

### 0.2 範圍

| 項目 | 範圍 | 理由 |
|---|---|---|
| 裝置 | Apple TV HD、Apple TV 4K | 同一個 tvOS |
| 不包含 | AirPlay 與螢幕鏡像 | 播放在 iPhone、iPad 或 Mac 上執行，Apple TV 只顯示畫面。這不是 tvOS 的 player。iPad 與 Mac 各自的結論見 IOS 與 `X0-macos` |

### 0.3 本文件的寫法

- 第 2 節的結論是預期不可行。依 REQ-XPL-002，研究在第 2 節停止。
- 本文件只寫第 2 節、第 8 節（結論）與停止的理由（第 9 節）。第 1、3～7 節與遙控器輸入一節不寫，理由見第 9 節。

---

## 2. license 伺服器對非官方 tvOS 用戶端的要求

**結論：預期不可行，無限延期。** tvOS 沒有 Safari，也沒有公開的網頁元件，所以 tvOS 上沒有網頁用戶端的身分。Apple TV 上能取得 license 的身分只有各服務的官方 tvOS App。依決定 56 與 REQ-XPL-025，本專案不可以用官方 App 的身分。依決定 61～65 補充，不排實測。

### 2.1 判斷規則

規則和 IOS 第 2.1 節相同。tvOS 版能用的身分只有 1 種：

- 協定：tvOS 上的瀏覽器使用的網頁協定。
- User-Agent：實際的瀏覽器家族與 tvOS。不可以寫 iOS、iPadOS 或 macOS。
- ESN：網站給這個瀏覽器的字首。
- DRM：系統的 FairPlay（AVContentKeySession），不修改。

所以先要確認：tvOS 上有沒有瀏覽器，或有沒有公開的網頁元件。

### 2.2 tvOS 上的網頁元件

| 元件 | tvOS 的狀況 | 來源 |
|---|---|---|
| Safari | tvOS 沒有 Safari。Apple TV 沒有內建瀏覽器 | NFATV、TVSDK（tvOS SDK 的 181 個公開框架中沒有 `SafariServices.framework`。iOS SDK 有） |
| `WKWebView`（WebKit） | 平台欄只有 iOS、iPadOS、Mac Catalyst、macOS、visionOS，沒有 tvOS | ADOC |
| `WebKit.framework` | tvOS SDK 沒有這個框架。iOS SDK 有 | TVSDK |
| `UIWebView` | tvOS SDK 有標頭，但標成不可用：`UIWebView.h` 第 41 行 `API_UNAVAILABLE(tvos, macos, macCatalyst)` | TVSDK |
| TVMLKit | 用 JavaScriptCore 執行 JavaScript，畫面用 TVML 範本，不是 HTML 網頁。播放用 AVPlayer，沒有 EME 與 MSE。`TVApplicationController` 從 tvOS 18 起標成停用，文件寫「Please use SwiftUI or UIKit」 | ADOC |
| JavaScriptCore | 只有 JavaScript 引擎，沒有 DOM、EME、MSE | ADOC |

- 判斷：tvOS 沒有瀏覽器，也沒有公開的網頁元件。所以 tvOS 上沒有「實際的瀏覽器家族」可以寫在 User-Agent 中。
- TVMLKit 不是網頁用戶端。服務的網頁播放器要 EME 與 MSE（IOS 第 2.3 節），TVMLKit 沒有這 2 項。

### 2.3 私有 API 的瀏覽器

| 項目 | 內容 | 來源 |
|---|---|---|
| 做法 | `tvOSBrowser` 與它的分支用 `NSClassFromString(@"UIWebView")` 建立 tvOS 不公開的 `UIWebView`。早期的版本要修改 SDK 的 `Availability.h` | TVB |
| 安裝 | 只能用開發版安裝。App Store 只接受公開 API（準則 2.5.1） | TVB、ASRG |
| EME 與 FairPlay | `UIWebView` 是舊的 WebKit 介面。**[不確定]** tvOS 的私有 `UIWebView` 是否有 EME 與 MSE | TVB |

不採用。理由有 3 個：

1. 這不是 Apple 提供的瀏覽器，而是本專案用私有 API 自己做的瀏覽器。User-Agent 寫成 Safari，就是宣稱自己是其他瀏覽器（REQ-XPL-025）。這和 RK 第 2.1 節「在 channel 中做一個瀏覽器引擎」相同。
2. 服務的網頁版不支援 tvOS 的瀏覽器（2.4 節）。要播放，只能把 User-Agent 寫成 iPadOS 或 macOS。這是宣稱其他作業系統，違反 REQ-XPL-025 與決定 62 的 L1。
3. 用私有 API 等於關閉平台的限制，不符合 REQ-XPL-020 的精神。上架也不可行（準則 2.5.1）。

### 2.4 Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援的平台 | 電腦、iPad、Meta Quest。沒有電視與串流盒 | IOS 第 2.2、2.3 節 **[不確定]** |
| Apple TV 上的播放方式 | 只有官方 tvOS App **[背景]** | NFATV |
| 判斷 | 網頁協定要配合瀏覽器的身分。tvOS 沒有瀏覽器，所以沒有合法的網頁用戶端身分 | 決定 56、REQ-XPL-025 |

### 2.5 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 行動與電視的瀏覽器 | 不支援播放，要求安裝 App。Safari 只支援 macOS 版 | IOS 第 2.5 節 **[不確定]** |
| 判斷 | tvOS 沒有瀏覽器。結論同 Netflix | 2.2 節 |

### 2.6 DRM 與身分的關係

- tvOS 有 AVContentKeySession（tvOS 10.2 起）與 AVPlayer（ADOC）。DRM 路徑在技術上和 IOS 第 1 節相同。
- 問題不在 DRM，在身分。FairPlay 的 SPC 由系統產生，本專案不修改。但 manifest 與 license 請求要配合 1 個身分送出。tvOS 上沒有合法的身分可以配合。
- 不可以的做法：
  - 用官方 tvOS App 的 bundle id、簽章、ESN 字首或 API 金鑰。
  - User-Agent 寫 iPadOS、iOS 或 macOS 的 Safari。這是宣稱其他作業系統。
  - User-Agent 寫 tvOS 的 Safari。tvOS 沒有 Safari，這是宣稱不存在的瀏覽器。

### 2.7 結論與停止條件

| 服務 | 結論 | 實測 |
|---|---|---|
| Netflix | 預期不可行，無限延期。tvOS 沒有瀏覽器與公開的網頁元件，沒有網頁用戶端的身分 | 不排 |
| Disney+ | 預期不可行，無限延期。理由同 Netflix | 不排 |

| 情況 | 處理 |
|---|---|
| 現在 | 本平台無限延期。pm 依 REQ-XPL-002 在 roadmap 記錄。不請使用者實測。沒有替代身分 |
| Apple 在 tvOS 加入 Safari 或公開的 `WKWebView`，並且服務的網頁版支援它 | lead 重新評估。依 IOS 第 2.3 節的方式確認身分 |
| 有公開證據證明服務接受非官方的 tvOS 用戶端 | lead 重新評估 |

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 不研究（第 9 節） | 技術上同 IOS 第 1 節。tvOS 有 AVContentKeySession 與 AVPlayer（ADOC） | 不排 |
| 2. license 要求 | 預期不可行，無限延期 | tvOS 沒有瀏覽器與公開的網頁元件。官方 App 的身分不可以用 | 不排 |
| 3～7、遙控器輸入 | 不研究（第 9 節） | 研究在第 2 節停止 | 不排 |
| 整體 | 預期不可行，無限延期 | 決定因素是第 2 節 | 不排 |

### 8.2 最大風險

| 風險 | 結論 |
|---|---|
| 網頁用戶端的身分 | 預期不可行，無限延期。tvOS 沒有 Safari，沒有 `WKWebView`，`UIWebView` 標成不可用。私有 API 的瀏覽器不是合法的身分 |

### 8.3 任務拆分

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | pm 在 roadmap 記錄無限延期 | 現在 | 2.7 節 |
| 2 | lead 重新評估 | 2.7 節的條件之一成立 | 補完第 1、3～7 節與遙控器輸入一節 |

- 本平台無限延期。順序 2 之前不派開發任務，也不派探測任務。
- 不排使用者實測（決定 61～65 補充）。
- 不在 issue 範圍：iPad 的結論照 IOS 與決定 62。AirPlay 到 Apple TV 是 iPad 或 Mac 的播放，不改變本結論。

---

## 9. 停止的理由

- REQ-XPL-002：license 問題的結論是預期不可行時，研究停止。
- 第 1、3、5、7 節的技術內容和 IOS 相同，lead 重新評估時再寫差異：
  - 第 1、3 節：tvOS 有 AVContentKeySession 與 AVPlayer（ADOC），差異只在最低版本。
  - 第 4 節：電視的解析度與 HDCP。
  - 第 5 節：xtool 能不能建置 tvOS 的 App。本機的 Darwin SDK 有 `AppleTVOS27.0.sdk`（TVSDK）。本研究沒有執行 xtool。
  - 第 6 節：tvOS 的開發版安裝與 TestFlight。
  - 第 7 節：同 IOS 第 7 節。
  - 遙控器輸入（REQ-XPL-003 的 TV 段）：Siri Remote 與 focus engine。
- 這些項目都不能改變第 2 節的結論。所以本研究不寫。

---

## 10. 查證紀錄

- 本研究的網路請求只有：GitHub、Apple 開發者文件、App Store 網頁的搜尋摘要、第三方網頁、搜尋引擎。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 本機的只讀檢查：`~/.swiftpm/swift-sdks/darwin.artifactbundle` 中 `AppleTVOS27.0.sdk` 與 `iPhoneOS27.1.sdk` 的框架目錄，與 tvOS SDK 的 `UIKit.framework/Headers/UIWebView.h`。沒有執行建置。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
