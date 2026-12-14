# Samsung Tizen 原生 player 可行性研究（X0-tizen）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `tizen`。

Tizen 不屬於 Android 系列或 Apple 系列，所以本文件寫完整的內容。判斷規則照 lead 決定 55、56、61～63。下列 2 份文件只用來對照：

- AND：分支 `X0-android` 的 `docs/platforms/android/research.md`。
- FTV：分支 `X0-firetv` 的 `docs/platforms/firetv/research.md`。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有安裝 Tizen Studio 或模擬器。本文件沒有 token、cookie、API 金鑰或內容金鑰的實際值。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| AND | 本專案的 Android 研究 | 分支 `X0-android` 的 `docs/platforms/android/research.md` |
| FTV | 本專案的 Fire TV 研究 | 分支 `X0-firetv` 的 `docs/platforms/firetv/research.md` |
| AVP | Samsung 文件「AVPlay API」 | https://developer.samsung.com/smarttv/develop/api-references/samsung-product-api-references/avplay-api.html （2026-12-14 讀取） |
| MSPEC | Samsung 文件「Media Specifications」的 Table 3（MSE、EME） | https://developer.samsung.com/smarttv/develop/specifications/media-specifications.html （2026-12-14 讀取） |
| WSPEC | Samsung 文件「Web Engine Specifications」 | https://developer.samsung.com/smarttv/develop/specifications/web-engine-specifications.html （搜尋引擎的摘要） |
| GSPEC | Samsung 文件「General Specifications」 | https://developer.samsung.com/smarttv/develop/specifications/general-specifications.html （搜尋引擎的摘要） |
| DFAQ | Samsung 文件「Multimedia DRM Q&A」 | https://developer.samsung.com/smarttv/develop/faq/multimedia-drm.html （2026-12-14 讀取） |
| TVD | Samsung 文件「TV Device」與「Command Line Interface」 | https://developer.samsung.com/smarttv/develop/getting-started/using-sdk/tv-device.html 、https://developer.samsung.com/smarttv/develop/getting-started/using-sdk/command-line-interface.html （搜尋引擎的摘要） |
| TFAQ | Samsung 文件「Application Testing Q&A」 | https://developer.samsung.com/smarttv/develop/faq/application-testing.html （搜尋引擎的摘要） |
| UAF | Samsung 文件「User-Agent String Format」與 TV 的 User-Agent 實例 | https://developer.samsung.com/internet/user-agent-string-format.html 、https://gist.github.com/jakub-g/b7b54852011dfd8d708fa88300452f5a 、https://useragent.in/smart-tv-user-agents |
| SOT | Samsung TV Seller Office 條款，與第三方的上架說明 | https://seller.samsungapps.com/tv/portal/terms 、https://www.ottengine.com/blog/samsung-tizen-app-submission-seller-office 、https://serverroom.net/apps/publish/samsung （搜尋引擎的摘要） |
| USC | 第三方「Samsung TV DRM: Setting Up Partner-Level Distribution」 | https://help.uscreen.tv/en/articles/15008895-samsung-tv-drm-setting-up-partner-level-distribution （2026-12-14 讀取） |
| A2S | 開源專案 Apps2Samsung（側載安裝工具）的 PR 與 issue | https://github.com/Apps2Samsung/TV-Store/pull/55 、https://github.com/Apps2Samsung/Apps2Samsung/issues/1153 、https://github.com/Apps2Samsung/Apps2Samsung/wiki/FAQ （2026-12-14 讀取） |
| CERT | 開源專案 samsung-tv-cert（用指令列申請 Samsung 憑證） | https://github.com/titlog/samsung-tv-cert （2026-12-14 讀取） |
| RBT | 第三方「A field guide to Tizen Developer Mode」 | https://robustest.com/blog/tizen-developer-mode-field-guide （2026-11-03 發布，2026-12-14 讀取） |
| VHP | Flutter 套件 `video_player_videohole`（Tizen TV 用） | https://pub.dev/documentation/video_player_videohole/latest/ （搜尋引擎的摘要） |
| NTV | 電視瀏覽器播 Netflix 的問答（第三方） | https://www.justanswer.com/tv-repair/fyeli-samsung-tv-go-smart-tvs-mode-enter-url.html 、https://eu.community.samsung.com/t5/tv/web-browser/td-p/763987/page/2 、https://windowsreport.com/browser-not-supported-samsung-tv/ |
| DTV | Disney+ 支援裝置的第三方整理 | https://www.technadu.com/what-devices-are-not-compatible-with-disney-plus/224293/ 、https://www.bingegauge.com/disney-plus-compatible-devices/ |
| WASM | 在 Tizen 6.0 電視執行 WebAssembly 的開源專案 | https://github.com/zabique/sm64-tizen （搜尋引擎的摘要） |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。服務的支援範圍只取自第三方網頁與 AND 的整理，標 **[不確定]**。
- 只取得搜尋引擎摘要的 Samsung 文件，內容和頁面不一定相同。依這類來源寫的結論標 **[不確定]**。
- 標記 **[不確定]** 與 **[背景]** 的意思同 AND 第 0.2 節。

