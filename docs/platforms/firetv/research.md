# Fire TV 原生 player 可行性研究（X0-firetv）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `firetv`。

Fire TV 和 Android 手機、Android TV 同一組。相同內容引用下列 2 份文件，本文件只寫差異：

- AND：分支 `X0-android` 的 `docs/platforms/android/research.md`。
- ATV：分支 `X0-androidtv` 的 `docs/platforms/androidtv/research.md`（PR #104 PASS）。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有安裝 SDK 或模擬器。本文件沒有 token、cookie、API 金鑰或內容金鑰的實際值。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| AND | 本專案的 Android 研究 | 分支 `X0-android` 的 `docs/platforms/android/research.md` |
| ATV | 本專案的 Android TV 研究 | 分支 `X0-androidtv` 的 `docs/platforms/androidtv/research.md` |
| FOS | Amazon 文件「Fire OS Overview」 | https://developer.amazon.com/docs/fire-tv/fire-os-overview.html （2026-12-14 讀取） |
| FDIFF | Amazon 文件「How Fire TV Development Differs from Android TV Development」 | https://developer.amazon.com/docs/fire-tv/differences-from-android-tv-development （2026-12-14 讀取） |
| FFAQ | Amazon 文件「Frequently Asked Questions (Fire TV)」 | https://developer.amazon.com/docs/fire-tv/faq-general.html 。頁面只取得標題，內文取自搜尋引擎的摘要 |
| FSPEC | Amazon 文件「Device Specifications: Fire TV Streaming Media Player」 | https://developer.amazon.com/docs/device-specs/device-specifications-fire-tv-streaming-media-player.html （搜尋引擎的摘要） |
| FUA | Amazon 文件「User Agent Strings (Fire TV)」 | https://developer.amazon.com/docs/fire-tv/user-agent-strings （搜尋引擎的摘要） |
| FADB | Amazon 文件「Connect to Fire TV Through ADB」 | https://developer.amazon.com/docs/fire-tv/connecting-adb-to-device （搜尋引擎的摘要） |
| FPOL | Amazon Appstore 文件「Understanding Content Policy」 | https://developer.amazon.com/docs/policy-center/understanding-content-policy.html （2026-12-14 讀取） |
| AFORUM | Amazon 開發者論壇「HTML5\EME playback of DRM content in Silk Browser」與「Supported Video Players and DRM for Web App on FireTV」 | https://forums.developer.amazon.com/questions/192239/ 。論壇主機已經不能連線，內容取自搜尋引擎的摘要 |
| WVL | Google Widevine 文件的平台清單 | https://developers.google.com/widevine/drm/overview （搜尋引擎的摘要） |
| CBF | 第三方「Internet Browser on Fire Stick: Silk, Limits & a Better Way」 | https://castbrowser.tv/guides/internet-browser-on-firestick （2026-07-06 發布，2026-12-14 讀取） |
| UAX | Silk 在 Fire TV 的 User-Agent 實例（第三方） | https://deviceatlas.com/blog/list-smart-tv-user-agent-strings 、https://useragent.in/smart-tv-user-agents |
| VOTT | Vimeo OTT「DRM and HDCP」 | https://support.vhx.tv/article/756-drm-and-hdcp （搜尋引擎的摘要） |
| VEGA | Vega OS 與側載的第三方報導 | https://www.aftvnews.com/sideloading-is-truly-dead-on-the-fire-tv-stick-4k-select-with-vega-os/ （2025-10-16）、https://www.aftvnews.com/these-are-the-fire-tvs-that-dont-support-sideloading-or-downloader-due-to-vega-os-replacing-fire-os/ 、https://www.marketcast.co/blog-fire-tv-vega-os-or-fire-os.html |
| PIR | Amazon 封鎖存取未授權內容的 App（第三方報導） | https://www.xda-developers.com/amazon-escalates-its-fire-tv-anti-piracy-blocking-installation-shady-apps/ 、https://www.amazonforum.com/s/question/0D5at00000YvhjNCAR/apps-using-or-providing-access-to-unlicensed-content-on-fire-tv-faqs |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。服務的支援範圍只取自第三方網頁，標 **[不確定]**。
- 只取得搜尋引擎摘要的 Amazon 文件，內容和頁面不一定相同。依這類來源寫的結論標 **[不確定]**。
- 標記 **[不確定]** 與 **[背景]** 的意思同 AND 第 0.2 節。

