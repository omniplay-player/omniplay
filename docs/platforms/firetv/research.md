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
