# LG webOS 原生 player 可行性研究（X0-webos）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `webos`。

webOS 和 Tizen 的結構相同：網頁 App、EME 加 MSE 加 `<video>`、核心編成 WebAssembly。本文件引用 Tizen 研究（TZ），只寫差異。判斷規則照 lead 決定 55、56、61～63，以及決定 63 補充（Tizen 與 webOS 可以用路徑 C）。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有安裝 webOS SDK、CLI 或模擬器。本文件沒有 token、cookie、API 金鑰或內容金鑰的實際值。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| TZ | 本專案的 Tizen 研究 | 分支 `X0-tizen` 的 `docs/platforms/tizen/research.md`（PR #109 PASS） |
| AND | 本專案的 Android 研究 | 分支 `X0-android` 的 `docs/platforms/android/research.md` |
| WENG | LG 文件「Web API and Web Engine」 | https://webostv.developer.lge.com/develop/specifications/web-api-and-web-engine （2026-12-14 讀取） |
| WDRM | LG 文件「Streaming Protocol and DRM」 | https://webostv.developer.lge.com/develop/specifications/streaming-protocol-drm （2026-12-14 讀取） |
| DMA | LG 文件「Developer Mode App」 | https://webostv.developer.lge.com/develop/getting-started/developer-mode-app （2026-12-14 讀取） |
| CLI | LG 文件「CLI Installation」與「CLI Developer Guide」 | https://webostv.developer.lge.com/develop/tools/cli-installation 、https://webostv.developer.lge.com/develop/tools/cli-dev-guide （2026-12-14 讀取） |
| MRC | LG 文件「Magic Remote」與「Back Button」 | https://webostv.developer.lge.com/develop/guides/magic-remote 、https://webostv.developer.lge.com/develop/guides/back-button （2026-12-14 讀取） |
| APR | LG 文件「App Approval Process」 | https://webostv.developer.lge.com/distribute/app-approval-process （搜尋引擎的摘要） |
| LFAQ | LG 文件「FAQ」（CORS） | https://webostv.developer.lge.com/faq （搜尋引擎的摘要） |
| LGB | LG 支援頁「Certain websites cannot be accessed or opened with the TV's web browser」 | https://www.lg.com/in/support/product-support/troubleshoot/help-library/cs-CT52006584-20153211059822OLT/ （搜尋引擎的摘要） |
| NWO | 電視瀏覽器播 Netflix 的問答（第三方） | https://www.lgwebos.com/topic/3692-netflix-on-webos-browser/ 、https://www.lgwebos.com/topic/3720-webos-30-browser-does-not-support-html5/ 、https://www.justanswer.co.uk/appliance/kerem-can-t-seem-netflix-ap-work-lg-tv.html （搜尋引擎的摘要） |
| DTV | Disney+ 支援裝置的第三方整理 | 同 TZ 的 DTV |
| NDK | 原生 App 的資格（第三方與 LG 論壇） | https://forum.webostv.developer.lge.com/t/cant-use-c-or-c-on-webos-tv/3419 、https://developer.youi.tv/5.1/Content/LGInstallationTopics/H1LGSetup.htm （搜尋引擎的摘要） |
| DMS | 開發者模式時效的第三方說明 | https://elis.nu/blog/2022/07/keeping-webos-developer-mode-alive-with-home-assistant/ 、https://github.com/fortysev-en/vistaar/blob/main/docs/webos-install.md （搜尋引擎的摘要） |
| CRP | 第三方專案的 CORS 與 CORP 紀錄 | https://github.com/Ravboni/race-weekend/pull/26 、https://gist.github.com/throwaway96/5648720758e354a018c95150d0bb7fb8 （搜尋引擎的摘要） |
| EMEC | 側載 App 使用 EME 的第三方紀錄 | https://github.com/ediaz23/crunchyroll-webos-stream/issues/12 、https://www.lgwebos.com/topic/8496-persistentstate-for-widevine-drm/ （搜尋引擎的摘要） |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。服務的支援範圍只取自第三方網頁，標 **[不確定]**。
- 只取得搜尋引擎摘要的來源，內容和頁面不一定相同。依這類來源寫的結論標 **[不確定]**。
- 標記 **[不確定]** 與 **[背景]** 的意思同 AND 第 0.2 節。

### 0.2 範圍