### 0.2 範圍：Fire OS 與 Vega OS

Fire TV 現在有 2 種作業系統。本研究只包含 Fire OS。

| 作業系統 | 內容 | 裝置 | 來源 |
|---|---|---|---|
| Fire OS | AOSP 的分支，可以執行 Android App（APK）。Fire OS 7 是 Android 9（API 28），Fire OS 8 是 Android 10～11（API 29～30）。FDIFF 另列出 Fire OS 14、16 | Fire TV Stick 4K Max、4K Plus、Fire TV Cube、Fire TV 智慧電視等 | FOS、FDIFF |
| Vega OS | Linux 為基礎的新作業系統。不能執行 Android App，沒有 ADB，App 只能從 Amazon Appstore 下載 | Fire TV Stick 4K Select（2025）、Fire TV Stick HD（2026）、Fire TV Stick 4K 第 3 代（2026） | VEGA |

- Vega OS 的 App 用另一套開發工具，DRM 的 API 也不同。AND、ATV 的做法都不適用。
- 判定：Vega OS 不在本研究的範圍。要支援時，pm 另外登錄研究任務。
- 使用者的實測裝置必須是 Fire OS。第 9 節寫確認方法。

---

## 1. DRM 路徑與可用的 API

**結論：可行，同 AND 第 1 節。** Fire OS 也用 MediaDrm 加 MediaCodec，經 Media3 使用。影片畫面不回到本程序。

| 項目 | 和 Android 的差異 | 來源 |
|---|---|---|
| Widevine | Google 的 Widevine 平台清單列出 Amazon Fire OS 裝置與 Fire TV 裝置 | WVL **[不確定]** |
| MediaCrypto | Amazon 說 Fire TV 支援 Android 的 `MediaCrypto` 播放受保護的內容 | FFAQ **[不確定]** |
| PlayReady | Fire TV 另外支援 PlayReady。本專案的服務用 Widevine，不用 PlayReady | FFAQ、FSPEC |
| ExoPlayer | Amazon 支援「Amazon Port of ExoPlayer」。這是給舊裝置的相容版本 | FFAQ **[不確定]** |
| 受保護的路徑 | FSPEC 說有硬體保護路徑的裝置（Widevine L1、PlayReady SL3000），只有影片走保護路徑。音訊同 AND 第 1.4 節，由 Media3 交給 `AudioTrack` | FSPEC **[不確定]** |

- Fire OS 沒有 Google Play 服務（FDIFF）。MediaDrm、MediaCodec、Media3 都不需要 Google Play 服務。本專案不使用 Google Play 服務的 API。
- 建議用 Media3 本身，不用 Amazon 的 ExoPlayer 版本。理由：Fire OS 7 以上是 API 28 以上，Media3 已支援。**[不確定]** Media3 在 Fire OS 的相容性。X1 的探測任務確認。
- 硬界線的做法同 AND 第 1.4 節。

---

## 2. license 伺服器對非官方 Fire TV 用戶端的要求

**結論：要實測，預期不可行。** Fire TV 有瀏覽器 Silk，所以不能直接判定「沒有網頁用戶端的身分」。但是公開資料都說 Netflix 與 Disney+ 在 Fire TV 要用官方 App，沒有資料說網頁版可以在 Silk 播放。實測 T1-FTV 由使用者在自己的電視做（決定 61）。

