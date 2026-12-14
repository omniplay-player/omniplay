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

## 3～11. 待寫

第 2 節先完成（REQ-XPL-001）。其他節在下一個 commit 補上。