### 0.2 範圍

| 項目 | 範圍 | 理由 |
|---|---|---|
| 裝置 | Samsung 智慧電視，Tizen 5.0（2019 年機種）以上 | 第 5 節的 WebAssembly 要 Chromium 57 以上。Tizen 4.0（2018）的引擎是 M56 |
| App 類型 | Tizen 網頁 App（`.wgt`） | Samsung 的電視工具與文件以網頁 App 為主（TVD）。.NET App 不研究 |
| 不包含 | Orsay（2015 年以前的機種）、Samsung 的電子看板、Tizen 手錶 | 不是本專案的目標裝置 |

型號年份與 Tizen 版本、網頁引擎（WSPEC、GSPEC）：

| 年份 | Tizen | Chromium |
|---|---|---|
| 2019 | 5.0 | M63 |
| 2020 | 5.5 | M69 |
| 2021 | 6.0 | M76 |
| 2022 | 6.5 | M85 |
| 2023 | 7.0 | M94 |
| 2024 | 8.0 | M108 |
| 2025 | 9.0 | M120 |
| 2026 | 10.0 | M130 |

---

## 1. DRM 路徑與可用的 API

**結論：可行。** 用 plan.md 第 2 節的路徑 C：EME 加 MSE 加 `<video>`。AVPlay 不用。

### 1.1 可用的 API

| API | 內容 | 來源 |
|---|---|---|
| EME | 2015～2026 年的機種都支援。Tizen 5.0 以上符合 W3C 2017-09-18 的 Recommendation | WSPEC、MSPEC |
| EME 的 key system | Widevine Modular 從 Tizen 2.4 支援。各版本：5.0 是 v14.1，6.0 是 v16.3，7.0 與 8.0 是 v17.1，9.0 是 v18.1，10.0 是 v18.5。PlayReady 也支援（SL2000、SL3000） | MSPEC |
| MSE | 支援。App 自己把分段交給 `SourceBuffer` | MSPEC |
| AVPlay | Samsung 的播放器 API。`setDrm()` 支援 `PLAYREADY`、`WIDEVINE_CDM`、`VERIMATRIX`。AVP 寫「Tizen 5.0 以上用 `EME_WIDEVINE_CDM`，不用 `WIDEVINE_CDM`」 | AVP |
| PlayReady 的狀態 | Samsung 說 PlayReady 在 Tizen TV 已經不建議新機種使用 | GSPEC **[不確定]** |

### 1.2 選 EME 加 MSE，不選 AVPlay

| 比較 | EME 加 MSE | AVPlay |
|---|---|---|
| 串流的輸入 | App 用 `fetch` 下載分段，交給 `SourceBuffer` | AVPlay 讀 URL（DASH、HLS、Smooth Streaming） |
| Netflix 的串流 | 分段式 fMP4，沒有 DASH 播放清單（AND 第 7.1 節）。MSE 可以直接用 | 要在本機產生 DASH 播放清單，類似 iOS 研究的做法 A |
| license 請求 | `MediaKeySession` 的 `message` 事件交出 challenge。App 用 MSL 包裝後送出，把回應交給 `update()` | `ondrmevent` 交出 challenge，App 用 `setDrm(...InstallLicense...)` 安裝 |
| 跨平台 | webOS 也用 EME，程式可以共用 | 只有 Samsung |

- 判定：用 EME 加 MSE。AVPlay 只在 EME 不能播放 Netflix 的 fMP4 時，才由 X1 的探測任務評估。
- key system 用 `com.widevine.alpha`。理由：服務用 Widevine。PlayReady 不研究。

### 1.3 和 Linux 流程的差異