本節依 REQ-XPL-001 先寫。和 ATV 不同的是：Fire TV 的身分是 Silk，不是 Android 上的 Chrome。所以本平台不跟著 AND 的 T1，要自己的實測。

### 2.1 Fire TV 上的瀏覽器

| 瀏覽器 | 取得方式 | 送出的身分 | 能不能當本專案的身分 | 來源 |
|---|---|---|---|---|
| Silk | Amazon Appstore。在 Fire TV 顯示成「Internet」。以 Chromium 為基礎 | User-Agent 例：`Mozilla/5.0 (Linux; Android 11; AFTKM) AppleWebKit/537.36 (KHTML, like Gecko) Silk/146.1.122 like Chrome/146.0.7680.165 Safari/537.36`。`AFT` 開頭的是裝置型號（`android.os.Build.MODEL`） | 要 lead 決定（2.2 節）。服務要先能在 Silk 播放 | FUA、UAX、CBF |
| Firefox for Fire TV | Mozilla 在 2021-04 停止提供 | 無 | 無 | CBF |
| Chrome | Amazon Appstore 沒有 Chrome。Fire OS 沒有 Google Play 服務。能不能側載後正常執行 **[不確定]** | Android 上的 Chrome（和 AND 相同） | 身分等於 AND 第 2.1 節。結果跟著 AND 的 T1 | FDIFF、AND |
| `WebView` 瀏覽器 | 側載 | Android 的 `WebView` | 同 ATV 第 2.1 節 | ATV |

- Silk 的 User-Agent 寫 `Android` 加 Fire TV 的型號。作業系統是 Android（Fire OS），瀏覽器家族是 Silk。
- AFORUM 中，Amazon 的回覆說 Silk 支援 DRM 內容，直接使用 Fire OS 提供的 DRM，可以用 Shaka Player 測試 Widevine。另一位開發者回報 Shaka 播放 DASH Widevine 時當機。**[不確定]**
- VOTT 把「行動裝置的瀏覽器，包括平板與第 1 代 Fire TV」列為不支援 DRM 播放。**[不確定]**

### 2.2 用 Silk 的身分是否在界線內

REQ-XPL-025 規定原生平台照「平台瀏覽器」的公開協定。Fire TV 的平台瀏覽器是 Silk。對照 REQ-XPL-025：

| 項目 | Silk 身分的情況 | 判斷 |
|---|---|---|
| 作業系統 | User-Agent 寫 Android。本專案的 App 也在 Fire OS（Android）上執行 | 符合 |
| 裝置型號 | `AFT` 型號是裝置的真實值（`Build.MODEL`），不是偽造 | 符合 |
| DRM | Silk 用 Fire OS 的 DRM（AFORUM）。本專案用 MediaDrm，同一個 Widevine | 符合 **[不確定]** |
| 瀏覽器家族 | 本專案的 App 不是 Silk。寫 `Silk/` 等於宣稱是 Amazon 的瀏覽器 | 要 lead 決定 |

- AND 讓 App 用「Android 上的 Chrome」這個身分，App 本身也不是 Chrome。Silk 的情況相同，只是瀏覽器換成 Amazon 的。
- 差別：Chrome 是 Android 上通用的瀏覽器。Silk 是 Amazon 自己的瀏覽器，只在 Amazon 的裝置上。
- 建議：T1-FTV 證實 Silk 可以播放時，lead 再決定 Silk 身分算不算「宣稱其他瀏覽器」。T1-FTV 不能播放時，不用決定。

### 2.3 Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| Fire TV 的瀏覽器 | CBF 說 Netflix 與 Disney+ 這類有 DRM 的服務，在 Fire TV 要用各自的 App | CBF **[不確定]** |
| 網頁版支援的平台 | 電腦、iPad、Meta Quest。沒有手機與電視 | AND 第 2.2 節、ATV 第 2.2 節 **[不確定]** |
| Fire 平板 | 第三方說 Fire 平板的 Silk 可以播 Netflix 網站。平板不是 Fire TV，不能當證據 | https://www.viwizard.com/netflix-video-tips/netflix-on-amazon-fire-tablet.html **[不確定]** |
| 電視的 ESN **[背景]** | 官方 App 在 Fire TV 用電視類別的 ESN 字首 | AND 第 2.2 節（KNF `esn.py`） |

