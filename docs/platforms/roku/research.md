# Roku 原生 player 可行性研究（X0-roku）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `roku`。

判斷規則照 lead 決定 55、56、61～65。另外照「決定 61～65 補充」：預期不可行時直接無限延期，不排實測。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有安裝 Roku SDK 或其他 Roku 工具。本文件沒有 token、cookie、API 金鑰或內容金鑰的實際值。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| WO | 本專案的 webOS 研究 | 分支 `X0-webos` 的 `docs/platforms/webos/research.md` |
| TZ | 本專案的 Tizen 研究 | 分支 `X0-tizen` 的 `docs/platforms/tizen/research.md`（PR #109 PASS） |
| AND | 本專案的 Android 研究 | 分支 `X0-android` 的 `docs/platforms/android/research.md` |
| RBR | Roku 支援頁「Does my Roku streaming device have an internet web browser?」 | https://support.roku.com/article/can-i-browse-the-internet （搜尋引擎的摘要） |
| RBW | Roku 瀏覽器的第三方整理 | https://www.androidauthority.com/does-roku-have-a-web-browser-3259796/ 、https://www.online-tech-tips.com/can-you-use-web-browser-on-roku/ （搜尋引擎的摘要） |
| RCM | Roku 文件「Content metadata」（`drmParams` 的欄位） | https://developer.roku.com/dev/docs/content-metadata （搜尋引擎的摘要。直接讀取時伺服器回 403） |
| RCP | Roku 文件「DRM & content protection」 | https://developer.roku.com/dev/docs/content-protection （搜尋引擎的摘要。直接讀取時伺服器回 403） |
| RPV | Roku 文件「Playing Videos」 | https://developer.roku.com/dev/docs/playing-videos （搜尋引擎的摘要） |
| RPR | Roku 部落格「Support for PlayReady DRM ending in some regions」 | https://blog.roku.com/developer/playready-sunset （搜尋引擎的摘要） |
| RSC | Roku 論壇「Receiving error when using serviceCert」 | https://forum.developer.roku.com/t/receiving-error-when-using-servicecert-to-include-out-of-band-widevine-certificate/11608 （搜尋引擎的摘要） |
| RAV | Roku 舊版 SDK 文件「Audio and Video Support」 | https://sdkdocs-archive.roku.com/Audio-and-Video-Support_3737490.html （搜尋引擎的摘要。文件約 7～8 年前） |
| FSD | Roku 開發的第三方整理（DRM、安全等級、HDCP） | https://www.forasoft.com/learn/ott/articles-ott/roku-development （搜尋引擎的摘要） |
| RBS | Roku 文件「roRSA」「ifRSA」「roHMAC」「ifEVPCipher」 | https://developer.roku.com/docs/references/brightscript/components/rorsa.md 、https://developer.roku.com/dev/docs/ifrsa 、https://developer.roku.com/docs/references/brightscript/components/rohmac.md 、https://sdkdocs.roku.com/display/sdkdoc/ifEVPCipher （搜尋引擎的摘要） |
| RDM | 開發者模式與側載的第三方說明 | https://sideload.com/guides/roku/ 、https://www.ottengine.com/blog/how-to-sideload-roku-channel-developer-mode 、https://wesellis.com/blog/roku-developer-mode-media-player/ （搜尋引擎的摘要） |
| RBC | Roku 部落格「Roku sunsetting non-certified channels」 | https://blog.roku.com/developer/beta-channels （搜尋引擎的摘要） |
| RCC | Roku 認證檢查表與開發者協議 | https://docs.roku.com/published/channelcertificationchecklist/en/us （約 2019 年版）、https://selectbroadcasting.org/roku/documents/Roku%20Channel%20Developer%20Agreement%20and%20Program%20Requirements.pdf （第三方存放的副本）（搜尋引擎的摘要） |
| RKE | Roku 文件「onKeyEvent()」 | https://developer.roku.com/dev/docs/onkeyevent 、https://gist.github.com/rymawby/7622aa9a0c1548df5eff530728d5859f （搜尋引擎的摘要） |
| RVN | Roku 文件「Video」節點與「Closed caption」 | https://sdkdocs-archive.roku.com/Video_1607265.html 、https://developer.roku.com/dev/docs/closed-caption （搜尋引擎的摘要） |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。
- Roku 開發者網站直接讀取時回 403。Roku 文件的內容只取自搜尋引擎的摘要，內容和頁面不一定相同。依這類來源寫的細節標 **[不確定]**。第 2 節的結論不依賴這些細節。
- 標記 **[不確定]** 與 **[背景]** 的意思同 AND 第 0.2 節。

