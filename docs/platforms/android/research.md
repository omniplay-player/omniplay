# Android 原生 player 可行性研究（X0-android）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `android`（手機與平板）。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有下載受保護的內容，沒有安裝 Android SDK 或模擬器。本文件沒有 token、cookie、API 金鑰或內容金鑰的實際值。

Android 系列（`androidtv`、`firetv`）的研究引用本文件，只寫差異。所以第 1、3、5、7 節寫完整的共用內容。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| MDRM | Android API 參考 `android.media.MediaDrm` | https://developer.android.com/reference/android/media/MediaDrm（2026-12-14 讀取） |
| M3DRM | Media3 ExoPlayer 的 DRM 指南 | https://developer.android.com/media/media3/exoplayer/drm（2026-12-14 讀取） |
| M3 | Media3 原始碼 | https://github.com/androidx/media ，最新的 release 標籤 `1.12.0-rc01`（2026-11-25） |
| KNF | Kodi 附加元件 `plugin.video.netflix` 的 `resources/lib/utils/esn.py` | https://github.com/CastagnaIT/plugin.video.netflix commit `7accc24cfbf2bf798c037996119e08e6334d64cb`（2025-08-24） |
| KNFW | 同一專案的 Wiki「FAQ (Errors)」與「Expert settings」 | https://github.com/CastagnaIT/plugin.video.netflix/wiki |
| KFORUM | Kodi 論壇的 Netflix 附加元件討論串 | https://forum.kodi.tv/showthread.php?tid=329767 |
| GPP | Google Play 開發者政策「Device and Network Abuse」 | https://support.google.com/googleplay/android-developer/answer/9888379（2026-12-14 讀取） |
| ADV | Android 開發者驗證的公告 | https://developer.android.com/blog/posts/android-developer-verification-rolling-out-to-all-developers-on-play-console-and-android-developer-console（2026-03-30，2026-09-29 更新） |
| ADV27 | 開發者驗證 2027 年擴大到全球的報導 | https://www.heise.de/en/news/Starting-January-2027-Google-expands-Android-developer-verification-worldwide-11534186.html |
| D0 | 本專案的 Disney+ 研究 | `docs/disney/research.md`（分支 `D0`，commit `248ee07`） |
| 本 repo | `src/msl.rs`、`src/nfsource.rs`、`src/events.rs`、`src/subs.rs`、`Cargo.toml` | 分支 `X0-android` 的起點 `f188899` |
| 第三方 | 服務支援範圍的第三方網頁與搜尋結果摘要 | 各節列出網址 |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。說明中心的內容只取自搜尋引擎的摘要，標 **[不確定]**。
- KNF 以官方 Android App 的 ESN 連線（第 2.2 節）。本專案不可以照用。本文件只把它當作「伺服器怎麼判斷 Android 用戶端」的背景。

### 0.2 標記

- **[不確定]**：文件或原始碼沒有直接證明。第 9 節有對應的實測項目。
- **[背景]**：官方 App 或其他專案的做法。只用來理解伺服器，不列為可採用的方案。

---

## 1. DRM 路徑與可用的 API

**結論：可行。** 用 plan.md 第 2 節的路徑 B：MediaDrm 加 MediaCodec，經 Media3 ExoPlayer 使用。解密與解碼都在平台的管線中，影片畫面不回到本程序。限制是 Netflix 的 license 流程和 Media3 的預設流程不同，要自訂 DRM 工作階段的管理（1.3 節）。

### 1.1 API

| API | 用途 | 最低版本 | 來源 |
|---|---|---|---|
| `MediaDrm`（UUID `edef8ba9-79d6-4ace-a3c8-27dcd51d21ed`） | 開工作階段、產生 license 請求、放入 license、查安全等級與 HDCP | API 18。`openSession(int)`、`getMaxSecurityLevel()`、`getConnectedHdcpLevel()`、`getMaxHdcpLevel()` 是 API 28 | MDRM |
| `MediaCrypto` | 把 MediaDrm 的工作階段交給 MediaCodec | API 16 | MDRM |
| `MediaCodec`（安全解碼器，名稱以 `.secure` 結尾） | 在受保護的管線中解碼，輸出到 `Surface` | API 16 | MDRM |
| Media3 ExoPlayer | Widevine `cenc` 從 API 19，`cbcs` 從 API 25。DASH 與 HLS（只有 fMP4） | 同左 | M3DRM |
| Media3 `DrmSessionManagerProvider` | 換成自訂的 DRM 工作階段管理 | Media3 1.x | M3DRM「Using a custom DrmSessionManager」 |
| Media3 `MediaDrmCallback` | 自訂 license 請求的傳送方式。本專案在這裡把 challenge 交給共用核心，由核心包成 MSL 請求 | Media3 1.x | M3 `libraries/exoplayer/src/main/java/androidx/media3/exoplayer/drm/MediaDrmCallback.java` |