| 項目 | 範圍 | 理由 |
|---|---|---|
| 裝置 | LG 智慧電視，webOS TV 5.0（2020 年發布）以上 | 第 5 節的 WebAssembly 要 Chromium 57 以上。webOS TV 4.x 的引擎是 Chromium 53 |
| App 類型 | webOS 網頁 App（`.ipk`，`appinfo.json` 的 `type` 是 `web`） | LG 只對一般開發者提供網頁 App（NDK） |
| 不包含 | NetCast（2014 年以前的機種）、其他品牌的 webOS 電視、LG 的電子看板 | 不是本專案的目標裝置 |

版本與網頁引擎（WENG）。LG 的表寫發布年份，不是型號年份：

| 發布年份 | webOS TV | Chromium |
|---|---|---|
| 2018～2019 | 4.x | 53 |
| 2020 | 5.x | 68 |
| 2021 | 6.x | 79 |
| 2022 | 22 | 87 |
| 2023 | 23 | 94 |
| 2024 | 24 | 108 |
| 2025 | 25 | 120 |
| 2026 | 26 | 132 |

---

## 1. DRM 路徑與可用的 API

**結論：可行。** 用 plan.md 第 2 節的路徑 C：EME 加 MSE 加 `<video>`。做法同 TZ 第 1.2～1.4 節。

### 1.1 可用的 API

| API | 內容 | 來源 |
|---|---|---|
| EME | webOS TV 5.0 以上符合 W3C 2017-09-18 的 Recommendation。4.0 與 4.5 是 2015 年的 Working Draft | WDRM |
| MSE | webOS TV 5.0 以上符合 W3C 2016-11-17 的 Recommendation | WDRM |
| Widevine Modular | 5.0 到 23 是 v16。24 到 26 是 v17。webOS TV 3.5 以上支援 L1（`HW_SECURE_ALL`） | WDRM |
| PlayReady | 5.0 與 6.0 是 4.0。22 到 25 是 4.4。26 是 4.6 | WDRM |
| Widevine Classic | webOS TV 23 起不再支援 | WDRM |
| 模擬器 | 模擬器不支援 PlayReady 與 Widevine。DRM 只能在電視上測試 | WDRM |

### 1.2 和 Tizen 的差異

| 項目 | Tizen | webOS |
|---|---|---|
| 平台自己的播放器 API | AVPlay（不用） | 沒有給一般開發者的播放器 API。只用 `<video>` |
| DRM 權限 | `drmplay` 權限的等級，來源互相矛盾（TZ 第 3 節） | LG 文件沒有寫 DRM 權限或 Partner 條件（WDRM）。見第 3 節 |
| 持久的 license | TZ 沒有寫 | 第三方回報 `persistentState: 'required'` 的請求失敗（EMEC）**[不確定]**。本專案用暫時的 license session，不受影響 |

- key system 用 `com.widevine.alpha`，同 TZ 第 1.2 節。PlayReady 不研究。
- 硬界線的做法同 TZ 第 1.4 節。加密的分段直接交給 `SourceBuffer.appendBuffer()`。不用 Canvas、`captureStream()`、`MediaRecorder`、WebGL、Web Audio 讀回 `<video>` 的畫面或聲音。

---

## 2. license 伺服器對非官方 webOS 用戶端的要求

**結論：要實測，預期不可行。** webOS 只有 1 種網頁用戶端的身分：LG 電視的瀏覽器。公開資料說 Netflix 不在 webOS 瀏覽器播放。Disney+ 也不支援電視的瀏覽器。LG 電視不能安裝其他瀏覽器。實測 T1-WO 由使用者在自己的電視做（決定 61）。

本節依 REQ-XPL-001 先寫。

### 2.1 webOS 上的身分

| 身分 | 送出的 User-Agent（例） | 能不能當本專案的身分 | 來源 |
|---|---|---|---|
| 網頁 App 的執行環境（WebAppManager） | webOS TV 24：`Mozilla/5.0 (Web0S; Linux/SmartTV) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/108.0.5359.211 Safari/537.36 WebAppManager`。這是本專案的 App 實際送出的值 | 要 lead 決定（2.2 節） | WENG |
| LG 電視的瀏覽器 | LG 文件只列出網頁 App 的 User-Agent。瀏覽器的字串預期也有 `Web0S` 與 `SmartTV`，結尾沒有 `WebAppManager` | 這是 webOS 唯一的瀏覽器身分。服務要先能在這個瀏覽器播放 | **[不確定]** |
| 其他瀏覽器 | LG 電視不能安裝其他瀏覽器 | 沒有 | NWO **[不確定]** |
| 官方 App 的身分 **[背景]** | 官方 App 在 LG 電視用電視類別的 ESN 字首 | 不可以用（決定 56、REQ-XPL-025） | AND 第 2.2 節 |