| 步驟 | Linux（路徑 A） | Tizen（路徑 C） |
|---|---|---|
| license challenge | CDM 的 `CreateSessionAndGenerateRequest` | `MediaKeySession.generateRequest()` |
| license 回應 | CDM 的 `UpdateSession` | `MediaKeySession.update()` |
| 影片 | `DecryptAndDecodeFrame`，畫面在本程序 | 電視的受保護管線解密與解碼，直接顯示 |
| 音訊 | CDM `Decrypt` 再用 libav 解碼 | 電視解密與解碼，聲音不回到 App |

### 1.4 硬界線在 Tizen 的做法

- 加密的分段直接交給 `SourceBuffer.appendBuffer()`。App 不解密。
- EME 不提供把解密後的樣本交回 App 的 API。
- 不讀回畫面與聲音（REQ-XPL-021）。下列 API 不可以用在播放加密內容的 `<video>`：`CanvasRenderingContext2D.drawImage()`、`HTMLMediaElement.captureStream()`、`MediaRecorder`、WebGL 的 `texImage2D()`、Web Audio 的 `createMediaElementSource()`。review 用 `rg` 檢查。
- App 不讀、不印 license 回應的內容。license 回應原樣交給 `update()`。

---

## 2. license 伺服器對非官方 Tizen 用戶端的要求

**結論：要實測，預期不可行。** Tizen 只有 1 種網頁用戶端的身分：Samsung 電視的瀏覽器。公開資料說 Netflix 與 Disney+ 都不支援電視的瀏覽器。Samsung 電視不能安裝其他瀏覽器，所以沒有其他身分可以用。實測 T1-TZ 由使用者在自己的電視做（決定 61）。

本節依 REQ-XPL-001 先寫。

### 2.1 Tizen 上的身分

| 身分 | 送出的 User-Agent（例） | 能不能當本專案的身分 | 來源 |
|---|---|---|---|
| Samsung 電視的瀏覽器（Internet） | `Mozilla/5.0 (SMART-TV; Linux; Tizen 5.0) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/2.2 Chrome/63.0.3239.84 TV Safari/537.36`。`SMART-TV` 加 `Tizen` 表示 Samsung 電視 | 這是 Tizen 唯一的瀏覽器身分。服務要先能在這個瀏覽器播放 | UAF |
| 網頁 App 的執行環境 | 和瀏覽器相近的 TV User-Agent（UAF 的 webview 實例）。這是本專案的 App 實際送出的值 | 要 lead 決定（2.2 節） | UAF **[不確定]** |
| 其他瀏覽器 | Samsung 電視不能安裝 Chrome、Firefox、Edge | 沒有 | NTV |
| 官方 App 的身分 **[背景]** | 官方 App 在 Samsung 電視用電視類別的 ESN 字首 | 不可以用（決定 56、REQ-XPL-025） | AND 第 2.2 節 |

- 和 FTV 的差異：Fire TV 還有側載 Chrome 這條路。Tizen 沒有。T1-TZ 不能播放時，本平台直接判定不可行。
- 不可以的做法：User-Agent 寫電腦上的 Chrome 或其他作業系統。App 實際在 Tizen 上執行，寫電腦的 Chrome 就是宣稱其他作業系統與瀏覽器（REQ-XPL-025）。

### 2.2 用電視瀏覽器的身分是否在界線內

對照 REQ-XPL-025：

| 項目 | 情況 | 判斷 |
|---|---|---|
| 作業系統 | User-Agent 寫 Tizen。App 也在 Tizen 上執行 | 符合 |
| DRM | 瀏覽器與網頁 App 用同一個電視的 Widevine（MSPEC 的 EME 表） | 符合 **[不確定]** |
| 瀏覽器家族 | 網頁 App 的執行環境和瀏覽器用同一個網頁引擎。執行環境自己送出 TV 的 User-Agent。App 不改 User-Agent | 符合 **[不確定]**。T1-TZ 可以播放時，lead 確認 |
| ESN 字首 | 只用網站在電視瀏覽器給的字首 | 只有 T1-TZ 可以播放時才有字首 |

- 建議：T1-TZ 可以播放時，lead 再確認網頁 App 的 User-Agent 算不算「實際的瀏覽器家族」。T1-TZ 不能播放時，不用決定。