### 1.2 播放管線

1. Kotlin 層建立 ExoPlayer，影片輸出到 `SurfaceView`。
2. 共用核心（Rust）處理登入、目錄、manifest、license 請求的組裝與解析、播放進度回報。
3. MediaDrm 產生 challenge。Kotlin 層把 challenge 交給核心。核心送 MSL 請求，傳回 license。Kotlin 層把 license 交給 MediaDrm。
4. ExoPlayer 下載加密的分段，交給 MediaCodec 解密與解碼。畫面直接顯示在 `Surface`。

- license 請求與回應是不透明的位元組。核心只轉送，不解析內容金鑰。這和 Linux 版相同。
- 裝置憑證的佈建（provisioning）請求送到 Google 的佈建伺服器，不送到串流服務。Media3 的預設做法會處理。

### 1.3 和 Linux 流程的差異

- Linux 版先用預設 PSSH 產生 challenge，再把 challenge 放進 manifest 請求（`src/netflix.rs:257-267`，`src/msl.rs` 的 `manifest`）。
- Media3 的預設做法是在影片準備好之後，才用分段裡的 PSSH 產生 challenge。
- 做法有 2 種，X1 的探測任務決定：
  1. 自訂 `DrmSessionManager`：先開 MediaDrm 工作階段，產生 challenge，取得 manifest 與 license，再讓 ExoPlayer 用同一個工作階段。
  2. 用 Media3 的預設順序：manifest 請求不帶 challenge，之後用 `license` 端點與分段的 PSSH 另外請求。Linux 版已有「用片名 PSSH 重新請求」的路徑（`src/netflix.rs:175`、`234-239`）。**[不確定]** manifest 請求不帶 challenge 時，伺服器是否接受。
- 服務憑證（privacy mode）：Linux 版會設定服務憑證。**[不確定]** Media3 的預設 `FrameworkMediaDrm` 是否提供設定服務憑證的方法。如果沒有，用自訂的 `ExoMediaDrm`。

### 1.4 硬界線在 Android 的做法

| 規則 | 做法 |
|---|---|
| 不用交回解密樣本的 API | 不呼叫 `MediaDrm.getCryptoSession()`（`CryptoSession` 可以解密任意資料，MDRM）。不用 `MediaCodec` 的 ByteBuffer 輸出模式解碼影片。 |
| 不讀回解碼後的畫面 | 影片只輸出到 `SurfaceView`。不用 `ImageReader`、`TextureView` 讀取畫面，不擷取畫面。視窗設定 `FLAG_SECURE`。 |
| 音訊 | Media3 的 `MediaCodecAudioRenderer` 在本程序中把解碼後的 PCM 交給 `AudioTrack`。這是 Media3 的標準管線，AGENTS.md 已列為可用。本專案不加 `AudioProcessor`，不讀取 PCM。 |
| 不取出金鑰 | 核心只轉送 challenge 與 license。不印出 license 的內容。 |
| 不偽造身分 | 用系統的 Widevine，不修改。不改安全等級的宣告。選擇較低的安全等級（例如用 `openSession(int)` 開 L3）不算偽造，但不可以宣稱較高的等級。 |

---

## 2. license 伺服器對非官方 Android 用戶端的要求

**結論：要實測，預期不可行。** Netflix 與 Disney+ 都不在 Android 的瀏覽器播放。所以 Android 上沒有「網頁用戶端」的身分可用。

REQ-XPL-025 規定原生平台照平台瀏覽器的公開協定。服務只接受官方 App 時，判定不可行。實測 T1 確認瀏覽器的行為。T1 證實不能播放時，本平台判定不可行，研究依 REQ-XPL-002 停止。

### 2.1 判斷規則

依 lead 決定 55、56 與 REQ-XPL-025，Android 版能用的身分只有 1 種：