- 和 TZ 的差異：LG 公開了網頁 App 的 User-Agent，結尾是 `WebAppManager`。瀏覽器的字串要在 T1-WO 記錄種類。
- 不可以的做法：User-Agent 寫電腦上的 Chrome，或拿掉 `Web0S`、`SmartTV`。這是宣稱其他作業系統與瀏覽器（REQ-XPL-025）。

### 2.2 用電視瀏覽器的身分是否在界線內

對照 REQ-XPL-025，判斷同 TZ 第 2.2 節：

| 項目 | 情況 | 判斷 |
|---|---|---|
| 作業系統 | User-Agent 寫 `Web0S`。App 也在 webOS 上執行 | 符合 |
| DRM | 瀏覽器與網頁 App 用同一個電視的 Widevine | 符合 **[不確定]** |
| 瀏覽器家族 | 網頁 App 與瀏覽器用同一個網頁引擎。執行環境自己送出 User-Agent。App 不改 User-Agent | 符合 **[不確定]**。T1-WO 可以播放時，lead 確認 |
| ESN 字首 | 只用網站在電視瀏覽器給的字首 | 只有 T1-WO 可以播放時才有字首 |

### 2.3 Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援的平台 | 電腦、iPad、Meta Quest。沒有電視 | AND 第 2.2 節 **[不確定]** |
| LG 的說明 | 電視瀏覽器對部分影片格式的支援有限。部分網站擋電視的瀏覽器。LG 要使用者改用 LG Content Store 的官方 App，例如 Netflix | LGB **[不確定]** |
| 使用者回報 | webOS 3.0 的瀏覽器登入 Netflix 網站後，按播放時出現「瀏覽器不支援 HTML5」的訊息。回覆說 Netflix 不認得 webOS 瀏覽器的識別字串 | NWO **[不確定]**。資料的機種較舊 |
| 現在的機種 | 沒有找到 webOS 5.0 以上用瀏覽器播放 Netflix 的紀錄 | **[不確定]** |

### 2.4 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 電視瀏覽器 | Disney+ 的需求說明寫：智慧電視的瀏覽器不支援 | DTV **[不確定]** |

### 2.5 裝置認證

同 TZ 第 2.5 節。license challenge 由電視的 Widevine 產生，本專案不修改（REQ-XPL-020）。**[不確定]** 服務有沒有用裝置憑證限定「只發給官方 App」。服務拒絕時，判定不可行。

### 2.6 結論與停止條件

| 服務 | 結論 | 實測 |
|---|---|---|
| Netflix | 要實測，預期不可行。LG 與使用者回報都說電視瀏覽器不能播放。沒有其他瀏覽器 | T1-WO |
| Disney+ | 要實測，預期不可行 | T1-WO（Disney+ 版） |

| T1-WO 的結果 | 處理 |
|---|---|
| 電視瀏覽器不能播放 | 本平台判定不可行。pm 依 REQ-XPL-002 在 roadmap 記錄。沒有替代身分 |
| 電視瀏覽器可以播放 | lead 依 2.2 節確認身分。允許時，照第 8 節拆任務 |

- 第 1、3～7 節照 issue #112 的要求寫完。理由：issue 要求 3 個最大風險都有結論。T1-WO 證實不可行時，這些節不再使用。

---

## 3. DRM 元件的取得方式與授權

**結論：有條件可行。** Widevine 內建在電視，網頁 App 經 EME 使用，不另外取得。LG 文件沒有寫 Partner 條件。條件是開發者模式安裝的 App 可以用 EME 播放 Widevine，要實測（T2-WO）。

| 項目 | 內容 | 來源 |
|---|---|---|
| 取得方式 | 電視內建 Widevine 與 PlayReady。App 不帶 CDM | WDRM |
| 權限 | LG 的 DRM 文件沒有寫權限、Partner 資格或核准 | WDRM |
| 側載 App 的紀錄 | 第三方 App 在 webOS 3.5 用開發者模式安裝。Widevine 與 PlayReady 的 `requestMediaKeySystemAccess` 與 `createMediaKeys` 都成功 | EMEC **[不確定]** |
| 原生 App | LG 的原生開發套件（NDK）只給 LG 核准的合作夥伴。LG 回覆一般開發者不能用 C 或 C++ | NDK **[不確定]** |