- 電視類別的 ESN 字首屬於官方 App。本專案不可以用（決定 56、REQ-XPL-025）。
- 只有網站在 Silk 給 ESN 字首，並且真的播放時，本專案才可以用網站給的字首。
- **[不確定]** 網站在 Silk 打開時，`esnAccessor` 有沒有值，字首是什麼。T1-FTV 只記畫面結果。可以播放時，lead 另外決定記錄字首與 profiles 的方法。

### 2.4 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| Fire TV 的瀏覽器 | 同 2.3 節。CBF 說要用 Fire TV 的 App | CBF **[不確定]** |
| 電視瀏覽器 | 不支援電視與機上盒的瀏覽器 | ATV 第 2.3 節（DTV）**[不確定]** |

- 結論和 Netflix 相同：要實測，預期不可行。T1-FTV（Disney+ 版）等 Disney+ 的帳號與租約準備好再做。

### 2.5 Fire OS 沒有 Google Play 服務

- 同 AND 第 2.4 節，license 請求由 MediaDrm 產生，本專案不修改。
- Fire OS 沒有 Google Play 服務（FDIFF）。所以 Fire OS 沒有 Play Integrity。
- **[不確定]** 服務的 license 伺服器對 Fire TV 有沒有另外的裝置認證。公開資料沒有寫。服務要求本專案不能產生的認證時，判定不可行。

### 2.6 結論與停止條件

| 服務 | 結論 | 實測 |
|---|---|---|
| Netflix | 要實測，預期不可行。公開資料都說 Fire TV 要用官方 App | T1-FTV |
| Disney+ | 要實測，預期不可行 | T1-FTV（Disney+ 版） |

| T1-FTV 的結果 | 處理 |
|---|---|
| Silk 不能播放，並且 AND 的 T1 也不能播放 | 本平台判定不可行。pm 依 REQ-XPL-002 在 roadmap 記錄 |
| Silk 不能播放，但 AND 的 T1 可以播放 | 只剩側載 Chrome 的身分。先確認 Chrome 能在 Fire OS 執行（2.1 節），再照 ATV 的 T1-TV 在 Fire TV 實測 |
| Silk 可以播放 | lead 依 2.2 節決定 Silk 身分。允許時，照第 8 節拆任務 |

- 本文件的第 1、3～7 節只寫差異。理由：AND 與 ATV 已寫完共用的內容。T1-FTV 證實不可行時，這些差異不再使用。

---

## 3. CDM 與 DRM 元件

**結論：可行，同 AND 第 3 節。** Fire OS 內建 Widevine，App 經 `MediaDrm` 使用。Amazon 沒有公開另外的 App 端要求。

| 項目 | 內容 | 來源 |
|---|---|---|
| 是否依賴 Google Play 服務 | Widevine 是系統元件，不經 Google Play 服務。Fire OS 沒有 Play 服務，但 FSPEC 每台裝置都列出 Widevine | FSPEC、FDIFF |
| 安全等級 | 串流棒與智慧電視列出 Widevine L1/L3 | FSPEC |
| Amazon 的另外要求 | 公開文件沒有寫 App 使用 MediaDrm 要另外申請或簽約 | FFAQ、FDIFF **[不確定]** |
| 裝置憑證的佈建 | AND 寫的是 Google 的佈建伺服器。Fire OS 的佈建方式沒有公開 | **[不確定]** |

- 本專案不修改 Widevine，不要求 root（REQ-XPL-020）。
- X1 的探測任務用 T2 記錄安全等級、HDCP 與佈建是否成功。