- 協定：Android 上的 Chrome 使用的網頁協定。
- User-Agent：Chrome 與 Android。不可以寫 Linux、Windows 或 ChromeOS。
- ESN：網站給 Android 上的 Chrome 的字首。
- DRM：系統的 Widevine（MediaDrm），不修改。Android 上的 Chrome 也用 MediaDrm 播放 EME 內容，所以 DRM 部分和瀏覽器相同。

不可以用的身分：

- 官方 App 的 ESN 字首（例如 `NFANDROID1-PRV-`、`NFANDROID2-PRV-`）、App id、簽章、API 金鑰。
- Chrome「要求電腦版網站」的 User-Agent。這個 User-Agent 宣稱 Linux 桌面，屬於「宣稱其他作業系統」。

### 2.2 Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援的平台 | Windows、Mac、Linux（不保證）、ChromeOS、iPad、Meta Quest。沒有 Android 手機與平板 | Netflix 說明中心「Netflix supported browsers and system requirements」（node 30081）的搜尋結果摘要 **[不確定]** |
| Android 的說明 | 說明中心的 Android 頁面只寫從 Google Play 安裝 App，沒有寫瀏覽器 | Netflix 說明中心 node 23939 的搜尋結果摘要 **[不確定]** |
| 手機瀏覽器的行為 | 在手機瀏覽器按播放，網站要求下載 App | 第三方：https://www.noteburner-video.com/articles-and-tips/watch-netflix-on-phone-without-app.html |
| 唯一的繞過方式 | 把瀏覽器切到電腦版網站。違反 REQ-XPL-025，不採用 | 第三方：https://www.tunesbank.com/video/watch-netflix-without-the-app.html |
| Android 上的非官方用戶端 **[背景]** | KNF 在 Android 用 `NFANDROID1-PRV-`（手機與平板）或 `NFANDROID2-PRV-`（TV）加裝置型號與 Widevine system id 組成 ESN | KNF `esn.py:125-197` |
| 裝置類別 **[背景]** | ESN 的類別字母：`P` 手機、`T` 平板、`C` ChromeOS 平板、`B` 機上盒、`E` 智慧螢幕 | KNF `esn.py:136-147` |
| 安全等級 **[背景]** | ESN 中有 `L3-` 表示 L3。L1 裝置的 ESN 沒有這段 | KNF `esn.py:150-152` |
| 解析度 **[背景]** | L1 且通過認證的 Android 裝置可到 4K。L3 或沒有認證的裝置是 540p | KFORUM、KNFW「Expert settings」 |

- 推論：Netflix 的伺服器依 ESN 字首分辨裝置類型，再決定 license 與解析度。Android 的 ESN 字首都屬於官方 App。
- 本專案在 Linux 用網站給 Chrome 的字首（`src/msl.rs:305-311` 從網站的 `esnAccessor` 取前 2 段）。Android 的 Chrome 如果拿不到播放頁，就沒有對應的字首。
- **[不確定]**：Android 上的 Chrome 打開網站時，`esnAccessor` 有沒有值，值的字首是什麼。網站可能給字首，但在播放前就要求下載 App。T1 記錄字首與播放結果。
- 只有網站真的在 Android 的 Chrome 播放時，本平台才可行。這時 license 請求由 MediaDrm 產生，內含裝置自己的憑證與真實的平台資訊。服務收到後照它的規則決定，本專案照單全收。

### 2.3 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 手機瀏覽器 | 不支援在手機與平板的瀏覽器播放，要求安裝 App | 第三方：https://www.technadu.com/what-devices-are-not-compatible-with-disney-plus/224293/ 與搜尋結果摘要 **[不確定]** |
| 電腦瀏覽器的解析度 | 720p | D0 第 5 節 |
| SG 的身分 **[背景]** | Android TV App 的 client id 與裝置註冊 | D0 第 0.2 節 |

- Disney+ 在本專案還在研究階段（D0），沒有實作。
- 結論和 Netflix 相同：要實測，預期不可行。T1 的步驟也適用 Disney+，等 Disney+ 的帳號與租約準備好再做。

### 2.4 Play Integrity 與裝置認證

