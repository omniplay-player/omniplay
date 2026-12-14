# Android TV 原生 player 可行性研究（X0-androidtv）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `androidtv`，包含 Google TV。

Android TV 和 Android 手機同一組。相同內容引用 Android 研究（分支 `X0-android` 的 `docs/platforms/android/research.md`，以下寫作 AND）。本文件只寫差異。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有安裝 SDK 或模擬器。本文件沒有 token、cookie、API 金鑰或內容金鑰的實際值。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| AND | 本專案的 Android 研究 | 分支 `X0-android` 的 `docs/platforms/android/research.md` |
| TVQ | Android 開發者文件「TV app quality」 | https://developer.android.com/docs/quality-guidelines/tv-app-quality （2026-12-14 讀取，頁面的變更紀錄到 2026-05） |
| TVC | Android 開發者文件「Get started with TV apps」 | https://developer.android.com/training/tv/get-started/create （2026-12-14 讀取） |
| CB | 第三方「Best Browser for Android TV & Google TV: What Works」 | https://castbrowser.tv/guides/best-browser-for-android-tv （2026-12-11 更新） |
| ATN | 第三方「Best Browser for Android TV and Google TV」與「How To Install Chrome APK On Android TV」 | https://androidtvnews.com/android-tv-web-browser/ 、https://androidtvnews.com/install-chrome-on-android-tv/ |
| GCOMM | Google Android TV 社群討論串「I need Google Chrome on Android TVs」 | https://support.google.com/androidtv/thread/287339809 |
| PUF | Puffin TV Browser 的產品頁 | https://www.puffin.com/tv-browser |
| TVWEB | 電視瀏覽器不能播放 Netflix 的第三方說明 | https://www.justanswer.com/tv-repair/fyeli-samsung-tv-go-smart-tvs-mode-enter-url.html 、https://www.lgwebos.com/topic/3692-netflix-on-webos-browser/ 、https://pointerclicker.com/can-you-use-netflix-without-the-app/ |
| DTV | Disney+ 不支援電視瀏覽器的第三方說明 | https://www.technadu.com/what-devices-are-not-compatible-with-disney-plus/224293/ 、https://betechwise.com/browsers-compatible-with-disney-plus/ |
| ADBW | Google TV 的無線偵錯（`adb pair`、`adb connect`） | https://tecnoyfoto.com/en/enable-developer-options-google-tv-guide 、https://tvremotely.com/guides/android-tv-adb-paired-not-connected/ |
| ADVTV | 開發者驗證對 Android TV 的影響（第三方） | https://www.mystreaminglife.com/2026/03/google-is-tightening-android.html 、https://tuneline.app/blog/sideloading-on-android-tv-in-2026-what-still-works |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。服務的支援範圍只取自第三方網頁，標 **[不確定]**。
- 標記 **[不確定]** 與 **[背景]** 的意思同 AND 第 0.2 節。

---

## 1. DRM 路徑與可用的 API

**結論：可行，同 AND 第 1 節。** Android TV 的 DRM 也是 MediaDrm 加 MediaCodec，經 Media3 使用。TVC 的「Determine media format support」列出的 DRM 與 ExoPlayer 文件和手機相同。

差異只有 1 項：

- TVQ 的 TV-WB 規定網頁內容只用 `WebView`，App 不可以開啟瀏覽器 App。本專案的播放不用網頁內容，所以不受影響。

---

## 2. license 伺服器對非官方 Android TV 用戶端的要求

**結論：要實測，預期不可行。** Android TV 上能用的網頁用戶端身分只有「Android 上的 Chrome」。這和 AND 第 2 節完全相同。所以本平台的結論跟著 AND 的 T1。

### 2.1 Android TV 上的瀏覽器