- 判斷：本專案只用網頁 App 加 EME，不需要 NDK。
- 社群有非官方的原生工具鏈。本專案不用。理由：沒有公開的原生 DRM API，並且部分機種要繞過載入原生程式的限制，這違反 REQ-XPL-020。
- 本專案不修改 Widevine，不 root 電視（REQ-XPL-020）。
- 安全等級：WDRM 寫 webOS TV 3.5 以上支援 L1。**[不確定]** 各機種的實際等級。T2-WO 記錄。

---

## 4. 最高解析度與條件

**結論：要實測。** 解析度由服務依身分決定，本專案照單全收。同 TZ 第 4 節。

| 項目 | 內容 | 來源 |
|---|---|---|
| 第三方紀錄 | 側載 App 在 webOS 3.5 播放時，解析度停在 640×360。原因是分段的下載方式，不是 DRM | EMEC **[不確定]** |
| HDCP | LG 文件沒有寫 App 可以查詢的方法 | **[不確定]** |
| 宣告的編碼 | manifest 請求的 profiles 只用電視瀏覽器在 T1-WO 請求的清單（REQ-XPL-025） | 決定 56 |

---

## 5. 共用核心的接法與建置工具

**結論：有條件可行。** 共用核心編成 WebAssembly，用 `wasm-bindgen` 接到 JavaScript，網路改用 `fetch`。接法同 TZ 第 5.1～5.2 節。建置與打包都可以在 Linux 上做。和 TZ 的差異是跨網域請求的限制（5.2 節）。

### 5.1 和 Tizen 的差異

| 項目 | Tizen | webOS |
|---|---|---|
| 最低版本 | Tizen 5.0（M63） | webOS TV 5.0（Chromium 68） |
| 打包格式 | `.wgt` | `.ipk` |
| 憑證 | Tizen 7.0 以上要 Samsung 憑證與 DUID | 不用憑證。開發者模式用 SSH 金鑰（第 6 節） |
| 跨網域設定 | `config.xml` 的 `<access origin>` | 沒有公開的設定。見 5.2 節 |

### 5.2 跨網域請求

App 從 `file://` 執行，請求的 `Origin` 是 `null`。所以每個請求都是跨網域請求（CRP）。

| 來源 | 內容 |
|---|---|
| LFAQ | LG 說 webOS TV 照 CORS 標準。只能由伺服器設定 `Access-Control-Allow-Origin` **[不確定]** |
| CRP（第三方 PR） | webOS 的網頁 App 已經關閉 CORS 檢查。webOS 6 與 webOS 22 仍檢查 `Cross-Origin-Resource-Policy`。伺服器回 `same-origin` 時，App 讀不到回應 **[不確定]** |
| CRP（第三方筆記） | `appinfo.json` 有未公開的 `useCORSWhitelist`。白名單檔要有對應的 `.sig` 簽章檔，第三方預期不能使用 **[不確定]** |

- 判斷：服務的 API 回 `Cross-Origin-Resource-Policy: same-origin` 時，App 不能讀取回應。本專案不用代理改寫回應標頭。理由：這等於改寫服務的回應，並且代理是另一個程序。
- 這是 webOS 的高風險項目。X1 的探測任務先確認。2 種結果的處理寫在第 10 節。

### 5.3 在 Linux 上建置與打包

| 步驟 | 指令 | 來源 |
|---|---|---|
| 核心 | `cargo build --target wasm32-unknown-unknown`，再執行 `wasm-bindgen` | 同 TZ 第 5.3 節 |
| 安裝 CLI | `npm install -g @webos-tools/cli`。LG 建議 Node.js 14.15.1～16.20.2 | CLI |
| 打包 | `ares-package <App 目錄>`，輸出 `<App id>_<版本>_all.ipk` | CLI |
| 加入電視 | `ares-setup-device`（SSH，連接埠 9922，使用者 `prisoner`） | CLI、DMA |
| 取得金鑰 | `ares-novacom --device <名稱> --getkey`，輸入電視上的 6 個字元 passphrase | DMA |
| 安裝 | `ares-install --device <名稱> <檔案>.ipk` | CLI |
| 執行 | `ares-launch --device <名稱> <App id>` | CLI |
| 除錯 | `ares-inspect --device <名稱> --app <App id> --open` | CLI |