- 官方 App 在 root 過或改過系統的裝置上，可能不能從 Google Play 安裝（Netflix 說明中心 node 23939 的搜尋結果摘要 **[不確定]**）。這是官方 App 與商店的限制，不是 license 伺服器的限制。
- license 伺服器看到的是 MediaDrm 產生的 challenge。challenge 裡有裝置的 Widevine 憑證（含 system id 與安全等級）。本專案不修改它。
- **[不確定]**：服務的 license 伺服器有沒有另外要求 Play Integrity 的判定。公開資料沒有寫。本專案不能產生官方 App 的 Play Integrity 判定，也不可以偽造。如果服務要求，判定不可行。

### 2.5 結論與停止條件

| 服務 | 結論 | 實測 |
|---|---|---|
| Netflix | 要實測，預期不可行。網頁版不在 Android 播放 | T1 |
| Disney+ | 要實測，預期不可行。網頁版不在手機瀏覽器播放 | T1（Disney+ 版） |

- T1 的結果是「網站要求下載 App，不播放」時：本平台判定不可行。pm 依 REQ-XPL-002 在 roadmap 記錄。研究停止。
- T1 的結果是「Chrome 可以播放」時：記下 ESN 字首與 manifest 請求的 profiles，照第 8 節拆任務。
- 本文件的第 1、3～7 節照 issue #95 的要求寫完。理由：`androidtv`、`firetv` 的研究會引用這些內容，而且 T1 之前結論還不是「不可行」。

---

## 3. CDM 與 DRM 元件

**結論：可行。** Widevine 內建在經過 Google 認證的 Android 裝置中。App 經 `MediaDrm` 的公開 API 使用，不需要向 Google 取得授權，也不需要自己帶 CDM 函式庫。

| 項目 | 內容 | 來源 |
|---|---|---|
| 取得方式 | 系統內建。App 用 `MediaDrm.isCryptoSchemeSupported(UUID)` 檢查 | MDRM |
| 裝置憑證 | 第 1 次使用時，MediaDrm 產生佈建請求。App 把請求送到 Google 的佈建伺服器 | MDRM「Provisioning server」段落 |
| 授權 | App 端不需要授權。license 伺服器端的 Widevine 授權是服務自己的事 | MDRM |
| 安全等級 | L1 在硬體的 TEE 中解密與解碼。L3 用軟體的白箱加密 | MDRM 的 `SECURITY_LEVEL_*` 常數 |
| 沒有 Widevine 的裝置 | 部分沒有 Google 認證的裝置或自訂 ROM | **[不確定]** |

- 本專案不修改 Widevine，不要求 root，不要求關閉安全機制（REQ-XPL-020）。
- 和 Linux 版的差異：Linux 版載入 Chrome 的 Widevine CDM 函式庫（路徑 A）。Android 版不載入任何 CDM 函式庫，`src/cdm.rs` 與 `cdm/shim.cpp` 不進 Android 的建置。
- **[不確定]** Widevine 在新版 Android 是否經 Google Play 系統更新（Mainline 模組）更新。這不影響可行性。

---

## 4. 最高解析度與條件

**結論：要實測。** 解析度由服務依身分與裝置決定。本專案照服務給的規格播放（lead 決定 56），不另外要求較高的解析度。

| 條件 | 內容 | 來源 |
|---|---|---|
| L1 與通過服務認證的裝置 **[背景]** | 官方 App 在 Netflix 可到 4K | KFORUM |
| L3 或沒有認證的裝置 **[背景]** | 官方 App 身分在 Netflix 是 540p | KFORUM、KNFW |
| 網頁版在電腦 | Disney+ 是 720p | D0 第 5 節 |
| HDCP | 外接螢幕時，平台依 license 的規則檢查 HDCP。App 可以用 `getConnectedHdcpLevel()` 查詢，不可以宣告 | MDRM |
| 編碼 | manifest 請求的 profiles 只用 Android 上的 Chrome 請求的清單（REQ-XPL-025） | T1 記錄 |

- **[不確定]** 以 Android 上的 Chrome 身分播放時的解析度。只有 T1 證實可以播放時才有意義。
- 播放中的實際解析度：從 ExoPlayer 的 `videoFormat` 讀寬與高，寫進 log。不讀畫面。

---

## 5. 共用核心的接法與建置工具

**結論：有條件可行。** Rust 核心可以編成 Android 的共享函式庫，經 UniFFI 產生 Kotlin 介面。條件是先做 `TD-CORE-SPLIT`，把桌面專用的相依套件移出核心。整套工具都能在 Linux 上執行。

### 5.1 接法