### 0.2 範圍

| 項目 | 範圍 | 理由 |
|---|---|---|
| 裝置 | Roku 播放器與 Roku TV | 同一個 Roku OS |
| App 類型 | Roku channel（BrightScript 加 SceneGraph），播放用 `Video` 節點 | Roku 只有這一種 App |
| 不包含 | 螢幕鏡像、AirPlay | 播放在手機或電腦上執行，Roku 只顯示畫面。這不是 Roku 平台的 player |

### 0.3 本文件的寫法

- 第 2 節的結論是預期不可行。依 REQ-XPL-002，研究在第 2 節停止。
- issue #114 要求 3 個最大風險都有結論，並要求寫第 5 項的界線。所以第 1、3、5、6 節寫短版。第 4、7 節只寫停止的理由。遙控器輸入一節寫短版（REQ-XPL-003 的 TV 段）。
- lead 重新評估時，再補完第 4、7 節。

---

## 1. DRM 路徑與可用的 API

**結論：有條件可行（只看技術）。** 用 plan.md 第 2 節的「Roku 播放器」：`Video` 節點加 `ContentNode` 的 `drmParams`。解密與解碼都在 Roku OS 中，畫面不回到 App。

| 項目 | 內容 | 來源 |
|---|---|---|
| 設定方式 | `ContentNode` 的 `drmParams`（roAssociativeArray）。`keySystem` 寫 `Widevine`，`licenseServerURL` 寫 license 伺服器的網址。串流格式 `dash` | RCM、RPV |
| manifest 項目 | channel 的 `manifest` 檔加 `requires_widevine_drm=1` 與 `requires_widevine_version=1.0` | RPV |
| Widevine 版本 | Roku OS 9.4 起，沒有安全處理器的裝置也支援 Widevine v16 | RPV **[不確定]** |
| PlayReady | 已不建議使用。美國、加拿大、拉丁美洲在 2025-06-30 後停止支援。英國的商店還可以用 | RPR |
| 服務憑證 | `serviceCert` 欄位放 Widevine 的服務憑證，由 App 自己取得 | RCM、RSC **[不確定]** |
| 包裝 license 請求 | Roku OS 14.6 起有 `licReqTemplate`、`templateType`、`requestField`、`responseField`。用途是把 challenge 放進 JSON 或 XML 的指定欄位，再從回應的指定欄位取出 license | RCM **[不確定]** |
| license 請求的 HTTP 標頭 | 預期用 `Video` 節點的 HTTP agent 設定。**[不確定]** 欄位名稱 | RCM |

- 硬界線：license 請求與回應由 Roku OS 自己送出與處理。App 拿不到解密後的樣本，也沒有讀回畫面的 API（RVN）。這符合 REQ-XPL-021。
- 限制：`licReqTemplate` 只把 challenge 放進固定格式的欄位。它不能對請求加密或簽章。第 2.4 節說明這個限制的影響。

---

## 2. license 伺服器對非官方 Roku 用戶端的要求

**結論：預期不可行，無限延期。** Roku 沒有瀏覽器，所以 Roku 上沒有網頁用戶端的身分。唯一能取得 license 的身分是各服務的官方 Roku channel。依決定 56 與 REQ-XPL-025，本專案不可以用官方 App 的身分。依決定 61～65 補充，不排實測。