### 2.3 Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援的平台 | 電腦、iPad、Meta Quest。沒有電視 | AND 第 2.2 節 **[不確定]** |
| 電視的瀏覽器 | 第三方的技術人員說 Netflix 不支援電視的瀏覽器，要用電視的 App。Samsung 論壇的管理員也要使用者從 Smart Hub 安裝 App | NTV **[不確定]**。資料約 6 年前，機種較舊 |
| 現在的機種 | 沒有找到 2019 年以後的機種用瀏覽器播放 Netflix 的紀錄。也沒有找到明確的錯誤畫面 | NTV **[不確定]** |
| 電腦上的 Samsung Internet | Netflix 不支援。使用者把 User-Agent 改成 Chrome 才能播放。這是偽造身分，本專案不採用 | https://community.samsung.com/us/conversations/samsung-apps-and-services/Netflix-does-not-play-on-Samsung-Browser/us_3576116 |

- 推論：Netflix 依瀏覽器與作業系統決定支援範圍。電腦上的 Samsung Internet 都不支援，電視的瀏覽器預期也不支援。
- **[不確定]** 網站在電視瀏覽器打開時，`esnAccessor` 有沒有值，字首是什麼。T1-TZ 只記畫面結果。

### 2.4 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 電視瀏覽器 | Disney+ 的需求說明寫：智慧電視、遊戲機與其他裝置的瀏覽器不支援 | DTV **[不確定]** |
| Samsung | Disney+ 支援 2016 年以後的 Tizen 電視，用 App。不支援 Orsay 與內建的瀏覽器 | DTV **[不確定]** |

- 結論：要實測，預期不可行。T1-TZ（Disney+ 版）等 Disney+ 帳號與租約工具（M4）準備好再做。

### 2.5 裝置認證

- license challenge 由電視的 Widevine 產生，內含電視自己的裝置憑證。本專案不修改（REQ-XPL-020）。
- **[不確定]** 服務的 license 伺服器有沒有用裝置憑證限定「只發給官方 App」。公開資料沒有寫。服務拒絕時，判定不可行。

### 2.6 結論與停止條件

| 服務 | 結論 | 實測 |
|---|---|---|
| Netflix | 要實測，預期不可行。公開資料說電視瀏覽器不支援。沒有其他瀏覽器 | T1-TZ |
| Disney+ | 要實測，預期不可行。第三方整理的需求說明寫電視瀏覽器不支援 | T1-TZ（Disney+ 版） |

| T1-TZ 的結果 | 處理 |
|---|---|
| 電視瀏覽器不能播放 | 本平台判定不可行。pm 依 REQ-XPL-002 在 roadmap 記錄。沒有替代身分 |
| 電視瀏覽器可以播放 | lead 依 2.2 節確認身分。允許時，照第 8 節拆任務 |

- 第 1、3～7 節照 issue #108 的要求寫完。理由：issue 要求 3 個最大風險都有結論。T1-TZ 證實不可行時，這些節不再使用。

---

## 3. DRM 元件的取得方式與授權

**結論：有條件可行。** Widevine 內建在電視，網頁 App 經 EME 使用，不另外取得。條件是 DRM 播放的權限（`drmplay`）在開發者模式下可以用。來源互相矛盾，要實測（T2）。

| 項目 | 內容 | 來源 |
|---|---|---|
| 取得方式 | 電視內建 Widevine 與 PlayReady。App 不帶 CDM | MSPEC、DFAQ |
| 權限 `drmplay` | AVP 把 `setDrm()` 的權限 `http://developer.samsung.com/privilege/drmplay` 標為 Public | AVP |
| 相反的說法 1 | VHP 說使用 `drmplay` 要用 Partner 等級的憑證簽章 | VHP **[不確定]** |
| 相反的說法 2 | USC 說 Samsung 電視播放 DRM 內容，App 要經 Samsung 的 Partner 發布制度授權 | USC **[不確定]** |
| 開源專案的整理 | A2S 引用 Samsung 的設定表，`drmplay` 是 Public。社群的 155 個套件用 Public 憑證安裝 | A2S |
| EME 要不要 `drmplay` | Samsung 文件沒有寫 | **[不確定]** |
| Partner 資格 | 由 Samsung 各地區的內容負責人審核，要先在 Seller Office 有 App | SOT、USC |