| 做法 | 內容 | 判斷 |
|---|---|---|
| UniFFI | 從 Rust 定義產生 Kotlin 介面 | 建議。介面多（目錄、播放、事件），手寫 JNI 的維護成本高。最新標籤 `v0.33.0`。https://github.com/mozilla/uniffi-rs |
| `jni` crate | 手寫 JNI | 介面少時可用。最新版 `v0.22.4`（2026-03-16）。https://github.com/jni-rs/jni-rs |
| 用 Kotlin 重寫 | 重寫 MSL、目錄等 | 不建議。要維護 2 份協定程式碼 |

- 建置：`cargo-ndk`（`v4.1.2`，2025-08-09，https://github.com/bbqsrc/cargo-ndk）呼叫 NDK 的 clang，產生 `aarch64-linux-android` 與 `x86_64-linux-android` 的 `.so`。
- Gradle 把 `.so` 放進 APK 的 `jniLibs`。
- **[不確定]** `ureq` 預設的 TLS 套件（`rustls` 與 `ring`）用 NDK 建置是否要額外設定。X1 的建置任務確認。

### 5.2 核心要移出的部分（依 `Cargo.toml` 與 `src/lib.rs`）

| 類別 | 模組或套件 | Android |
|---|---|---|
| 核心 | `msl`、`netflix`（去掉 CDM 部分）、`catalog`、`catalog_gql`、`browse`（`Source` trait）、`nfsource`（manifest 解析）、`events`、`playreport`、`subs`、`poster` | 使用 |
| 桌面播放 | `cdm`（`libloading`、`bindgen`、`cdm/shim.cpp`）、`engine`、`audio`（`cpal`）、`video_out`、`ffdec`（libav）、`mp4`、`seek_index` | 不使用，由 Media3 取代 |
| 桌面介面 | `ui`、`subs_render`（`eframe`）、`rpassword`、`ctrlc` | 不使用，改用 Android 原生 UI |

- 核心的加密套件（`rsa`、`aes`、`cbc`、`hmac`、`sha1`、`sha2`）都是純 Rust，可以編成 Android 目標。
- REQ-XPL-024：核心用 `cargo build --target aarch64-linux-android` 建置成功。

### 5.3 在 Linux 上建置

| 工具 | Linux 支援 | 用途 |
|---|---|---|
| Android SDK command-line tools | 有 Linux 版 | `sdkmanager` 安裝平台與建置工具 |
| Android NDK | 有 Linux 版 | 編譯 Rust 核心 |
| JDK 17 與 Gradle | 有 Linux 版 | 建置 APK |
| `adb` | 有 Linux 版 | 安裝到裝置、讀 log |

- 本研究依 issue #95 的限制，沒有安裝這些工具。X1 的建置任務安裝並記錄版本。
- 開發測試用 `src/testcontent.rs` 的 Sintel 與它的公開 license 代理。Media3 可以直接播放它的 `dash.mpd`。這個測試不需要任何帳號。

---

## 6. 安裝方式

**結論：Google Play 不可行，側載可行。**

### 6.1 Google Play

- Google Play 政策「Device and Network Abuse」不允許「以違反服務條款的方式存取或使用服務或 API」的 App（GPP）。
- **[不確定]** 串流服務的使用條款是否禁止非官方用戶端。本研究沒有開啟服務的網域讀條款。
- App 名稱、圖示、商店頁面不可以用服務的商標（REQ-XPL-023）。
- 判斷：上架有下架與帳號停權的風險。不上架。

### 6.2 側載

| 方式 | 內容 | 來源 |
|---|---|---|
| `adb install` | 從電腦經 USB 安裝。不受開發者驗證限制，不用等 24 小時 | ADV、ADV27 |
| 進階流程（advanced flow） | 在裝置上開啟開發人員選項，重新開機，等 24 小時，再用 PIN 或生物辨識確認。之後可以安裝未註冊的 App | ADV、https://www.androidauthority.com/google-android-advanced-flow-sideloading-rollout-begins-3700073/ |
| 有限發布帳號 | 免費，不需要身分證件，只需要 email。可以發布到最多 20 台裝置。2026-08 起全球開放 | ADV |