本節依 REQ-XPL-001 先寫。

### 2.1 Roku 上的身分

| 身分 | 內容 | 能不能當本專案的身分 | 來源 |
|---|---|---|---|
| 瀏覽器 | Roku 播放器與 Roku TV 都沒有內建瀏覽器。Roku 支援頁寫「不提供瀏覽網頁的功能」 | 沒有這個身分 | RBR |
| 第三方的瀏覽器 channel | 早期有簡單的瀏覽器 channel，Roku 已全部移除。現有的投放類 channel 不能播放有 DRM 的網站 | 沒有 | RBW **[不確定]** |
| 認證規則 | 認證檢查表 2.2 節：App 不可以內嵌瀏覽器、其他 App 或第三方的內容服務 | 本專案不能在 channel 中做一個瀏覽器 | RCC **[不確定]** |
| 官方 channel 的身分 **[背景]** | 官方 channel 用服務給 Roku 裝置的 ESN 字首與服務自己的協定 | 不可以用（決定 56、REQ-XPL-025） | AND 第 2.2 節 |

- 和 Tizen、webOS 的差異：Tizen 與 webOS 至少有電視瀏覽器的身分，要看服務支不支援（TZ、WO 第 2 節）。Roku 連這個身分都沒有。
- 不可以的做法：
  - User-Agent 寫電腦上的 Chrome 或其他瀏覽器。這是宣稱其他作業系統與瀏覽器。
  - 用 Roku 裝置的 ESN 字首。這是官方 App 的裝置身分。
  - 在 channel 中做一個瀏覽器引擎，送出瀏覽器的 User-Agent。這不是實際的瀏覽器家族，並且違反 Roku 的認證規則。

### 2.2 Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援的平台 | 電腦、iPad、Meta Quest。沒有電視與串流盒 | AND 第 2.2 節 **[不確定]** |
| Roku 上的播放方式 | 只有官方 channel | RBW |
| 判斷 | 網頁協定要配合瀏覽器的身分。Roku 沒有瀏覽器，所以沒有合法的網頁用戶端身分 | 決定 56、REQ-XPL-025 |

### 2.3 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 電視瀏覽器 | Disney+ 的需求說明寫：智慧電視的瀏覽器不支援 | TZ 的 DTV **[不確定]** |
| 判斷 | Roku 沒有瀏覽器。結論同 Netflix | RBR |

### 2.4 協定上的另一個障礙（假設身分問題解決）

本節只說明技術障礙。身分問題（2.1 節）已經決定結論，本節不改變結論。

- Netflix 的 license 請求包在 MSL 訊息中。MSL 對內容加密並加簽章（本專案的 `src/msl.rs`）。
- Roku 的 `Video` 節點自己產生 challenge，自己送出請求。`licReqTemplate` 只能把 challenge 放進 JSON 或 XML 的欄位，不能加密或簽章（第 1 節）。
- BrightScript 的 `roRSA` 只有簽章與驗證，沒有 RSA 加密。`roEVPCipher` 只有對稱式加密（RBS）。MSL 的金鑰交換要在 BrightScript 中另寫。
- 由其他機器代送 license 請求，違反第 5.2 節的界線。
- 所以就算有合法身分，`Video` 節點也預期不能送出 MSL 格式的 license 請求。**[不確定]** Roku 是否有給合作夥伴的其他 API。

### 2.5 裝置認證

- license challenge 由 Roku 的 Widevine 產生，含 Roku 裝置的用戶端資訊。本專案不修改（REQ-XPL-020）。
- **[不確定]** 服務有沒有依 Roku 裝置的用戶端資訊，只發 license 給官方 channel。本研究不能確認，也不需要確認。理由：2.1 節已經沒有身分可用。

### 2.6 結論與停止條件