- 判斷：AVP 是 Samsung 的正式文件，寫 Public。VHP、USC 可能指的是上架的 App 或原生 App。
- Partner 資格要以發布 App 的公司身分申請。本專案不上架（第 6 節），不申請。Public 憑證不能播放時，判定不可行，沒有替代做法。
- 本專案不修改 Widevine，不要求 root（REQ-XPL-020）。
- 安全等級：MSPEC 與 GSPEC 寫 Widevine Modular（L1）。第三方說部分低階機種回報 L3 **[不確定]**。X1 的探測任務用 T2 記錄。

---

## 4. 最高解析度與條件

**結論：要實測。** 解析度由服務依身分決定，本專案照單全收。

| 項目 | 內容 | 來源 |
|---|---|---|
| 畫面與影片 | App 的畫面是 1920×1080。影片在 4K 機種最高 3840×2160，在 8K 機種最高 7680×4320 | GSPEC |
| H.264 | 最高 1920×1080 | MSPEC |
| VP9 | MSE 可以到 4K、60 fps | MSPEC |
| HDCP | Samsung 文件沒有寫 App 可以查詢的方法 | **[不確定]** |
| 宣告的編碼 | manifest 請求的 profiles 只用電視瀏覽器在 T1-TZ 請求的清單（REQ-XPL-025）。不因為電視支援 HEVC 或 HDR 就另外宣告 | 決定 56 |

- **[不確定]** 以電視瀏覽器身分播放時的解析度。只有 T1-TZ 可以播放時才有意義。

---

## 5. 共用核心的接法與建置工具

**結論：有條件可行。** 共用核心編成 WebAssembly（`wasm32-unknown-unknown`），用 `wasm-bindgen` 接到 JavaScript。網路改用 `fetch`。建置與打包都可以在 Linux 上做。

### 5.1 接法

| 做法 | 判斷 | 理由 |
|---|---|---|
| WebAssembly | 採用 | 核心的加密套件（`rsa`、`aes`、`cbc`、`hmac`、`sha1`、`sha2`）是純 Rust，可以編成 WebAssembly。WASM 專案在 Tizen 6.0 電視執行成功 |
| 重寫成 JavaScript | 不採用 | 要維護 2 份 MSL 與 manifest 解析。webOS 也可以共用 WebAssembly |
| .NET | 不採用 | Rust 核心要另外接 FFI。webOS 不能共用 |

### 5.2 核心要改的部分（依 `Cargo.toml`）

| 項目 | 現況 | WebAssembly |
|---|---|---|
| HTTP | `ureq`（同步的 socket） | 不能編成 WebAssembly。把 HTTP 抽成介面，Tizen 版用瀏覽器的 `fetch` 實作 |
| 亂數 | `rand` 0.8 | `getrandom` 開啟 `js` feature |
| 桌面套件 | `eframe`、`cpal`、`libloading`、`ctrlc`、`rpassword`、`libc`、`image` | 不使用，同 AND 第 5.2 節 |
| 同步呼叫 | 核心用阻塞的流程 | 網頁是非同步。介面改成 `async`，或由 JavaScript 下載後交給核心解析 |

- 這些改動屬於 `TD-CORE-SPLIT`。AND 第 5.2 節的模組切分照用，另外加上「HTTP 由平台提供」這條。
- **[不確定]** 網頁 App 送出跨網域的請求。Tizen 網頁 App 用 `config.xml` 的 `<access origin>` 設定可以連線的網域。服務的 API 沒有給第三方網域的 CORS 標頭時，電視會不會擋下 `fetch`，要 X1 的探測任務確認。
- 建置目標：WebAssembly 輸出要能在 M63（Tizen 5.0）執行。WASM 記錄 Emscripten 的輸出要指定最低 Chromium 版本，並且 App 從 `file://` 執行，不能用 `fetch` 載入 `.wasm`。`wasm-bindgen` 的輸出也要確認這 2 點。

### 5.3 在 Linux 上建置與打包

| 步驟 | 指令 | 來源 |
|---|---|---|
| 核心 | `cargo build --target wasm32-unknown-unknown`，再執行 `wasm-bindgen` | 一般的 Rust 工具 |
| 打包 | `tizen package -t wgt -s <憑證設定檔> -- <目錄>` | TVD |
| 連線 | `sdb connect <電視 IP>`，再用 `sdb devices` 確認（連接埠 26101） | TVD、TFAQ |
| 安裝 | `tizen install -n <App>.wgt -t 0` | TVD |
| 執行 | `tizen run -p <package id>.<App 名稱> -t 0` | TVD |