- 開發者驗證的時程：2026-09-30 起在巴西、印尼、新加坡、泰國實施。2027 年起逐步擴大到全球（ADV、ADV27）。
- 建議：開發與 qa 用 `adb install`。給使用者自己的裝置時，用有限發布帳號註冊 App，或繼續用 `adb install`。
- 安裝說明不可以有 root 或關閉安全機制的步驟（REQ-XPL-020）。開發人員選項與 USB 偵錯不算關閉安全機制。

---

## 7. 播放進度回報、字幕、音軌

**結論：可行。** 都用 Media3 的標準功能，協定部分沿用核心。

### 7.1 Netflix 的串流交給 Media3

- Netflix 的 manifest 是 JSON，不是 DASH 的 MPD。每條串流是 1 個 fMP4 檔（`src/nfsource.rs` 的 `NfStream`）。
- 做法：每條串流建 1 個 `ProgressiveMediaSource`（`FragmentedMp4Extractor`），再用 `MergingMediaSource` 合併影片與音訊。
- 另一個做法：核心把 manifest 轉成 MPD 字串，交給 `DashMediaSource`。
- **[不確定]** `FragmentedMp4Extractor` 能不能用 Netflix 檔案的 `sidx` 跳轉。X1 的探測任務用 Sintel 與 T1 之後的實測確認。

### 7.2 播放進度回報

- 核心的 `events.rs` 已處理 start、keepAlive、engage、stop 的時機與內容。
- Kotlin 層用 `Player.Listener` 取得播放、暫停、跳轉、結束的事件，每 1 秒把 `currentPosition` 交給核心。核心送 MSL 事件。
- 播放結束時，核心送 license 的 release（`src/msl.rs` 的 `release`），Kotlin 層關閉 MediaDrm 工作階段。

### 7.3 字幕

- Netflix 的字幕是 WebVTT（profile `webvtt-lssdh-ios8`，`src/msl.rs` 的 `manifest`）。
- 做法：用 `MediaItem.SubtitleConfiguration` 載入 WebVTT 網址（MIME `text/vtt`），由 Media3 的 `SubtitleView` 顯示。
- 備案：核心的 `subs` 解析 WebVTT，Kotlin 層自己畫。
- **[不確定]** Media3 的 WebVTT 支援是否涵蓋 Netflix 字幕用到的位置與樣式。

### 7.4 音軌

- Netflix 每種語言是 1 條音訊串流。
- 做法：`MergingMediaSource` 合併所有音訊串流，再用 `TrackSelectionParameters` 選擇語言。Media3 只解碼選中的音軌。

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 可行 | MediaDrm 加 MediaCodec，經 Media3。要自訂 DRM 工作階段 | X1 探測 |
| 2. license 要求 | 要實測，預期不可行 | Netflix 與 Disney+ 都不在 Android 的瀏覽器播放。沒有網頁用戶端的身分可用 | T1 |
| 3. CDM 與 DRM 元件 | 可行 | 系統內建的 Widevine，公開 API | T2 |
| 4. 解析度 | 要實測 | 服務決定。照單全收 | T1、T2 |
| 5. 共用核心 | 有條件可行 | UniFFI 加 cargo-ndk。先做 `TD-CORE-SPLIT` | X1 建置 |
| 6. 安裝 | 側載可行，Google Play 不可行 | `adb install` 或有限發布帳號 | 無 |
| 7. 進度、字幕、音軌 | 可行 | Media3 標準功能加核心 | X1 探測 |
| 整體 | 要實測，預期不可行 | 技術上可行。決定因素是第 2 節 | T1 |

### 8.2 任務拆分

T1 之前只派不需要帳號、不送請求到服務的任務。

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | T1 實測（qa） | Netflix 租約與 Android 手機 | 第 9 節 |
| 2 | 依 T1 結果 | | 不可行：pm 在 roadmap 記錄，sa 修改條目，研究停止。可行：繼續下列任務 |
| 3 | `TD-CORE-SPLIT` | T1 可行 | 依 5.2 節分出核心 crate |
| 4 | `X1-android-build` | 3 | Gradle 專案、cargo-ndk、UniFFI。核心建置成功 |
| 5 | `X1-android-drmprobe` | 4 | Media3 播放 Sintel 的 Widevine DASH。記錄安全等級與 HDCP（T2）。決定 1.3 節的做法 |
| 6 | `X1-android-play` | 5 | Netflix 的 manifest、license、進度回報、release |
| 7 | `X1-android-ui` | 6 | 目錄、設定檔、字幕、音軌的原生 UI |