| 服務 | 結論 | 實測 |
|---|---|---|
| Netflix | 預期不可行，無限延期。Roku 沒有瀏覽器，沒有網頁用戶端的身分。MSL 的 license 請求預期也不能由 `Video` 節點送出 | 不排 |
| Disney+ | 預期不可行，無限延期。Roku 沒有瀏覽器 | 不排 |

| 情況 | 處理 |
|---|---|
| 現在 | 本平台無限延期。pm 依 REQ-XPL-002 在 roadmap 記錄。不請使用者實測。沒有替代身分 |
| 有公開證據證明服務接受非官方 Roku channel | lead 重新評估。例如服務公開給第三方 Roku channel 的協定 |
| Roku 加入瀏覽器，並且服務支援這個瀏覽器 | lead 重新評估。依 WO 第 2.2 節的方式確認身分 |

---

## 3. DRM 元件的取得方式與授權

**結論：有條件可行（只看技術）。** Widevine 內建在 Roku OS 中，App 經 `drmParams` 使用，不另外取得。

| 項目 | 內容 | 來源 |
|---|---|---|
| 取得方式 | Roku OS 內建 Widevine。App 不帶 CDM | RCP、RPV |
| 權限 | channel 的 `manifest` 加 Widevine 的項目（第 1 節）。公開資料沒有寫 DRM 要合作夥伴資格 | RPV **[不確定]** |
| 側載的 channel | 公開資料沒有寫側載的 channel 能不能用 Widevine | **[不確定]** |
| 安全等級 | 許多機種是 L1，舊機種是 L2。Roku 沒有公開每個機種的等級 | FSD **[不確定]** |

- 本專案不修改 Roku OS 或 Widevine，不越獄裝置（REQ-XPL-020）。開發者模式不能繞過 DRM（RDM）。

---

## 4. 最高解析度與條件

**結論：不研究（第 2 節停止）。** 解析度由服務依身分決定。Roku 沒有可以用的身分，所以不研究。

- **[背景]** 4K 要 HDMI 2.0、HDCP 2.2、HEVC 或 VP9，輸出模式要是 2160p（RAV、FSD **[不確定]**）。

---

## 5. 共用核心的接法與建置工具

**結論：不可行（Rust 核心）。重寫成 BrightScript 技術上可行，但沒有意義。** Roku OS 只執行 BrightScript，不能執行 Rust、WebAssembly 或原生程式碼。

### 5.1 做法的比較

| 做法 | 內容 | 判斷 |
|---|---|---|
| A. 重寫成 BrightScript | 目錄、MSL、manifest、進度回報都用 BrightScript 另寫一份。網路用 `roUrlTransfer`，對稱式加密用 `roEVPCipher`，HMAC 用 `roHMAC`（RBS） | 技術上可行，工作量大。MSL 的 RSA 金鑰交換要另寫大數運算（`roRSA` 只有簽章與驗證）。license 請求仍然不能包成 MSL（2.4 節）。不建議 |
| B. 由另一台機器代送請求 | Linux 上的 Rust 核心送出目錄、manifest 等請求，Roku 只播放 | 有界線限制，見 5.2 節。身分不符，不可行 |
| C. WebAssembly | Roku 沒有網頁引擎 | 不可行 |

### 5.2 做法 B 的界線

可以經其他機器轉送的內容：

- 不含金鑰的控制訊息。例如目錄、片名資料、manifest 中的分段網址清單、播放進度。

不可以經其他機器轉送的內容：

- 內容的分段。Roku 必須直接從 CDN 下載。
- license 的請求與回應。license 回應含加密的內容金鑰，也算金鑰。
- MSL 的金鑰、cookie、token。這些只留在送出請求的那一台機器。
- 解密後的畫面與聲音（AGENTS.md：不經管線送到其他程序）。

做法 B 仍然不可行，理由：