| 瀏覽器 | 取得方式 | 送出的身分 | 能不能當本專案的身分 | 來源 |
|---|---|---|---|---|
| 系統內建 | 沒有。Sony 的 Android TV 沒有內建瀏覽器。Google TV 不保證有內建瀏覽器 | 無 | 無 | CB |
| Chrome | Google Play 的電視版沒有 Chrome。只能側載手機版的 APK。手機版不是為遙控器設計的 | Android 上的 Chrome（與手機相同） | 可以。身分等於 AND 第 2.1 節 | ATN、GCOMM |
| TV Bro 等 `WebView` 瀏覽器 | Google Play 或側載 | 預設是 Android 的 `WebView`。可以切換成電腦版的 User-Agent | `WebView` 的身分同 AND 第 10 節（結果和 Chrome 相同）。電腦版的 User-Agent 宣稱其他作業系統，不可以用 | CB、ATN |
| Puffin TV | Google Play。要付費訂閱 | 網頁在 Puffin 的伺服器上執行，再把畫面送到電視。服務看到的是 Puffin 的伺服器 | 不可以。本專案的 App 不是雲端瀏覽器。照抄這個身分就是宣稱其他作業系統 | PUF、CB |

- 結果：Android TV 上合法的網頁身分，都是 Android 上的 Chrome 或 `WebView`。User-Agent 寫 Android，和手機相同。
- 電視沒有自己的網頁用戶端類別。所以不會有「手機不行，電視可以」的情況，除非服務另外判斷裝置類型。
- **[不確定]** Android 上的 Chrome 在電視上執行時，User-Agent 有沒有寫 `Mobile`。手機版會寫，平板版不寫。這個差異不改變作業系統，所以不算宣稱其他身分。T1-TV 記錄實際值。

### 2.2 Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| 電視瀏覽器 | 服務不支援電視內建的瀏覽器。要用電視的 App | TVWEB **[不確定]** |
| 網頁版支援的平台 | 電腦、iPad、Meta Quest。沒有手機與電視 | TVWEB、AND 第 2.2 節 **[不確定]** |
| 電視上的串流服務 | CB 說訂閱的串流服務一般要用官方的電視 App 或投放。切換 User-Agent 不能通過 DRM | CB |
| 電視的 ESN **[背景]** | 官方的 Android TV App 用 `NFANDROID2-PRV-` 加類別字母（`B` 機上盒、`E` 智慧螢幕） | AND 第 2.2 節（KNF `esn.py`） |

- 電視類別的 ESN 字首屬於官方 App。本專案不可以用（決定 56、REQ-XPL-025）。
- 只有 AND 的 T1 證實 Android 上的 Chrome 可以播放時，本平台才可能可行。這時還要用 T1-TV 確認電視上的結果相同（第 9 節）。

### 2.3 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 電視瀏覽器 | 不支援電視、遊戲機、機上盒的瀏覽器。手機瀏覽器也不支援。要用各裝置的 App | DTV **[不確定]** |

- 結論和 Netflix 相同：要實測，預期不可行。跟著 AND 的 T1（Disney+ 版）。

### 2.4 Play Integrity 與裝置認證

- 同 AND 第 2.4 節。電視的 license 請求也由 MediaDrm 產生，本專案不修改。
- **[背景]** 第三方說服務和電視廠商合作，在裝置加入服務的 DRM 簽章。沒有簽章的裝置不能播放，側載官方 App 也一樣（TVWEB 的 pointerclicker 等網頁）。這是官方 App 的條件，本專案不用官方 App 的身分，所以只當背景。

### 2.5 結論與停止條件

| AND 的 T1 結果 | Android TV 的處理 |
|---|---|
| Android 上的 Chrome 不能播放 | 本平台判定不可行。不做 T1-TV。pm 依 REQ-XPL-002 在 roadmap 記錄 |
| Android 上的 Chrome 可以播放 | 做 T1-TV（第 9 節）。T1-TV 可以播放時，照第 8 節拆任務 |