- `tizen` 與 `sdb` 來自 Tizen Studio 的 Web CLI 套件。Tizen Studio 有 Linux 版（TVD）。本研究沒有安裝。
- TFAQ 寫「在電視測試要用 Tizen Studio IDE」，和 Samsung 自己的 CLI 範例不一致。**[不確定]** 只用 CLI 是否可以安裝到所有年份的電視。
- 憑證：Tizen 7.0（2023 年）以上的電視只接受 Samsung 發的憑證。申請要 Samsung 帳號，並且要電視的 DUID（A2S）。CERT 是開源的指令列工具，不用 Tizen Studio 的圖形介面。
- Tizen 自己的開發者 CA 在 2027-01-01 到期（A2S）。本專案只用 Samsung 憑證。

---

## 6. 安裝方式

**結論：Samsung 商店不上架。開發者模式安裝可行。**

### 6.1 Samsung 的商店（TV Seller Office）

- Seller Office 條款要求 App 不侵害第三方的智慧財產權，並且開發者取得所有必要的授權（SOT）。
- 新的賣家是 Public 賣家，只能在美國上架。其他國家要 Partner 資格（SOT）。
- 上架要經過 Samsung 的 QA 認證，並且要提供測試帳號（SOT）。本專案不可以把服務的帳號交給第三方（同 FTV 第 6.1 節）。
- 判斷：不上架。理由：本專案沒有服務的授權，也沒有 Partner 資格。

### 6.2 開發者模式安裝

| 步驟或限制 | 內容 | 來源 |
|---|---|---|
| 開啟開發者模式 | 在 Smart Hub 的 Apps 畫面，用遙控器輸入 `12345`。開啟 Developer mode，輸入開發機的 IP，按 OK，重新開機。有「Samsung Instant On」時，要拔掉電源再接上 | TVD |
| Tizen 10 | 先在 Apps 往下捲到 App Settings，再輸入 `12345` | A2S |
| 開發機數量 | 只接受 1 個開發機 IP。開發機的 IP 改變後，電視不接受連線 | RBT |
| 有效期 | Samsung 的開發者模式不會到期。已安裝的 App 在憑證到期後仍然可以用，憑證只在安裝時檢查 | RBT、A2S **[不確定]** |
| 裝置數量 | 經銷憑證綁定電視的 DUID。1 張憑證可以加入多台電視的 DUID。上限沒有公開 | A2S、CERT **[不確定]** |
| 韌體更新 | 第三方回報電視韌體更新後，側載的 App 消失，要重新安裝 | https://forum.jellyfin.org/printthread.php?tid=10583 **[不確定]** |

- 開發者模式不算關閉安全機制。電視不用 root（REQ-XPL-020）。
- 建議：開發與 qa 用開發者模式加 `tizen install`。DUID 寫進第 9 節的準備項目。

---

## 7. 播放進度回報、字幕、音軌

**結論：可行。** 用網頁的標準 API，核心的邏輯不變。

| 項目 | 做法 | 來源 |
|---|---|---|
| 播放進度 | 讀 `<video>` 的 `currentTime`，聽 `timeupdate`、`pause`、`ended` 事件，交給核心的 `playreport` 邏輯 | 網頁標準 |
| 跳轉 | 設定 `currentTime`。App 用核心算出要下載的分段，交給 `SourceBuffer` | 網頁標準 |
| 字幕 | 核心解析 WebVTT（現有的 `subs`）。App 用 HTML 元素疊在 `<video>` 上顯示，或用 `<track>` | 網頁標準 |
| 音軌 | Netflix 的音軌是不同的串流。換音軌時，App 改下載另一個音軌的分段，交給音訊的 `SourceBuffer` | AND 第 7.4 節 |
| AVPlay 的做法 **[背景]** | `getCurrentTime()`、`oncurrentplaytime`、`onsubtitlechange`、`getTotalTrackInfo()`、`setSelectTrack("AUDIO")`。本專案不用 AVPlay | AVP |

- 字幕不用 Canvas 讀取 `<video>` 的畫面。疊加顯示只用 HTML 元素（1.4 節）。
- **[不確定]** 各年份網頁引擎的 MSE 換音軌與跳轉的行為。X1 的探測任務確認。

---

## 7A. 遙控器輸入（REQ-XPL-003 的 TV 段）

**結論：可行。** 用 Tizen 的 TV Input Device API 註冊按鍵。