- LG 支援的 Linux 是 Ubuntu 20.04 以上（64 位元）。**[不確定]** 其他發行版。CLI 是 npm 套件，預期可以用。
- 本研究沒有安裝 CLI。

---

## 6. 安裝方式

**結論：LG Content Store 不上架。開發者模式安裝可行，有效期要定期延長。**

### 6.1 LG Content Store（LG Seller Lounge）

- 上架經 LG Seller Lounge 送審。LG 做 3 種測試：App 資訊、功能、內容（APR）。
- 第三方說送審要提供測試帳號、串流測試網址、內容權利的確認（APR 的搜尋結果）**[不確定]**。
- 判斷：不上架。理由：本專案沒有服務的授權。本專案不可以把服務的帳號交給第三方（同 TZ 第 6.1 節）。

### 6.2 開發者模式安裝

| 步驟或限制 | 內容 | 來源 |
|---|---|---|
| 帳號 | 要 LG Developer 網站的帳號（免費） | DMA |
| 安裝 Developer Mode App | 在電視的 LG Apps 搜尋「Developer Mode」並安裝 | DMA |
| 開啟 | 執行 Developer Mode App，登入，開啟 Dev Mode Status。電視重新開機 | DMA |
| 有效期 | LG 文件只寫「有時間限制」，畫面的 Remain Session 顯示剩下的時間。第三方說 1 次約 50 小時，也有說最多 1000 小時 | DMA、DMS **[不確定]** |
| 到期 | 時間用完後電視重新開機，開發者模式關閉，開發者模式安裝的 App 全部移除 | DMA |
| 延長 | 電視連上網路，在 Developer Mode App 按 EXTEND。完全到期後不能延長 | DMA |
| 其他關閉條件 | 沒有網路連線時重新開機 10 次 | DMA |
| 裝置數量 | LG 文件沒有寫 | **[不確定]** |

- 和 TZ 的差異：Samsung 的開發者模式不會到期。webOS 要定期延長，否則 App 移除。
- 延長的方法只用 Developer Mode App 的 EXTEND。第三方另有用 `ares-launch` 帶參數延長的方法 **[不確定]**，要 lead 確認後才用。
- 不用 root 工具保持開發者模式。理由：root 要利用韌體漏洞，違反 REQ-XPL-020。
- 建議：開發與 qa 用開發者模式加 `ares-install`。每次測試前確認 Remain Session 大於 24 小時。

---

## 7. 播放進度回報、字幕、音軌

**結論：可行。** 同 TZ 第 7 節：`<video>` 的 `currentTime` 與事件、HTML 元素疊加字幕、換音軌時改下載另一個音軌的分段。webOS 沒有 AVPlay 這類 API，所以沒有 TZ 的 **[背景]** 項目。

- **[不確定]** 各版本網頁引擎的 MSE 換音軌與跳轉的行為。X1 的探測任務確認。

---

## 7A. 遙控器輸入（REQ-XPL-003 的 TV 段）

**結論：可行。** 用標準的 `keydown` 事件。webOS 的 Magic Remote 另有指標模式。

| 項目 | 做法 | 來源 |
|---|---|---|
| 方向鍵、OK 鍵 | key code 37～40 與 13 | MRC |
| 返回鍵 | key code 461。`appinfo.json` 設 `disableBackHistoryAPI: true` 後，App 自己處理 | MRC |
| 返回鍵在最上層 | 呼叫 `window.close()` 結束 App，或 `webOS.platformBack()`（webOS TV 6.0 以上顯示結束確認畫面） | MRC |
| 媒體鍵 | 播放 415、暫停 19、停止 413、快轉 417、倒轉 412。只有一般遙控器有，Magic Remote 沒有 | MRC |
| Magic Remote 的指標 | 指標模式送出標準的滑鼠事件。`cursorStateChange` 事件告知指標顯示或隱藏。焦點的 UI 要同時支援方向鍵與指標 | MRC |
| 焦點移動 | 所有功能都能只用方向鍵與 OK 鍵操作，同 TZ 第 7A 節 | TZ |
| 文字輸入 | `<input>` 加電視的螢幕鍵盤 | 網頁標準 |