---

## 4. 最高解析度與條件

**結論：要實測，同 AND 第 4 節與 ATV 第 4 節。** 解析度由服務依身分決定，本專案照單全收。

| 項目 | 和 ATV 的差異 | 來源 |
|---|---|---|
| HDCP | 串流棒與智慧電視列出 HDCP 2.2。檢查的方式同 ATV 第 4 節。App 只能查詢，不可以宣告 | FSPEC |
| 硬體解碼 | 4K 機種最高 3840×2160、60 fps | FSPEC |
| 編碼 | manifest 請求的 profiles 只用 Silk 在 T1-FTV 請求的清單（REQ-XPL-025）。不因為電視支援 HEVC 或 HDR 就另外宣告 | 決定 56 |

- **[不確定]** 以 Silk 身分播放時的解析度。只有 T1-FTV 可以播放時才有意義。

---

## 5. 共用核心的接法與建置工具

**結論：有條件可行，同 AND 第 5 節與 ATV 第 5 節。** 用 UniFFI 加 cargo-ndk，先做 `TD-CORE-SPLIT`。Fire TV 和 Android TV 用同一個 APK。

| 項目 | 內容 | 來源 |
|---|---|---|
| 最低版本 | Fire OS 7 是 API 28。和 AND 的條件（API 28 以上）相同 | FOS |
| 主畫面 | Fire TV 接受 `LEANBACK_LAUNCHER` 的 intent。ATV 第 5 節的 manifest 宣告可以沿用 | FDIFF |
| Google Play 服務 | 不可以用。核心與 Kotlin 層都不加依賴 Play 服務的套件（例如部分 Firebase） | FDIFF |
| UI 函式庫 | Amazon 文件沒有提到 Compose for TV。Leanback 的元件可以用，`SearchFragment` 不支援 | FDIFF **[不確定]** |

- 建置工具與 Linux 上的建置同 AND 第 5.3 節。

---

## 6. 安裝方式

**結論：Amazon Appstore 不上架，側載可行（只限 Fire OS）。**

### 6.1 Amazon Appstore

- FPOL 規定侵害第三方智慧財產權的 App 不可以發布。App 名稱、圖示不可以用服務的商標（REQ-XPL-023）。
- Amazon 封鎖「使用或提供未授權內容」的 App，包括 Appstore 以外安裝的 App（PIR）。本專案只播使用者帳號有權看的內容，不屬於這類。**[不確定]** Amazon 會不會把非官方的串流用戶端列入封鎖。
- **[不確定]** Appstore 是否要求登入用的測試帳號。如果要求，本專案不可以把服務的帳號交給第三方（同 ATV 第 6.1 節）。
- 判斷：上架有下架與封鎖的風險。不上架。

### 6.2 側載

| 方式 | 內容 | 來源 |
|---|---|---|
| 開發人員選項 | 在 Settings > My Fire TV（或 Device & Software）> About 連按 7 次，顯示開發人員選項 | FADB |
| `adb install` 經網路 | 開啟「ADB Debugging」。執行 `adb connect <IP>:5555`。第 1 次連線時，電視顯示「Allow USB debugging?」，選允許 | FADB |
| `adb install` 經 USB | 只有支援 USB 的機種。開啟「USB Debugging」 | FADB |
| 未知來源 | 新版 Fire OS 對每個 App 設定「Install unknown apps」。只用 `adb install` 時不需要 | 第三方：https://tecnoyfoto.com/en/install-unknown-apps-fire-tv |
| Vega OS | 不能側載 APK，沒有 ADB | VEGA |

- 和 ATV 的差異：Fire TV 不用 `adb pair`。連接埠固定，預設 5555。
- 建議：開發與 qa 用「ADB Debugging」加 `adb install`。用完後關閉「ADB Debugging」。
- 安裝說明不可以有 root 或關閉安全機制的步驟（REQ-XPL-020）。開發人員選項與 ADB 偵錯不算關閉安全機制。