| 項目 | 做法 | 來源 |
|---|---|---|
| 方向鍵、OK 鍵、返回鍵 | 預設送出 `keydown` 事件，不用註冊。返回鍵的 key code 是 10009 | https://developer.samsung.com/smarttv/develop/guides/user-interaction/remote-control.html **[不確定]** |
| 媒體鍵 | 播放、暫停、停止、快轉、倒轉要先用 `tizen.tvinputdevice.registerKey()` 註冊 | 同上 **[不確定]** |
| 返回鍵在最上層 | 結束 App（`tizen.application.getCurrentApplication().exit()`），回到電視的主畫面 | 同上 **[不確定]** |
| 焦點移動 | 所有功能都能只用方向鍵與 OK 鍵操作。不依賴數字鍵與色彩鍵 | 同 AND 系列的 TV 規則（FTV 第 7A 節） |
| 文字輸入 | 登入與搜尋用 `<input>` 加電視的螢幕鍵盤 | 網頁標準 |

- 快轉與倒轉沿用核心的跳轉。

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 可行 | EME 加 MSE 加 `<video>`，key system `com.widevine.alpha`。不用 AVPlay | X1 探測 |
| 2. license 要求 | 要實測，預期不可行 | 唯一的身分是電視瀏覽器。公開資料說 Netflix、Disney+ 不支援電視瀏覽器。沒有其他瀏覽器 | T1-TZ |
| 3. DRM 元件 | 有條件可行 | 內建 Widevine。`drmplay` 的等級來源互相矛盾 | T2 |
| 4. 解析度 | 要實測 | 服務決定。H.264 最高 1080p | T1-TZ、T2 |
| 5. 共用核心 | 有條件可行 | WebAssembly 加 `wasm-bindgen`。HTTP 改用 `fetch`。CORS 不確定。Linux 可以建置與打包 | X1 建置 |
| 6. 安裝 | 開發者模式可行，商店不上架 | Tizen 7.0 以上要 Samsung 憑證與 DUID | 無 |
| 7. 進度、字幕、音軌 | 可行 | 網頁標準 API | X1 探測 |
| 7A. 遙控器 | 可行 | TV Input Device API | X1 UI |
| 整體 | 要實測，預期不可行 | 技術上可行。決定因素是第 2 節 | T1-TZ |

### 8.2 3 個最大風險

| 風險 | 結論 |
|---|---|
| 網頁用戶端的身分 | 要實測，預期不可行。T1-TZ 不能播放時，沒有其他合法身分，平台不可行（2.6 節） |
| 非官方 App 的安裝 | 可行。開發者模式不會到期，1 台電視只接受 1 個開發機 IP。Tizen 7.0 以上要 Samsung 帳號與 DUID。商店不上架（第 6 節） |
| DRM 元件 | 有條件可行。Samsung 文件寫 `drmplay` 是 Public，2 份第三方資料說要 Partner。T2 確認（第 3 節） |

### 8.3 任務拆分

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | T1-TZ（使用者在自己的電視做） | Tizen 5.0 以上的電視。Netflix 租約 | 第 9 節 |
| 2 | 依 T1-TZ 結果 | | 依 2.6 節的表處理。不可行時，pm 在 roadmap 記錄，研究停止 |
| 3 | lead 確認身分 | 1 可以播放 | 2.2 節 |
| 4 | `X1-tizen-probe` | 3 允許 | 最小的網頁 App：用 EME 加 MSE 播放公開的 Widevine 測試串流，不用服務。記錄 T2（安全等級、`drmplay` 在 Public 憑證下能不能用）。另外測試 `fetch` 的 CORS |
| 5 | `TD-CORE-SPLIT` 的 WebAssembly 目標 | 4 | 核心加上 `cargo build --target wasm32-unknown-unknown`。HTTP 抽成介面 |
| 6 | `X1-tizen-build` | 5 | `wasm-bindgen` 加 Tizen 網頁 App 的骨架、打包、安裝 |
| 7 | `X1-tizen-play` | 6 | MSL、license、MSE 播放、進度回報、字幕、音軌 |
| 8 | `X1-tizen-ui` | 7 | 目錄與遙控器輸入 |

- webOS 也用 EME 加 WebAssembly。`X0-webos` 可以引用本文件的第 1、5、7 節，只寫差異。

---

## 9. 要實測的項目與使用者要準備的條件

### 9.1 使用者要準備的裝置與帳號