- 本文件的第 1、3～7 節只寫差異。理由：AND 已寫完共用的內容。如果 T1 證實不可行，這些差異不再使用。

---

## 3. CDM 與 DRM 元件

**結論：可行，同 AND 第 3 節。** Android TV 也內建 Widevine，App 經 `MediaDrm` 使用。

- **[不確定]** 電視與機上盒的 Widevine 安全等級。L1 或 L3 依裝置而定。X1 的探測任務用 T2 記錄。
- 本專案不修改 Widevine，不要求 root（REQ-XPL-020）。

---

## 4. 最高解析度與條件

**結論：要實測，同 AND 第 4 節。** 解析度由服務依身分決定，本專案照單全收。

| 項目 | 和手機的差異 | 來源 |
|---|---|---|
| HDCP | 機上盒經 HDMI 接電視，HDCP 每次都要檢查。手機只有外接螢幕時才檢查。App 只能用 `getConnectedHdcpLevel()` 查詢，不可以宣告 | AND 第 4 節（MDRM） |
| 電視的解析度 | 電視常是 4K。網頁用戶端身分的解析度由服務決定，不一定用到電視的最高解析度 | AND 第 4 節 |
| 編碼 | manifest 請求的 profiles 只用 Android 上的 Chrome 請求的清單（REQ-XPL-025）。不因為電視支援 HEVC 或 HDR 就另外宣告 | 決定 56 |

- **[不確定]** 以 Android 上的 Chrome 身分在電視播放時的解析度。只有 T1-TV 可以播放時才有意義。

---

## 5. 共用核心的接法與建置工具

**結論：有條件可行，同 AND 第 5 節。** 用 UniFFI 加 cargo-ndk，先做 `TD-CORE-SPLIT`。

- 電視和手機用同一個 APK。TVC 建議 1 個 App 同時支援手機與電視。
- 差異是 manifest 的宣告（TVC、TVQ）：
  - TV 的 activity 加 `CATEGORY_LEANBACK_LAUNCHER`（TV-ML）。沒有這項時，App 不會出現在電視的主畫面。
  - `android.software.leanback` 設 `required="false"`，`android.hardware.touchscreen` 設 `required="false"`（TV-MT）。
  - 加 320×180 px 的 banner（TV-LB）。banner 不可以用服務的商標（REQ-XPL-023）。
- TV-PS 要求 `minSdkVersion` 不大於 31。AND 的手機條件是 Android 9（API 28）以上，符合。

---

## 6. 安裝方式

**結論：Google Play 不可行，側載可行。** 理由同 AND 第 6 節。

### 6.1 Google Play 的電視版

- TVQ 的 TV-G2 要求遵守 Play 的開發者政策。上架的風險同 AND 第 6.1 節。
- TVQ 的 TV-G5 要求附上登入的測試帳號。本專案不可以把服務的帳號交給第三方。這是不上架的另一個理由。
- TVQ 的 TV-G6 要求 2026-08-01 起同時支援 32 位元與 64 位元，以及 16 KB 分頁。側載不受這條限制。cargo-ndk 加入 `armv7-linux-androideabi` 目標就能產生 32 位元的 `.so`。**[不確定]** 這是否需要額外設定。

### 6.2 側載

| 方式 | 內容 | 來源 |
|---|---|---|
| `adb install` 經 USB | 部分電視有 USB 偵錯。機上盒通常沒有資料用的 USB 連接埠 | TVC「Run on a physical device」 |
| `adb install` 經網路 | Google TV 有「Wireless debugging」。先用 `adb pair` 配對，再用 `adb connect` 連線。配對用的連接埠和連線用的不同。電視重新開機後，連接埠會改變 | ADBW |
| 開發者驗證 | 驗證規則適用通過認證的 Android 裝置，包含 Android TV。電視的實施時程，Google 沒有公告。`adb install` 不受限制 | ADVTV、AND 第 6.2 節 **[不確定]** |