---

## 7. 播放進度回報、字幕、音軌

**結論：可行，同 AND 第 7 節與 ATV 第 7 節。** Media3 與共用核心的做法相同。

差異：

- 使用者在開啟本 App 前播放音樂時，音樂會繼續播放。遙控器的播放與暫停鍵控制音樂，不控制本 App 的影片（FDIFF）。
- 做法：播放時取得音訊焦點，並在 manifest 註冊 `MediaButtonReceiver`（FDIFF）。用 Media3 的 `MediaSession` 處理媒體鍵。

---

## 7A. 遙控器輸入（REQ-XPL-003 的 TV 段）

**結論：可行。** D-pad 焦點移動、返回鍵與播放控制都沿用 ATV「遙控器輸入」一節的做法。

| 項目 | 和 ATV 的差異 | 來源 |
|---|---|---|
| 按鍵 | Fire TV 和 Android TV 都有 4 向 D-pad、中央鍵、返回鍵、播放與暫停鍵。Fire TV 另有倒轉、快轉、選單鍵 | FDIFF |
| 倒轉與快轉 | 回應 `KEYCODE_MEDIA_REWIND` 與 `KEYCODE_MEDIA_FAST_FORWARD`，沿用核心的跳轉 | FDIFF |
| 選單鍵 | 可以不用。所有功能都要能只用 D-pad 操作（ATV 第 7A 節的 TV-DM） | FDIFF、ATV |
| 搜尋 | Leanback 的 `SearchFragment` 不支援。搜尋用一般的文字欄位與系統的螢幕鍵盤 | FDIFF |
| UI 函式庫 | ATV 用 Compose for TV。Fire OS 上能不能用 **[不確定]**。不能用時，改用 Leanback 的元件 | FDIFF |

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 可行 | 同 AND。不用 Google Play 服務 | X1 探測 |
| 2. license 要求 | 要實測，預期不可行 | Fire TV 的網頁身分是 Silk。公開資料說服務要用官方 App。Silk 身分要 lead 決定 | T1-FTV |
| 3. CDM 與 DRM 元件 | 可行 | 系統內建 Widevine L1/L3。佈建方式不確定 | T2 |
| 4. 解析度 | 要實測 | 服務決定。HDCP 2.2 | T1-FTV、T2 |
| 5. 共用核心 | 有條件可行 | 同 AND、ATV。和 Android TV 同一個 APK | X1 建置 |
| 6. 安裝 | 側載可行，Appstore 不上架 | ADB 經網路加 `adb install`。Vega OS 不能安裝 | 無 |
| 7. 進度、字幕、音軌 | 可行 | 同 AND。要處理音訊焦點 | X1 探測 |
| 7A. 遙控器 | 可行 | 同 ATV。另外處理倒轉、快轉鍵 | X1 UI |
| 整體 | 要實測，預期不可行 | 技術上可行（只限 Fire OS）。決定因素是第 2 節 | T1-FTV |

### 8.2 任務拆分

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | T1-FTV（使用者在自己的 Fire TV 做） | Fire OS 裝置。Netflix 租約 | 第 9 節 |
| 2 | 依 T1-FTV 結果 | | 依 2.6 節的表處理。不可行時，pm 在 roadmap 記錄，研究停止 |
| 3 | lead 決定 Silk 身分 | 1 可以播放 | 2.2 節 |
| 4 | `X1-firetv-ui` | 3 允許，且 Android TV 的 UI 任務已完成 | 在同一個 APK 處理 Fire TV 的差異：音訊焦點、倒轉與快轉鍵、UI 函式庫 |
| 5 | `X1-firetv-probe` | 4 | 在 Fire TV 跑 Android 的 DRM 探測 App，記錄 T2 |

- Fire TV 不另外做核心與播放的任務。這些沿用 Android 的 `TD-CORE-SPLIT`、`X1-android-build`、`X1-android-play`。