### 8.3 對 `androidtv`、`firetv` 的影響

- 第 1、3、5、7 節適用 Android TV 與 Fire TV。
- 第 2 節的判斷規則相同：Android TV 與 Fire TV 上要有能播放服務網頁版的瀏覽器，才有網頁用戶端的身分可用。**[不確定]** 這 2 個平台的瀏覽器是否能播放，由各自的研究查證。
- 第 6 節：Android TV 的側載規則相同。Fire TV 的商店與側載另外研究。

---

## 9. 要實測的項目與使用者要準備的條件

### 9.1 使用者要準備的裝置與帳號

不需要帳號的項目：

| 項目 | 條件 | 用在 |
|---|---|---|
| Android 手機或平板 1 台 | Android 9（API 28）以上。通過 Google 認證，有 Google Play。沒有 root。可以開啟 USB 偵錯 | T1、T2、X1 |
| USB 傳輸線 | 可以傳資料 | T2、X1 |
| Linux 建置機 | 安裝 Android SDK、NDK、JDK 17。可以用目前的開發機 | X1 |
| 第 2 台裝置（可選） | 只有 L3 的 Android 裝置，用來比較 | T2 |

需要帳號的項目：

| 項目 | 條件 | 用在 |
|---|---|---|
| Netflix 帳號 | 現有的帳號。由 lead 發租約 | T1 |
| Disney+ 帳號 | D1 之後 | T1（Disney+ 版） |
| Google 帳號（可選） | 註冊有限發布帳號時要 email | 第 6.2 節 |

### 9.2 實測項目

| 編號 | 前提 | 要確認什麼 | 步驟 | 預期結果 |
|---|---|---|---|---|
| T1 | Netflix 租約，Android 手機 | Netflix 網頁版能不能在 Android 的 Chrome 播放 | 1. 向 lead 申請租約。2. 在手機的 Chrome 確認沒有開啟「電腦版網站」。3. 開啟 Netflix 網站並登入。4. 選 1 部電影，按播放，等 30 秒。5. 記下畫面：播放、要求下載 App，或錯誤碼。6. 關閉分頁，歸還租約，確認 license 已釋放 | 預期要求下載 App。如果可以播放，另外用 Linux Chrome 的遠端偵錯記下 `esnAccessor` 的前 2 段與 manifest 請求的 profiles。不記錄 cookie 與 token |
| T1（Disney+ 版） | Disney+ 租約，Android 手機 | Disney+ 網頁版能不能在 Android 的 Chrome 播放 | 步驟同 T1 的 2～6 | 預期要求安裝 App |
| T2 | `X1-android-drmprobe`，不需要帳號 | 裝置的 Widevine 安全等級與 HDCP | 1. 用 `adb install` 安裝探測 App。2. 執行 App。3. 用 `adb logcat` 記下 `securityLevel`、`getMaxSecurityLevel()`、`getMaxHdcpLevel()`、`getConnectedHdcpLevel()` 的值。4. 播放 Sintel 60 秒 | log 有安全等級與 HDCP 的值。Sintel 在 60 秒內出現畫面 |

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| 服務不在 Android 的瀏覽器播放 | 沒有網頁用戶端的身分，平台不可行 | 沒有替代做法。不用官方 App 的 ESN，不用「電腦版網站」的 User-Agent，不用 WebView 載入網站（WebView 也是 Android 的瀏覽器，結果相同） |
| license 伺服器要求 Play Integrity | 本專案不能產生官方 App 的判定 | 沒有替代做法 |
| Google Play 下架 | 上架違反政策 | 側載（6.2 節） |
| 2027 年全球的開發者驗證 | 未註冊的 App 不能從網站下載安裝 | `adb install` 或有限發布帳號 |
| 只有 L3 的裝置 | 解析度低 | 不處理。照服務給的規格播放 |
| Netflix 的 license 順序和 Media3 不同 | 要自訂 DRM 工作階段 | 1.3 節的 2 種做法，X1 探測決定 |
| Media3 的音訊管線在本程序處理 PCM | 可能被誤認為讀回解密後的音訊 | Media3 是 AGENTS.md 列出的平台管線。不加 `AudioProcessor`，review 檢查 |

---

## 11. 查證紀錄

- 本研究的網路請求只有：GitHub（`gh api`）、Android 開發者文件、Google Play 說明中心、第三方網頁、搜尋引擎。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