- license 必須由 Roku 直接取得。Roku 不能送出 MSL 格式的請求（2.4 節）。
- 目錄與 manifest 的請求從 Linux 送出，用 Linux 上 Chrome 的身分。實際播放的裝置是 Roku。這等於宣稱另一個作業系統（REQ-XPL-025）。

### 5.3 在 Linux 上建置

建置與打包都可以在 Linux 上做。本研究沒有安裝任何工具。

| 步驟 | 做法 | 來源 |
|---|---|---|
| 程式 | BrightScript 與 SceneGraph 的 XML 不用編譯 | RDM |
| 打包 | 把 channel 的目錄壓成 zip | RDM |
| 安裝 | 用瀏覽器開 `http://<裝置 IP>`，或用 HTTP digest 驗證把 zip POST 到 `/plugin_install`（使用者 `rokudev`） | RDM **[不確定]** |

---

## 6. 安裝方式

**結論：Roku Channel Store 不上架。開發者模式側載可行，只能放 1 個 channel。**

### 6.1 Roku Channel Store

- 每個 channel 都要通過 Roku 的認證才能上架。商店是一般使用者安裝第三方 channel 的唯一管道（RCC）。
- 認證檢查表禁止 channel 內嵌瀏覽器或第三方的內容服務（RCC 2.2 節 **[不確定]**）。開發者協議要求開發者有內容的權利（RCC **[不確定]**）。
- 判斷：不上架。理由：本專案沒有服務的授權。

### 6.2 非認證 channel 與 beta channel

| 項目 | 內容 | 來源 |
|---|---|---|
| 非認證 channel（private channel） | 2022-02-23 起停用 | RBC |
| beta channel | 建立後 120 天自動停用。每個 channel 最多 20 個測試使用者。每個開發者最多 10 個 beta channel | RBC **[不確定]** |
| 判斷 | 只能短期測試。不適合當安裝方式 | RBC |

### 6.3 開發者模式側載

| 步驟或限制 | 內容 | 來源 |
|---|---|---|
| 開啟 | 遙控器依序按：Home 3 次、Up 2 次、Right、Left、Right、Left、Right。接受 SDK 授權條款，設定網頁伺服器的密碼，選擇「Enable installer and restart」 | RDM |
| 帳號 | 不用付費帳號 | RDM **[不確定]** |
| 數量 | 1 台裝置同時只有 1 個側載的 channel。安裝新的 channel 會取代舊的 | RDM |
| 保留 | 側載的 channel 一直保留，直到取代或刪除。關閉開發者模式時刪除 | RDM **[不確定]** |

- 不用越獄或修改韌體的方法（REQ-XPL-020）。

---

## 7. 播放進度回報、字幕、音軌

**結論：不研究細節（第 2 節停止）。** 只列出 `Video` 節點已有的欄位，給重新評估時使用。

| 功能 | `Video` 節點的欄位 | 來源 |
|---|---|---|
| 播放進度 | `position`（秒）。`notificationInterval` 設定通知的間隔，預設 0.5 秒 | RVN |
| 跳轉 | `seek` | RVN |
| 音軌 | `availableAudioTracks`、`audioTrack` | RVN |
| 字幕 | `availableSubtitleTracks`、`subtitleTrack`。`ContentNode` 的 `SubtitleTracks` 宣告字幕檔。`globalCaptionMode` 是系統的字幕設定 | RVN |

---

## 7A. 遙控器輸入（REQ-XPL-003 的 TV 段）

**結論：可行（只看技術）。** SceneGraph 元件用 `onKeyEvent(key, press)` 處理按鍵。