---

## 9. 要實測的項目與使用者要準備的條件

### 9.1 使用者要準備的裝置與帳號

| 項目 | 條件 | 用在 |
|---|---|---|
| Fire TV 裝置 1 台 | Fire OS 7 以上，不是 Vega OS。沒有 root。可以開啟開發人員選項 | T1-FTV、T2 |
| Linux 開發機 | 和電視在同一個區域網路。有 `adb` | T2 |
| Netflix 帳號 | 現有的帳號。由 lead 發租約 | T1-FTV |
| Disney+ 帳號 | D1 之後 | T1-FTV（Disney+ 版） |

確認作業系統：在 Settings > My Fire TV（或 Device & Software）> About 看軟體版本。版本寫 Fire OS 就可以用。可以開啟「ADB Debugging」也表示是 Fire OS（Vega OS 沒有 ADB）。

### 9.2 實測項目

| 編號 | 前提 | 要確認什麼 | 步驟 | 預期結果 |
|---|---|---|---|---|
| T1-FTV | Fire OS 裝置。Netflix 租約 | Netflix 網頁版能不能在 Fire TV 的 Silk 播放 | 1. 經 coordinator 向 lead 申請租約。2. 在 Fire TV 開啟 Silk（「Internet」）。3. 確認 Silk 沒有切到電腦版網站。4. 開啟 Netflix 網站並登入。5. 選 1 部電影，按播放，等 30 秒。6. 記下畫面：播放、要求下載 App，或錯誤碼。7. 關閉分頁，歸還租約，確認 license 已釋放 | 預期要求下載 App 或不能播放。如果可以播放，只記畫面結果與 User-Agent 的種類。記錄 ESN 字首與 profiles 的方法由 lead 另外決定。不記錄 cookie 與 token |
| T1-FTV（Disney+ 版） | Disney+ 租約 | Disney+ 網頁版能不能在 Silk 播放 | 步驟同 T1-FTV 的 1～7 | 預期要求安裝 App |
| T2 | `X1-firetv-probe`，不需要帳號 | Fire TV 的 Widevine 安全等級、HDCP、佈建 | 同 AND 第 9.2 節的 T2。用 `adb connect` 取代 USB | log 有安全等級與 HDCP 的值。Sintel 在 60 秒內出現畫面 |

- T1-FTV 由使用者在自己的電視做（決定 61）。只記畫面結果與身分的種類，不記 ESN、cookie、token 的值。

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| 服務不在 Silk 播放 | 沒有網頁用戶端的身分，平台不可行 | 只剩側載 Chrome 的身分（2.6 節）。不用官方 App 的電視 ESN 字首，不用電腦版的 User-Agent |
| Silk 身分不在界線內 | lead 判定 App 不可以宣稱 Silk | 沒有替代做法。平台判定不可行 |
| Vega OS 裝置 | 不能執行 APK，不能側載 | 沒有替代做法。本研究不支援 Vega OS。要支援時另外研究 |
| Amazon 封鎖 App | 側載的 App 也可能被封鎖 | 沒有替代做法。不上架，App 不提供未授權內容 |
| Fire OS 的佈建方式不明 | MediaDrm 可能佈建失敗 | 沒有替代做法。T2 確認 |
| Compose for TV 在 Fire OS 不能用 | 要另寫 UI | 改用 Leanback 的元件 |
| ADB 偵錯的連接埠開在區域網路上 | 同網路的其他裝置可能嘗試連線 | 第 1 次連線要在電視上允許。用完後關閉「ADB Debugging」 |
| 只有 L3 的裝置 | 解析度低 | 不處理。照服務給的規格播放 |

---

## 11. 查證紀錄

- 本研究的網路請求只有：Amazon 開發者文件、搜尋引擎、第三方網頁。Amazon 開發者論壇的主機不能連線，內容只取自搜尋引擎的摘要。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