- 建議：開發與 qa 用無線偵錯加 `adb install`。
- 安裝說明不可以有 root 或關閉安全機制的步驟（REQ-XPL-020）。開發人員選項與無線偵錯不算關閉安全機制。
- 無線偵錯的連接埠開在區域網路上。用完後關閉「Wireless debugging」。

---

## 7. 播放進度回報、字幕、音軌

**結論：可行，同 AND 第 7 節。** Media3 與共用核心的做法相同。

差異：

- TVQ 的 TV-NP 規定使用者回到主畫面時，影片必須暫停。Kotlin 層在 `onStop` 暫停播放。核心照常送 engage 與 keepAlive 事件。
- TVQ 的 TV-BU 規定播放中不可以進入 Ambient Mode。播放時設定 `FLAG_KEEP_SCREEN_ON`。

---

## 7A. 遙控器輸入（REQ-XPL-003 的 TV 段）

**結論：可行。** 用 Compose for TV，不用 Leanback。

| 項目 | 做法 | 來源 |
|---|---|---|
| UI 函式庫 | TVC 把 Compose for TV（`androidx.tv.foundation`、`androidx.tv.material`）列為建議做法。Leanback 是舊的 UI 函式庫 | TVC |
| 焦點移動 | 所有功能都能用 5 向 D-pad 操作（TV-DP）。不依賴「Menu」鍵（TV-DM） | TVQ |
| 返回鍵 | 在最上層按返回鍵，回到電視的主畫面（TV-DB） | TVQ |
| 播放控制 | 播放中按 D-pad 中央鍵切換播放與暫停。左右鍵倒轉與快轉（TV-PC）。回應 `KEYCODE_MEDIA_PLAY_PAUSE`（TV-PP） | TVQ |
| 文字輸入 | 登入與搜尋用系統的螢幕鍵盤。可以加語音輸入（TV-VS，Tier 2） | TVQ |
| 畫面邊界 | 文字與按鈕不可以被畫面邊緣切掉（TV-OV） | TVQ |

- 快轉與倒轉沿用核心的跳轉。**[不確定]** 跳轉的步長。X1 的 UI 任務決定。
- 手機版的觸控 UI 不用在電視。電視用另一個 activity（TVC 的「Declare a TV activity」）。

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 可行 | 同 AND | X1 探測 |
| 2. license 要求 | 要實測，預期不可行 | 電視上合法的網頁身分只有 Android 上的 Chrome。跟著 AND 的 T1 | T1、T1-TV |
| 3. CDM 與 DRM 元件 | 可行 | 同 AND。安全等級依裝置 | T2 |
| 4. 解析度 | 要實測 | 服務決定。HDCP 每次都檢查 | T1-TV、T2 |
| 5. 共用核心 | 有條件可行 | 同 AND。manifest 加 TV 的宣告 | X1 建置 |
| 6. 安裝 | 側載可行，Google Play 不可行 | 無線偵錯加 `adb install` | 無 |
| 7. 進度、字幕、音軌 | 可行 | 同 AND。離開 App 時暫停 | X1 探測 |
| 7A. 遙控器 | 可行 | Compose for TV，D-pad 焦點 | X1 UI |
| 整體 | 要實測，預期不可行 | 技術上可行。決定因素是 AND 的 T1 | T1 |

### 8.2 任務拆分

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | AND 的 T1 | 見 AND 第 9 節 | 不可行時，本平台也判定不可行，研究停止 |
| 2 | T1-TV（使用者在自己的電視做） | 1 可以播放 | 第 9 節 |
| 3 | `X1-androidtv-ui` | 2 可以播放，且 Android 的 `X1-android-play` 已完成 | 在同一個 APK 加 TV 的 activity、manifest 宣告、Compose for TV 的 UI |
| 4 | `X1-androidtv-probe` | 3 | 在電視跑 Android 的 DRM 探測 App，記錄 T2 |