- 和 TZ 的差異：媒體鍵不用註冊。要處理指標模式。Magic Remote 沒有媒體鍵，播放控制要有畫面上的按鈕。

---

## 8. 結論與建議的任務拆分

### 8.1 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. DRM 路徑與 API | 可行 | EME 加 MSE 加 `<video>`，key system `com.widevine.alpha` | X1 探測 |
| 2. license 要求 | 要實測，預期不可行 | 唯一的身分是電視瀏覽器。LG 與使用者回報都說 Netflix 不能在瀏覽器播放。沒有其他瀏覽器 | T1-WO |
| 3. DRM 元件 | 有條件可行 | 內建 Widevine。LG 文件沒有寫 Partner 條件。第三方紀錄顯示側載 App 可以使用 EME | T2-WO |
| 4. 解析度 | 要實測 | 服務決定 | T1-WO、T2-WO |
| 5. 共用核心 | 有條件可行 | WebAssembly 加 `wasm-bindgen`，webOS TV 5.0 以上。`Origin: null` 與 CORP 是高風險。Linux 可以建置與打包 | X1 建置、T2-WO |
| 6. 安裝 | 開發者模式可行，商店不上架 | 開發者模式要定期按 EXTEND，到期時 App 移除 | 無 |
| 7. 進度、字幕、音軌 | 可行 | 網頁標準 API | X1 探測 |
| 7A. 遙控器 | 可行 | `keydown`，返回鍵 461，另外支援指標模式 | X1 UI |
| 整體 | 要實測，預期不可行 | 技術上有條件可行。決定因素是第 2 節 | T1-WO |

### 8.2 3 個最大風險

| 風險 | 結論 |
|---|---|
| 網頁用戶端的身分 | 要實測，預期不可行。T1-WO 不能播放時，沒有其他合法身分，平台不可行（2.6 節） |
| 非官方 App 的安裝 | 可行，有限制。開發者模式要 LG Developer 帳號。有效期要定期延長，到期時 App 移除。裝置數量的上限沒有公開。商店不上架（第 6 節） |
| DRM 元件 | 有條件可行。LG 文件沒有寫 DRM 的 Partner 條件。第三方紀錄顯示側載 App 可以建立 Widevine 的 MediaKeys。T2-WO 確認（第 3 節） |

### 8.3 任務拆分

| 順序 | 任務 | 條件 | 內容 |
|---|---|---|---|
| 1 | T1-WO（使用者在自己的電視做） | webOS TV 5.0 以上的電視。Netflix 租約 | 第 9 節 |
| 2 | 依 T1-WO 結果 | | 依 2.6 節的表處理。不可行時，pm 在 roadmap 記錄，研究停止 |
| 3 | lead 確認身分 | 1 可以播放 | 2.2 節 |
| 4 | `X1-webos-probe` | 3 允許 | 最小的網頁 App：用 EME 加 MSE 播放公開的 Widevine 測試串流，不用服務。記錄 T2-WO（安全等級、`Origin: null` 的 `fetch` 結果） |
| 5 | `TD-CORE-SPLIT` 的 WebAssembly 目標 | 4 | 和 Tizen 共用。Tizen 先做時，webOS 直接使用 |
| 6 | `X1-webos-build` | 5 | `wasm-bindgen` 加 webOS 網頁 App 的骨架、`ares-package`、`ares-install` |
| 7 | `X1-webos-play` | 6 | MSL、license、MSE 播放、進度回報、字幕、音軌。和 Tizen 共用 JavaScript 的播放層 |
| 8 | `X1-webos-ui` | 7 | 目錄、遙控器輸入、指標模式 |

- Tizen 與 webOS 的 JavaScript 播放層可以共用 1 份。平台專用的部分只有打包、按鍵、結束 App。

---

## 9. 要實測的項目與使用者要準備的條件

### 9.1 使用者要準備的裝置與帳號

| 項目 | 條件 | 用在 |
|---|---|---|
| LG 智慧電視 1 台 | webOS TV 5.0（2020 年發布）以上。沒有 root | T1-WO、T2-WO |
| Linux 開發機 | 和電視在同一個區域網路。安裝 Node.js 與 `@webos-tools/cli` | T2-WO |
| LG Developer 帳號 | 免費。登入 Developer Mode App 用 | T2-WO |
| LG 帳號 | 在電視的 LG Apps 安裝 Developer Mode App 用。**[不確定]** 是否可以和 LG Developer 帳號共用 | T2-WO |
| Developer Mode App | 從電視的 LG Apps 安裝。開啟 Dev Mode Status。每次測試前確認 Remain Session | T2-WO |
| Netflix 帳號 | 現有的帳號。由 lead 發租約 | T1-WO |
| Disney+ 帳號 | D1 之後 | T1-WO（Disney+ 版） |