| 項目 | 條件 | 用在 |
|---|---|---|
| Samsung 智慧電視 1 台 | Tizen 5.0（2019 年機種）以上。沒有 root。可以開啟開發者模式 | T1-TZ、T2 |
| Linux 開發機 | 和電視在同一個區域網路，IP 固定 | T2 |
| Samsung 帳號 | 免費帳號。申請 Samsung 憑證用（Tizen 7.0 以上必要） | T2 |
| 電視的 DUID | 申請經銷憑證用。在 Tizen Studio 的 Device Manager 讀取，或由 CERT 這類工具讀取 | T2 |
| Netflix 帳號 | 現有的帳號。由 lead 發租約 | T1-TZ |
| Disney+ 帳號 | D1 之後 | T1-TZ（Disney+ 版） |

確認 Tizen 版本：在電視的「設定 > 支援 > 關於此電視」看型號，型號年份 2019 以上就可以用（0.2 節的表）。**[不確定]** 選單名稱依年份不同。

### 9.2 實測項目

| 編號 | 前提 | 要確認什麼 | 步驟 | 預期結果與停止條件 |
|---|---|---|---|---|
| T1-TZ | Tizen 5.0 以上的電視。Netflix 租約 | Netflix 網頁版能不能在電視瀏覽器播放 | 1. 經 coordinator 向 lead 申請租約。2. 在電視開啟瀏覽器（Internet）。3. 確認瀏覽器沒有切到電腦版網站，User-Agent 設定保持預設。4. 開啟 Netflix 網站並登入。5. 選 1 部電影，按播放，等 30 秒。6. 記下畫面：播放、要求安裝 App、錯誤碼，或不能開啟網站。7. 關閉分頁，歸還租約，確認 license 已釋放 | 預期要求安裝 App 或不能播放。出現這個結果時停止，不再測試其他設定。可以播放時，只記畫面結果與 User-Agent 的種類。記錄 ESN 字首與 profiles 的方法由 lead 另外決定。不記錄 cookie 與 token |
| T1-TZ（Disney+ 版） | Disney+ 租約 | Disney+ 網頁版能不能在電視瀏覽器播放 | 步驟同 T1-TZ 的 1～7 | 預期不能播放 |
| T2 | `X1-tizen-probe`，不需要服務的帳號 | Widevine 的安全等級、`drmplay` 在 Public 憑證下能不能用、`fetch` 的 CORS | 1. 開啟電視的開發者模式，填開發機 IP。2. 用 Samsung 帳號與 DUID 申請憑證。3. `tizen install` 安裝探測 App。4. 播放公開的 Widevine 測試串流 60 秒。5. 記錄 log | log 有安全等級。測試串流在 60 秒內出現畫面。不能播放時，記下錯誤，依第 3 節判斷 |

- T1-TZ 由使用者在自己的電視做（決定 61）。只記畫面結果與身分的種類，不記 ESN、cookie、token 的值。
- T1-TZ 不能播放時，不做 T2。

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| 服務不在電視瀏覽器播放 | 沒有網頁用戶端的身分，平台不可行 | 沒有替代做法。電視不能安裝其他瀏覽器。不用官方 App 的電視 ESN 字首，不用電腦版的 User-Agent |
| 網頁 App 的身分不在界線內 | lead 判定網頁 App 的 User-Agent 不算電視瀏覽器 | 沒有替代做法。平台判定不可行 |
| `drmplay` 要 Partner 資格 | Public 憑證不能播放 DRM 內容 | 沒有替代做法。本專案不申請 Partner 資格，平台判定不可行 |
| 服務的 API 擋跨網域請求 | CORS 擋下 `fetch` | 先查 Tizen 網頁 App 的 `<access origin>` 能不能放行。不能時沒有替代做法 |
| 舊機種的網頁引擎 | Tizen 5.0 是 M63，新的 JavaScript 語法不能執行 | 建置時指定最低版本。Tizen 4.0 以下不支援 |
| 韌體更新後 App 消失 | 使用者要重新安裝 | 安裝說明寫重新安裝的步驟 |
| 開發者模式只接受 1 個開發機 IP | 開發機換 IP 後不能安裝 | 開發機用固定 IP |
| 只有 L3 的機種 | 解析度低 | 不處理。照服務給的規格播放 |

---

## 11. 查證紀錄

- 本研究的網路請求只有：Samsung 開發者文件、GitHub、pub.dev、搜尋引擎、第三方網頁。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