| 項目 | 做法 | 來源 |
|---|---|---|
| 按鍵名稱 | `up`、`down`、`left`、`right`、`OK`、`back`、`replay`、`play`、`rewind`、`fastforward`、`options`。大小寫有差別 | RKE |
| 只播放或只暫停 | `playonly`、`pause`。沒有對應的實體按鍵 | RKE |
| Home 鍵 | 由 Roku OS 處理。App 收不到 | RKE |
| 返回鍵 | `onKeyEvent` 回傳 `false` 時，事件往上層傳。最上層不處理時，channel 結束 | RKE |
| 播放中的按鍵 | `Video` 節點有焦點時，播放、快轉、倒轉由節點自己處理 | RKE **[不確定]** |

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 有條件可行（只看技術） | `Video` 節點加 `drmParams`，Widevine | 不排 |
| 2. license 要求 | 預期不可行，無限延期 | Roku 沒有瀏覽器，沒有網頁用戶端的身分。官方 channel 的身分不可以用 | 不排 |
| 3. DRM 元件 | 有條件可行（只看技術） | 內建 Widevine。側載 channel 的使用條件沒有公開資料 | 不排 |
| 4. 解析度 | 不研究 | 第 2 節停止 | 不排 |
| 5. 共用核心 | 不可行 | Roku 不能執行 Rust。重寫成 BrightScript 仍然不能送出 MSL 的 license 請求。由另一台機器代送會造成身分不符 | 不排 |
| 6. 安裝 | 側載可行，商店不上架 | 開發者模式只能放 1 個 channel。beta channel 120 天到期 | 不排 |
| 7. 進度、字幕、音軌 | 不研究細節 | 第 2 節停止。`Video` 節點有對應的欄位 | 不排 |
| 7A. 遙控器 | 可行（只看技術） | `onKeyEvent` | 不排 |
| 整體 | 預期不可行，無限延期 | 決定因素是第 2 節 | 不排 |

### 8.2 3 個最大風險

| 風險 | 結論 |
|---|---|
| 網頁用戶端的身分 | 預期不可行，無限延期。Roku 沒有瀏覽器，沒有合法的網頁用戶端身分。官方 channel 的身分不可以用。另外 `Video` 節點預期不能送出 MSL 格式的 license 請求（2.4 節） |
| DRM | 技術上可行。非官方 channel 可以在 `drmParams` 設定 Widevine 與 license 伺服器。公開資料沒有寫 DRM 要合作夥伴資格 **[不確定]**。license 請求由 Roku OS 送出，App 只能用 `licReqTemplate` 放進 JSON 或 XML 的欄位，不能加密或簽章（第 1 節） |
| 安裝 | 側載可行，有限制。開發者模式只能放 1 個 channel。非認證 channel 已停用。beta channel 120 天到期，最多 20 個使用者。商店不上架（第 6 節） |

### 8.3 任務拆分

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | pm 在 roadmap 記錄無限延期 | 現在 | 2.6 節 |
| 2 | lead 重新評估 | 2.6 節的公開證據出現 | 確認身分與 license 請求的格式 |

- 本平台無限延期。順序 2 之前不派開發任務，也不派探測任務。
- 重新評估後才拆開發任務。開發要另寫 BrightScript 版本，不能用 `TD-CORE-SPLIT`。

---

## 9. 實測項目

本平台無限延期，不排實測（決定 61～65 補充）。不請使用者準備 Roku 裝置或帳號。

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| Roku 沒有網頁用戶端的身分 | 平台不可行 | 沒有替代做法。不用官方 channel 的身分，不用其他瀏覽器的 User-Agent |
| MSL 的 license 請求 | `Video` 節點不能加密或簽章 license 請求 | 沒有替代做法。不經其他機器代送 license |
| Rust 核心不能執行 | 要另寫 BrightScript | 重寫成 BrightScript。工作量大，並且不解決上面 2 項 |
| 由另一台機器代送請求 | 身分不符 | 沒有替代做法。只有不含金鑰的控制訊息可以轉送（5.2 節），仍然不解決身分問題 |
| 商店不上架 | 只能側載 | 開發者模式側載。1 台裝置只能放 1 個 channel |

---

## 11. 查證紀錄

- 本研究的網路請求只有：Roku 開發者網站（回 403）、搜尋引擎、第三方網頁。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