確認 webOS 版本：在電視的「設定 > 支援 > 電視資訊」看 webOS TV 版本。**[不確定]** 選單名稱依年份不同。

### 9.2 實測項目

| 編號 | 前提 | 要確認什麼 | 步驟 | 預期結果與停止條件 |
|---|---|---|---|---|
| T1-WO | webOS TV 5.0 以上的電視。Netflix 租約 | Netflix 網頁版能不能在電視瀏覽器播放 | 1. 經 coordinator 向 lead 申請租約。2. 在電視開啟瀏覽器。3. 確認 User-Agent 設定保持預設。4. 開啟 Netflix 網站並登入。5. 選 1 部電影，按播放，等 30 秒。6. 記下畫面：播放、要求安裝 App、錯誤碼，或不能開啟網站。7. 關閉分頁，歸還租約，確認 license 已釋放 | 預期要求安裝 App 或不能播放。出現這個結果時停止，不再測試其他設定。可以播放時，只記畫面結果與 User-Agent 的種類。記錄 ESN 字首與 profiles 的方法由 lead 另外決定。不記錄 cookie 與 token |
| T1-WO（Disney+ 版） | Disney+ 租約 | Disney+ 網頁版能不能在電視瀏覽器播放 | 步驟同 T1-WO 的 1～7 | 預期不能播放 |
| T2-WO | `X1-webos-probe`，不需要服務的帳號 | Widevine 的安全等級、側載 App 能不能用 EME、`Origin: null` 的 `fetch` 結果 | 1. 開啟開發者模式，確認 Remain Session 大於 24 小時。2. `ares-setup-device` 加入電視，`ares-novacom --getkey` 取得金鑰。3. `ares-install` 安裝探測 App。4. 播放公開的 Widevine 測試串流 60 秒。5. 用 `fetch` 讀 1 個回 `Cross-Origin-Resource-Policy: same-origin` 的公開測試網址。6. 用 `ares-inspect` 記錄 log | log 有安全等級。測試串流在 60 秒內出現畫面。不能播放時，記下錯誤，依第 3 節判斷。`fetch` 的結果依第 10 節處理 |

- T1-WO 由使用者在自己的電視做（決定 61）。只記畫面結果與身分的種類，不記 ESN、cookie、token 的值。
- T1-WO 不能播放時，不做 T2-WO。

---

## 10. 不可行或風險高的項目與替代做法

| 項目 | 風險 | 替代做法 |
|---|---|---|
| 服務不在電視瀏覽器播放 | 沒有網頁用戶端的身分，平台不可行 | 沒有替代做法。電視不能安裝其他瀏覽器。不用官方 App 的電視 ESN 字首，不用電腦版的 User-Agent |
| 網頁 App 的身分不在界線內 | lead 判定 `WebAppManager` 的 User-Agent 不算電視瀏覽器 | 沒有替代做法。平台判定不可行 |
| 側載 App 不能用 EME | Widevine 要 Partner 資格 | 沒有替代做法。本專案不申請 Partner 資格，平台判定不可行 |
| 服務的 API 回 CORP `same-origin` | App 讀不到回應 | 沒有替代做法。不用代理改寫服務的回應標頭，不用未公開的白名單 |
| 開發者模式到期 | App 移除，要重新安裝 | 每次測試前按 EXTEND。安裝說明寫重新安裝的步驟。不 root |
| 舊機種的網頁引擎 | webOS TV 4.x 是 Chromium 53，不支援 WebAssembly | 不支援 webOS TV 4.x 以下 |
| 只有 L3 的機種 | 解析度低 | 不處理。照服務給的規格播放 |

---

## 11. 查證紀錄

- 本研究的網路請求只有：LG 開發者文件、LG 支援頁、GitHub、搜尋引擎、第三方網頁。
- 沒有請求以下網域：Netflix 與 Disney+ 的網站、說明中心、API。
- 用 REQ-XPL-005 驗收條件的 `rg` 指令搜尋本文件，結果是 0 筆。