- Android TV 不另外做核心與播放的任務。這些沿用 Android 的 `TD-CORE-SPLIT`、`X1-android-build`、`X1-android-play`。

---

## 9. 要實測的項目與使用者要準備的條件

### 9.1 使用者要準備的裝置與帳號

| 項目 | 條件 | 用在 |
|---|---|---|
| Android TV 或 Google TV 裝置 1 台 | 通過 Google 認證，有 Google Play。沒有 root。Android TV 12 以上。可以開啟開發人員選項 | T1-TV、T2 |
| Linux 開發機 | 和電視在同一個區域網路。有 `adb`（platform-tools 支援 `adb pair`） | T1-TV、T2 |
| Netflix 帳號 | 現有的帳號。由 lead 發租約 | T1-TV |
| Disney+ 帳號 | D1 之後 | T1-TV（Disney+ 版） |

### 9.2 實測項目

| 編號 | 前提 | 要確認什麼 | 步驟 | 預期結果 |
|---|---|---|---|---|
| T1-TV | AND 的 T1 可以播放。Netflix 租約 | Netflix 網頁版能不能在電視上的 Chrome 播放 | 1. 經 coordinator 向 lead 申請租約。2. 在電視開啟無線偵錯，用 `adb pair` 與 `adb connect` 連線。3. 用 `adb install` 安裝手機版 Chrome 的 APK。APK 必須是 Google 簽章，安裝前用 `apksigner verify --print-certs` 確認。4. 在 Chrome 確認沒有開啟「電腦版網站」。5. 開啟 Netflix 網站並登入。6. 選 1 部電影，按播放，等 30 秒。7. 記下畫面：播放、要求下載 App，或錯誤碼。8. 關閉分頁，歸還租約，確認 license 已釋放。9. 關閉無線偵錯 | 預期要求下載 App。如果可以播放，記下 User-Agent 有沒有 `Mobile`、`esnAccessor` 的前 2 段與 manifest 請求的 profiles。不記錄 cookie 與 token |
| T1-TV（Disney+ 版） | AND 的 T1（Disney+ 版）可以播放。Disney+ 租約 | Disney+ 網頁版能不能在電視上的 Chrome 播放 | 步驟同 T1-TV 的 1～9 | 預期要求安裝 App |
| T2 | `X1-androidtv-probe`，不需要帳號 | 電視的 Widevine 安全等級與 HDCP | 同 AND 第 9.2 節的 T2。用無線偵錯取代 USB | log 有安全等級與 HDCP 的值。Sintel 在 60 秒內出現畫面 |

- T1-TV 由使用者在自己的電視做（決定 61）。只記畫面結果與身分的種類，不記 ESN、cookie、token 的值。

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| 服務不在 Android 的瀏覽器播放 | 電視沒有網頁用戶端的身分，平台不可行 | 沒有替代做法。不用官方 App 的電視 ESN 字首，不用電腦版的 User-Agent，不用 Puffin 這類雲端瀏覽器的身分 |
| 服務另外判斷電視裝置 | 手機可以播放，電視不行 | 沒有替代做法。T1-TV 確認 |
| Chrome 不在電視版的 Google Play | T1-TV 要側載 APK | 只用 Google 簽章的 APK，安裝前確認簽章 |
| 開發者驗證擴大到電視 | 未註冊的 App 不能從網站安裝 | `adb install`，或 AND 第 6.2 節的有限發布帳號 |
| 無線偵錯的連接埠開在區域網路上 | 同網路的其他裝置可能嘗試連線 | 配對要輸入電視上的代碼。用完後關閉無線偵錯 |
| 只有 L3 的電視或機上盒 | 解析度低 | 不處理。照服務給的規格播放 |

---

## 11. 查證紀錄

- 本研究的網路請求只有：Android 開發者文件、搜尋引擎、第三方網頁。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
