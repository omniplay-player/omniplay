# YouTube 免費帳號研究（R-youtube-free）

本文件回答 issue #130 的問題。範圍來自 lead 決定 71（`handoff/KICKOFF-lead.md`）。需求是 `docs/requirements/multi-service.md` 的 REQ-YT-030，參考 REQ-YT-020～024。

前一份研究是 `docs/youtube/research.md`（R-youtube，以下簡稱「前研究」）。本文件只寫免費帳號的新內容。和前研究相同的內容只引用節號，不重寫。

- 第 1 節：引擎與身分。
- 第 2 節：BotGuard 與 PO token。
- 第 3 節：程序與記憶體。
- 第 4 節：廣告。
- 第 5 節：字幕。
- 第 6 節：結論表與免費帳號的判定。
- 第 7 節：要 lead 決定的事項（L 編號）。
- 第 8 節：要使用者帳號實測的項目（T 編號）。
- 第 9 節：查證紀錄。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到 YouTube 或 Google 的服務。沒有登入，沒有播放，沒有下載影片。沒有安裝引擎或 yt-dlp。本文件沒有 cookie、token、API 金鑰或內容金鑰的實際值。

例外：本機已經裝有 WebKitGTK 2.54.4（`webkit2gtk-4.1`，系統套件）。本研究用它在無頭顯示上開 1 個空白頁，讀出實際的 User-Agent 與記憶體。這個頁面沒有任何網路請求（3.2 節）。

每一項分成 4 段：結論、怎麼查、查到什麼、不確定的部分。格式照 `docs/multiservice/research-template.md`。

## 0. 來源與標記

### 0.1 來源

前研究 0.1 節的來源沿用相同的代號與 commit：YD（yt-dlp `66f1f42`）、YDW（yt-dlp wiki `ee29d16`）、BG（BgUtils `f842f8a`）、GV（googlevideo `407a418`）、YJ（YouTube.js `0868d70`）。本文件新增的來源：

| 代號 | 來源 | 版本 | 授權 |
|---|---|---|---|
| FT | FreeTube（Electron 桌面用戶端），https://github.com/FreeTubeApp/FreeTube | commit `cab2dd482ae41c805ac4772b300f483910ee1f66`（2026-12-14） | AGPL-3.0-or-later |
| NPA | NewPipe Android App，https://github.com/TeamNewPipe/NewPipe | commit `710fd8d4830e45efeee6de79cb829e554b9028b9`（2026-12-13） | GPL-3.0 |
| WPC | yt-dlp-getpot-wpc（在 Chrome 開 YouTube 產生 PO token），https://github.com/coletdjnz/yt-dlp-getpot-wpc | commit `c75bca75ae94b07908ce62303eafeeb45bcbcec1`（2026-08-08） | MIT |
| BGP | bgutil-ytdlp-pot-provider，https://github.com/Brainicism/bgutil-ytdlp-pot-provider | commit `26475e9d3665b972c4aeb83b4dbaafcf64b88438`（2026-10-07） | GPL-3.0 |
| YDS | yt-dlp 的 SABR 開發分支（還沒進 yt-dlp 主線），https://github.com/coletdjnz/yt-dlp-dev 分支 `feat/youtube/sabr` | commit `886098f1a983c3224469f9a56cfb92d7cb4fab99`（2026-12-13） | Unlicense（同 yt-dlp） |
| BJS | 網頁播放器 `base.js` 的副本，取自 NewPipeExtractor（前研究的 NP，commit `b1a9c830`）的測試資料 `extractor/src/test/resources/mocks/v1/org/schabi/newpipe/extractor/services/youtube/youtubejavascriptextractor/playercode/generated_mock_1.json` 的 `responseBody` | 播放器版本 `c271e571`，取得日期不明 | 服務的程式 |
| WK | WebKit 原始碼，https://github.com/WebKit/WebKit | tag `webkitgtk-2.54.4`（commit `9b6e0c31940db29942cba5889f6ec84a1b3360cc`） | LGPL-2.1、BSD |
| CEFRS | cef-rs（CEF 的 Rust 綁定），https://github.com/tauri-apps/cef-rs | commit `6c4b3df07387a600a2dc77e0a8cf2f4c87cdcb46`（2026-12-12） | Apache-2.0 OR MIT |
| CRATES | crates.io 的套件資料（`cargo info`，2026-12-15） | 各節列出 | 各節列出 |
| PKG | Arch Linux 套件資料（`pacman -Si`、`pacman -Qi`）與 Repology API（https://repology.org/api/v1/project/webkitgtk） | 2026-12-15 | 不適用 |
| LOCAL | 本機實測（3.2 節）：WebKitGTK 2.54.4，Python GObject 3.58.1，`tools/headless.sh` 的 X11 無頭顯示 | 2026-12-15 | 不適用 |
| 第三方 | 搜尋引擎結果的摘要（各節列出網址） | 各節列出 | 不適用 |

路徑簡寫：

| 簡寫 | 完整路徑 |
|---|---|
| `yt/` | YD 的 `yt_dlp/extractor/youtube/` |
| `pot/` | YD 的 `yt_dlp/extractor/youtube/pot/` |
| `ftm/` | FT 的 `src/main/` |
| `npt/` | NPA 的 `app/src/main/java/org/schabi/newpipe/util/potoken/` |
| `wkg/` | WK 的 `Source/WebCore/platform/glib/` |

FT 與 NPA 是 GPL 類授權。本專案只參考它們的做法，不複製程式碼。BG 是 MIT 授權。

BJS 是混淆過的程式，本研究只用 `rg` 找欄位名稱。引用寫 `BJS:<行號>`，行號是從 JSON 取出後的檔案行號。本研究沒有從 YouTube 下載 `base.js`。

### 0.2 參考實作的做法與本專案的界線

決定 71 的界線：身分只用實際引擎的實際 User-Agent 與 Linux。BotGuard 只在實際引擎內不修改地執行。廣告不跳過、不封鎖、不縮短。不偽造或重放別人的 token。

| 參考實作 | 執行 BotGuard 的環境 | 和界線的差異 | 本文件的處理 |
|---|---|---|---|
| FT | Electron 內建的 Chromium，離屏 `WebContentsView`（`ftm/poTokenGenerator.js:166-177`） | 改寫回應的 CORS header（`:117-128`）。用 DevTools 指令覆寫螢幕大小（`:195-208`） | 引擎做法可以參考。本機頁面、2 項改寫 **[記錄，不採用]** |
| NPA | Android 的 WebView（`npt/PoTokenWebView.kt`） | User-Agent 寫 Windows 上的 Chrome（`:371-372`） | **[記錄，不採用]**。宣稱其他作業系統 |
| WPC | 實際的 Chrome，開 `https://www.youtube.com`（`getpot_wpc.py:100`） | 呼叫網頁混淆過的內部物件（`:30`）。User-Agent 是 Chrome 本身的值 | 做法可以參考（2.1 節） |
| BGP | Node.js 加 JSDOM（`server/src/session_manager.ts:206`） | 模擬瀏覽器環境 | **[記錄，不採用]** |
| GV 範例 | JSDOM 加空的 canvas 函式（前研究 1.2 節） | 回報不實的環境資料 | **[記錄，不採用]** |

### 0.3 標記

- **[不確定]**：原始碼或文件沒有直接證明。第 8 節有對應的實測項目。
- **[記錄，不採用]**：參考實作的做法違反硬界線。本文件只記錄事實，不列成給 lead 的選項。

---

## 1. 引擎與身分

**結論：要實測。WebKitGTK 與 CEF 都能用實際的 User-Agent 宣告 Linux。** WebKitGTK 的實際 User-Agent 是 Linux 上的 Safari 字串。YouTube 對這個字串給 SABR 還是 HLS，沒有公開資料（T1）。CEF 的實際 User-Agent 是 Linux 上的 Chrome 字串，預期只拿到 SABR（前研究 1.1 節）。建議用 WebKitGTK，理由見 1.1 節的比較表，由 lead 決定（L1）。

### 1.1 引擎比較

怎麼查：用 `cargo info` 讀綁定套件的版本與授權。用 `pacman` 與 Repology API 讀發行版的套件。讀 CEFRS 的 README。用搜尋引擎查 CEF 的檔案大小。

查到什麼：

| 項目 | WebKitGTK | CEF（Chromium） |
|---|---|---|
| 引擎版本 | 2.54.4（Arch `webkitgtk-6.0` 與本機 `webkit2gtk-4.1`，PKG） | CEF 158.0.7（`cef` 套件的版本字尾，CRATES）。CEF 的主版本號和 Chromium 相同 |
| Rust 綁定 | `webkit6` 0.6.1，MIT，WebKitGTK 6.0 的 API（GTK 4）。`webkit2gtk` 3.1.0，MIT，WebKitGTK 4.1 的 API（GTK 3）（CRATES） | `cef` 158.1.1+158.0.7，Apache-2.0 OR MIT（CRATES） |
| 引擎授權 | LGPL-2.1 為主，另有 BSD、MIT 等（PKG 的 `Licenses` 欄） | CEF 是 BSD-3-Clause。Chromium 含多種授權 **[不確定]**：沒有讀 CEF 的授權檔 |
| 套件大小 | `webkitgtk-6.0`：下載 37.88 MiB，安裝 134.53 MiB。另依賴 GTK 4 與 GStreamer（PKG） | 官方 Linux 版的 `libcef.so` 沒有去除除錯符號，超過 1 GB。去除後約 150～200 MB（第三方：https://www.magpcss.org/ceforum/viewtopic.php?f=6&t=19631） |
| 發行版 | Arch、Debian 13 與 14、Ubuntu 24.04 與 26.04、Fedora 43 與 44、openSUSE Tumbleweed、Nix 都有（PKG 的 Repology） | Arch 官方套件庫沒有（`pacman -Si cef` 找不到）。CEFRS 在建置時下載 CEF 的預建檔（`sys/build.rs:18-37`），或用 Nix 的 `cef-binary`（README `:16`） |
| 本機 | 已經裝有 `webkit2gtk-4.1` 2.54.4（PKG） | 沒有 |
| 額外的程序 | `WebKitWebProcess`、`WebKitNetworkProcess`、`WebKitGPUProcess`（`pacman -Ql webkit2gtk-4.1`） | Chromium 的 renderer、GPU、network 等程序 |
| 沙箱 | 用 `bubblewrap` 與 `libseccomp`（PKG 的 `Depends On`） | Chromium 的沙箱（`cef` 預設 feature 有 `sandbox`，CRATES） |
| 無畫面模式 | WPE WebKit（`wpewebkit` 2.54.4，安裝 144.82 MiB，PKG）不需要 GTK。Rust 綁定沒有查 **[不確定]** | CEF 有離屏繪製（off-screen rendering）。沒有讀 CEFRS 的範例確認 **[不確定]** |

選 WebKitGTK 的理由：

1. 各主要發行版都有套件，本專案不用帶 1 GB 等級的檔案。
2. 本機已經有。
3. Rust 綁定由 gtk-rs 維護，和 GTK 版本對應。

選 CEF 的理由：

1. 身分是 Chrome，和本專案現有的 Netflix 身分（`src/msl.rs:18`）同一個瀏覽器家族。
2. FT 用同類的引擎（Electron 的 Chromium）產生 PO token，已經在使用中（2.1 節）。

### 1.2 實際的 User-Agent

怎麼查：讀 WK 的 User-Agent 程式。在本機用 WebKitGTK 的 `WebKitSettings` 讀出 User-Agent（LOCAL）。讀 WK 的網站相容清單（quirk）。

查到什麼：

| 引擎 | 實際的 User-Agent | 來源 |
|---|---|---|
| WebKitGTK 2.54.4 | `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/60.5 Safari/605.1.15` | LOCAL（`WebKit2.Settings().get_user_agent()`）。組字串的程式：`wkg/UserAgentGLib.cpp:79-123` |
| CEF 158 | Linux 上 Chrome 的字串，格式是 `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/<主版本>.0.0.0 Safari/537.36`。**[不確定]**：本機沒有 CEF，沒有讀出實際值 | 設定欄位 `user_agent`、`user_agent_product`（CEFRS `cef/src/bindings/x86_64_unknown_linux_gnu.rs:971-972`） |

WebKitGTK 的字串怎麼來：

- 作業系統：非 macOS 時寫 `X11`，加上 `uname` 的系統名稱與機器類型（`wkg/UserAgentGLib.cpp:50-70`）。
- 瀏覽器家族：寫 `Version/60.5` 與 `Safari/605.1.15`。`Version/60.5` 是固定值，比真的 Safari 高。原因是有些網站拒絕較舊的 Safari 版本（`:108-116`）。
- 應用程式可以在最後加上名稱與版本（`webkit_settings_set_user_agent_with_application_details`）。LOCAL 實測：加上之後只在字串最後多 `omniplay/0.4`，前段不變。

網站相容清單（quirk）：

- WebKitGTK 對部分網站自動改用其他 User-Agent，例如宣稱 Chrome、Firefox 或 macOS（`wkg/UserAgentQuirks.cpp:43-182`）。
- 清單中和 Google 有關的只有 `docs.google.com`（改成 Chrome，`:62`）與 `accounts.google.com`、`drive.google.com`（拿掉應用程式名稱，`:199-210`）。
- 清單沒有 `youtube.com`、`googlevideo.com`、`www.google.com`、`jnn-pa.googleapis.com`。所以 BotGuard 的流程用標準的 User-Agent。
- `accounts.google.com` 只拿掉應用程式名稱，仍是 Linux 上的 Safari 字串。在引擎內登入時，User-Agent 仍是實際值。

「這個身分」的範圍：

- 引擎送出的請求：網頁、BotGuard 的程式、`GenerateIT`。User-Agent 是 1.2 節的實際值。
- 播放器送出的請求：innertube 的 `player`、`next`、SABR 或 HLS、字幕。要用同一個 User-Agent，innertube 的 `context.client` 也要用引擎那一頁的值（`clientName`、`clientVersion`、`browserName`、`osName`）。做法：引擎載入 YouTube 網頁後，讀網頁的 `ytcfg` 中的 `INNERTUBE_CONTEXT`，交給播放器。這只傳設定值，不傳影音內容。
- 混用的風險：播放器目前用 `ureq` 2（`Cargo.toml:33`）。它的 TLS 與 HTTP 特徵和 WebKitGTK 的網路程序（libsoup 3，PKG 的 `Depends On`）不同。服務是否比對這些特徵，沒有公開資料（T2）。**[不確定]**

### 1.3 這個身分拿到的格式與用戶端名稱

怎麼查：讀 YD 的用戶端定義與格式的註解。讀 YDW 的 PO token 表。

查到什麼：

| 項目 | 事實 | 來源 |
|---|---|---|
| 用戶端名稱 | 網頁用戶端是 `WEB`（編號 1）。YD 的 `web_safari` 也是 `WEB`，只換 User-Agent | YD `yt/_base.py:98-122` |
| Safari 的 User-Agent | 回應有合併影音的 HLS 格式（144p～1080p） | YD `yt/_base.py:109` 的註解 |
| 2026-07 之後 | HLS 只回給部分登入或「受信任」的 session | YD `yt/_base.py:110` 的註解 |
| HLS 的 PO token | `WEB` 的 HLS 格式不一定要 GVS 的 PO token（`required=False`） | YD `yt/_base.py:86-89`，YDW `PO Token Guide.md:49` |
| Chrome 的 User-Agent | `WEB` 只有 SABR 格式 | 前研究 1.1 節，YDW `PO Token Guide.md:48` |
| 2026-07 之後的 SABR 以外格式 | 觀察到間歇、選擇性地要求 PO token | YD `yt/_base.py:229` 的註解 |

- YD 的 `web_safari` 宣稱 macOS（`yt/_base.py:116`）。本專案不用這個字串（前研究 0.2 節）。
- WebKitGTK 的字串有 `Safari/605.1.15`，但作業系統是 `X11; Linux x86_64`。YouTube 判斷 HLS 時看瀏覽器家族、作業系統，還是兩者都看，沒有公開資料。**[不確定]**（T1）
- 決定 56 不允許「為了不同的待遇改宣告身分」。用 WebKitGTK 的實際字串不是改宣告。HLS 不是選引擎的理由。選定引擎後拿到的格式，只是這個身分的結果（L1）。
- 搜尋結果：GNOME Web（Epiphany，用 WebKitGTK）在 Web 45 可以播 YouTube，到 4K（第三方：https://www.howtogeek.com/904142/i-replaced-chrome-with-gnome-web-heres-how-it-went/）。Epiphany 46.2 加 WebKitGTK 2.44.2 有部分影片顯示「Your browser can't play this video」（第三方：https://gitlab.gnome.org/GNOME/epiphany/-/work_items/2397，只讀到搜尋摘要）。這兩則都沒有寫格式種類。**[不確定]**

不確定的部分：

- WebKitGTK 實際的 User-Agent 在 `player` 回應中拿到 SABR、HLS 或兩者（T1）。**[不確定]**
- 播放器的 TLS 與 HTTP 特徵和引擎不同時，服務的反應（T2）。**[不確定]**
- CEF 的實際 User-Agent 字串（只能在裝了 CEF 之後讀出）。**[不確定]**

---

## 2. BotGuard 與 PO token

**結論：要實測。用實際的瀏覽器引擎不修改地執行 BotGuard，有 3 個開源實作在使用中，但都不是 WebKitGTK。** FT 用 Electron 的 Chromium，NPA 用 Android WebView，WPC 用 Chrome。它們另外做的改寫（CORS、螢幕大小、User-Agent）本專案不採用。WebKitGTK 上是否通過，要實測（T3）。

### 2.1 在引擎內不修改地執行，是否通過

怎麼查：讀 FT、NPA、WPC、BGP 的 PO token 程式。讀 BG 的說明。

查到什麼：

參考實作有 3 種執行方式。本專案只考慮 A、B：

| 方式 | 參考實作 | 頁面 | 本專案可不可以用 |
|---|---|---|---|
| A：開 YouTube 網頁，用網頁自己的 PO token 程式 | WPC：用 nodriver 開 Chrome，載入 `https://www.youtube.com`，清除 cookie（`getpot_wpc.py:88-101`）。呼叫網頁內部的 `WebPoClient` 的 `mws` 函式，參數是內容綁定（`:52-85`） | 實際的 YouTube 網頁 | 可以。限制：物件路徑是混淆過的名稱，而且要某個實驗旗標開啟（`:28-41`）。服務改版就失效 |
| B：開 YouTube 網頁，在網頁內執行 BG 的流程 | 沒有找到這種實作。流程和 FT 的腳本相同（`src/botGuardScript.js:15-101`） | 實際的 YouTube 網頁 | 可以。本專案加的腳本只呼叫 BotGuard 的公開入口，不改環境 |
| C：載入本機的空白頁，把來源網址設成 YouTube | FT：`data:` 網址加 `baseURLForDataURL: 'https://www.youtube.com/'`（`ftm/poTokenGenerator.js:191-193`）。NPA：`loadDataWithBaseURL("https://www.youtube.com", ...)`（`npt/PoTokenWebView.kt:87-96`） | 本機的空白頁 | **[記錄，不採用]**。BotGuard 與 `GenerateIT` 看到的 `location`、`origin`、`Referer` 不是實際值，和 JSDOM 同類 |

- 方式 A、B 的頁面是服務給的實際網頁，所以引擎與環境資料都是實際值。
- 方式 C 另外要改寫 CORS header 才能下載直譯器（FT，下表）。這一項也不採用。

BotGuard 流程（方式 B。步驟取自 FT 的 `src/botGuardScript.js`，FT 本身用方式 C）：

1. 用 `youtubei/v1/att/get` 取得 BotGuard 的挑戰資料（`:27-57`）。
2. 下載直譯器的 JavaScript，在頁面執行（`:63-72`）。
3. 用 BG 的 `BotGuardClient` 載入位元組碼程式，取得快照（`:74-81`）。
4. 送到 `GenerateIT` 換 integrity token（`:83-97`）。NPA 用 `https://www.youtube.com/api/jnn/v1/GenerateIT`（`npt/PoTokenWebView.kt:158`）。
5. 用 `WebPoMinter` 以影片 ID 產生 PO token（`:99-101`）。

參考實作另外做的事：

| 做法 | 來源 | 處理 |
|---|---|---|
| 隔離的記憶體 session，不存快取。拒絕所有權限要求 | FT `ftm/poTokenGenerator.js:87-91` | 可以參考 |
| User-Agent 用引擎預設值 | FT `:93` | 可以參考 |
| 改寫請求的 `Referer`、`Origin`、`Sec-Fetch-*` header | FT `:95-115` | **[記錄，不採用]**。方式 A、B 的頁面本來就在 YouTube 網域，不需要 |
| 在回應加 `Access-Control-Allow-Origin: *`，繞過 CORS | FT `:117-128` | **[記錄，不採用]** |
| 取消 `ping` 與 CSP 回報的請求 | FT `:130-133` | **[記錄，不採用]**。改變網頁送給服務的資料 |
| 用 DevTools 覆寫螢幕大小為 1920×1080 | FT `:195-208` | **[記錄，不採用]**。回報不實的環境資料 |
| User-Agent 寫 Windows 上的 Chrome | NPA `npt/PoTokenWebView.kt:41`、`:371-372` | **[記錄，不採用]** |
| 關閉 Safe Browsing | NPA `:38-40` | 和身分無關。不需要 |

通過檢查的證據：

- FT 與 NPA 是發行中的 App，PO token 的程式在主分支（0.1 節的 commit）。這表示實際引擎在 Chromium 與 Android WebView 上可以產生 PO token。但它們用方式 C，FT 還有 CORS 與螢幕大小的改寫。所以方式 A、B 是否同樣通過，沒有直接證據。**[不確定]**（T3）
- WPC 用方式 A，在實際的 Chrome 上使用中（0.1 節的 commit）。
- BG 寫明 BotGuard「不繞過，仍要一個通過檢查的執行環境」（前研究 1.2 節，BG `README.md:18`）。實際引擎就是實際的執行環境。
- YouTube 網頁本身在 Safari（WebKit）上執行 BotGuard。WebKitGTK 和 Safari 共用 WebCore 與 JavaScriptCore，但 JIT、繪圖、字型與多媒體的實作不同。BotGuard 對 WebKitGTK 的判斷沒有公開資料。**[不確定]**（T3）
- 沒有找到在 WebKitGTK 執行 BotGuard 的開源實作。**[不確定]**

### 2.2 PO token 怎麼從引擎交給播放器

怎麼查：讀 FT、NPA 的回傳方式，讀 BG 的 token 格式。

查到什麼：

- FT：`executeJavaScript` 的回傳值就是 PO token 字串（`ftm/poTokenGenerator.js:212`）。
- NPA：JavaScript 呼叫 App 註冊的介面函式，把 token 傳回（`npt/PoTokenWebView.kt:45`、`:224`）。
- WebKitGTK 有對應的 API：`webkit_web_view_evaluate_javascript` 回傳 JavaScript 的值。LOCAL 用這個函式取回字串結果。
- PO token 是 110～128 位元組，以 Base64 編碼（BG `README.md:276`）。

建議的界線（給 lead 參考，L3、L6）：

| 方向 | 內容 |
|---|---|
| 播放器 → 引擎 | 內容綁定：影片 ID，以及 GVS 用的 visitor data 或 Data Sync ID（`pot/utils.py:35-61`） |
| 引擎 → 播放器 | PO token 字串、有效期（秒）、網頁的 `INNERTUBE_CONTEXT`（1.2 節）。登入用的 cookie（只在 L6 選 A 時） |
| 不傳 | 影音資料、分段網址 |

cookie 的流向（L6）：

- cookie 只有 1 份正本，由使用者登入的那一方持有。另一方只讀，不寫回。
- L6 選 A：使用者在引擎的視窗登入。正本在引擎的 cookie 儲存區。輔助程序每次啟動時，把 YouTube 網域的 cookie 交給播放器。播放器只放在記憶體，不存檔。
- L6 選 B：使用者在 herdr pane 貼上 cookie（前研究第 2 節）。正本在播放器的設定檔（權限 600）。輔助程序啟動時，播放器把 cookie 交給引擎的 cookie 儲存區。引擎用不保存資料的 session，程序結束就清除。
- 兩種都經 stdin 或 stdout 傳送，不放在命令列或環境變數。log 只寫 cookie 的名稱與數量，不寫值。
- cookie 是登入資料，不是影音內容。所以兩種都符合「只傳 token 與登入資料，不傳影音內容」。

- 引擎只在取得 token 時載入 YouTube 網頁，不播放影片。設定 `enable-media` 為 false（WebKitGTK 的設定項目，LOCAL 確認存在）。這樣引擎的程序不會碰到任何影音內容。
- 播放器在 log 只寫 token 的長度，不寫值（模板第 1 節）。

### 2.3 有效期與更新

怎麼查：讀 BG、NPA、BGP 的有效期處理，讀 YDW。

查到什麼：

| 項目 | 事實 | 來源 |
|---|---|---|
| integrity token 的有效期 | `GenerateIT` 回傳 `estimatedTtlSecs` 與 `mintRefreshThreshold` | BG `README.md:206-240` |
| NPA 的做法 | 有效期減 600 秒後重建 WebView | NPA `npt/PoTokenWebView.kt:164-167`，`npt/PoTokenProviderImpl.kt:57-60` |
| BGP 的做法 | 產生器到 `estimatedTtlSecs` 就重建。token 快取預設 6 小時（環境變數 `TOKEN_TTL`） | BGP `server/src/session_manager.ts:202-204`、`:462-463`、`:493` |
| 綁定 | 網頁每部影片產生新的 PO token，用影片 ID 綁定。產生器在網頁開著時重複使用 | BG `README.md:282` |
| GVS 的綁定 | 沒有登入時綁 visitor data，登入時綁 Data Sync ID。實驗旗標 `html5_generate_content_po_token` 開啟時改綁影片 ID | YD `pot/utils.py:45-56`，`yt/_video.py:2865-2872` |
| NPA 的順序 | 新的產生器先用 visitor data 產生 1 個串流 token，再用影片 ID 產生 player token | NPA `npt/PoTokenProviderImpl.kt:82-101` |
| IP | BGP 的註解寫 PO token 綁定 IP | BGP `server/src/session_manager.ts:198` |
| 長度 | 可能短到 12 小時，也有回報可用數個月 | YDW `PO Token Guide.md:104` |
| 冷啟動 token | 本專案不產生（前研究 1.2 節） | **[記錄，不採用]** |

- 引擎與播放器在同一台機器，所以 IP 相同。
- 每部新影片要 1 個新的 token。產生器只活在引擎的頁面內。所以每部影片要重開引擎，或讓引擎在選片期間一直開著（3.3 節）。

不確定的部分：

- WebKitGTK 上 BotGuard 是否通過，`StreamProtectionStatus` 是否維持 1（T3）。**[不確定]**
- `estimatedTtlSecs` 的實際值（T3 記錄秒數）。**[不確定]**
- 方式 A 的內部物件在 WebKitGTK 載入的網頁上是否存在（T3）。**[不確定]**

---

## 3. 程序與記憶體

**結論：可行，條件是引擎在另一個輔助程序執行，取得 token 後結束。** 引擎不播放影片，所以不碰影音內容。引擎載入到播放器的程序時，程序的 PSS 會多約 94 MiB，關閉頁面後也不會下降（3.2 節）。所以不可以在播放器的程序內載入引擎。

### 3.1 引擎的程序與影音內容

怎麼查：讀 WebKitGTK 的套件檔案清單。LOCAL 實測時列出程序。

查到什麼：

- WebKitGTK 的頁面在 `WebKitWebProcess` 執行，網路在 `WebKitNetworkProcess`（PKG，LOCAL 的程序清單）。
- AGENTS.md 有一條界線：解碼後的畫面與解密後的音訊只留在本程序。引擎不解碼本專案的影音，播放器也不把分段交給引擎，所以不違反。
- 引擎載入 YouTube 網頁時，網頁可能自動播放首頁的預覽。所以要關閉引擎的多媒體：`enable-media` 為 false，`enable-mediasource` 為 false，`media-playback-requires-user-gesture` 為 true（LOCAL 確認 2.54.4 有這些設定）。預覽是否還會下載影音資料，要實測（T4）。**[不確定]**

### 3.2 記憶體（PSS）

怎麼查：

- LOCAL 實測：用 `tools/headless.sh`（`NF_HEADLESS_X11=1`，`GDK_BACKEND=x11`）執行 Python 腳本。腳本用 GTK 3 的離屏視窗開 1 個 WebKitGTK 頁面，載入 `about:blank` 的空白 HTML，沒有網路請求。多媒體、WebGL、WebAudio 都關閉。PSS 讀自 `/proc/<pid>/smaps_rollup`。
- 這不是 `tools/lowload.sh` 的量測。數字只作為下限。
- 另外讀第三方的量測。

查到什麼（LOCAL，2026-12-15，量測步驟見第 9 節）：

| 時間點 | 宿主程式 PSS（Rss） | `WebKitWebProcess` PSS（Rss） | `WebKitNetworkProcess` PSS（Rss） |
|---|---|---|---|
| 基準：只有 Python 加 GTK 3，沒有 WebKit | 33 MiB（54 MiB） | 沒有 | 沒有 |
| 建立 WebView 後，載入前 | 146 MiB（184 MiB） | 26 MiB（51 MiB） | 26 MiB（51 MiB） |
| 載入空白頁 10 秒後 | 128 MiB（214 MiB） | 141 MiB（220 MiB） | 31 MiB（60 MiB） |
| 關閉視窗 5 秒後 | 125 MiB（211 MiB） | 140 MiB（218 MiB） | 31 MiB（60 MiB） |

- 表中是第 3 次量測，有 Rss。前 2 次只有 PSS，載入 10 秒後的宿主程式是 129 MiB 與 129 MiB，`WebKitWebProcess` 是 139 MiB 與 179 MiB（179 MiB 那次在頁面配置 20 萬個小物件）。
- 基準是 34350 kB PSS、55836 kB Rss。WebKit 在宿主程式多約 94 MiB PSS（128 − 34），約 160 MiB Rss（214 − 54）。
- 載入前 146 MiB 比載入後 128 MiB 大，但同一時間 Rss 從 184 MiB 增加到 214 MiB。PSS 把共用的頁平分給每個使用它的程序。`WebKitWebProcess` 也載入 WebKit 的函式庫，所以宿主程式分到的 PSS 變少。這是推測，沒有逐一比對 mapping。**[不確定]**
- 空白頁的合計約 300 MiB PSS（128 + 141 + 31）。
- 關閉視窗後，`WebKitWebProcess` 沒有結束，PSS 沒有下降。WebKit 有對應的修正 PR：GTK 的 WebView 銷毀後 WebProcess 仍在執行（第三方：https://github.com/WebKit/WebKit/pull/82357）。

第三方量測（只讀到搜尋摘要）：

- WebKit PR 的測試：簡單的 `file://` 頁面，閒置 3 分鐘後 46 MB（https://github.com/WebKit/WebKit/pull/82327）。
- 某個 App 閒置時 `WebKitWebProcess` 是 290 MB PSS，調整後 123 MB PSS。沒有 GPU 時，DMA-BUF 繪圖用軟體繪圖，多約 140 MB（https://github.com/nexburst/nauvi/issues/353）。

和本專案的上限比較：

- REQ-PLAY-101 的上限是 PSS 平均 300 MiB。`tools/measure.sh` 用 `pgrep -f` 的 pattern 量測符合的程序（`tools/measure.sh:23-28`）。
- 目前播放是 237～330 MiB（`docs/perf/memory.md` 第 1 節）。WebKit 的 94 MiB 載入到播放器的程序，一定超過上限。
- YouTube 網頁比空白頁大很多。網頁開著時的 PSS 沒有實測（T4）。**[不確定]**

### 3.3 只在取得 token 時啟動

建議做法（由 lead 決定，L3）：

1. 播放器開始播放前，啟動 1 個輔助程序（例如 `omniplay youtube-pot`，或另一個執行檔）。
2. 輔助程序載入 WebKitGTK，開 YouTube 網頁，執行 BotGuard，產生這部影片與廣告影片需要的 PO token。
3. 輔助程序經 stdout 回傳 token 與有效期，然後結束。`WebKitWebProcess` 與 `WebKitNetworkProcess` 隨著結束。
4. 播放器的程序不連結 WebKit 與 GTK。播放時的 PSS 不變。

限制：

- 每次播放多一次引擎啟動與 BotGuard 執行。所需時間沒有公開資料（T4）。**[不確定]**
- 片中廣告的影片 ID 在播放中才知道時，要再啟動一次輔助程序（第 4 節）。
- 輔助程序執行期間，系統總記憶體暫時多約 300 MiB 以上。REQ-PLAY-101 量的是播放器的程序，不包含輔助程序。是否要另訂上限，由 lead 決定（L3）。
- 輔助程序用 GTK，需要顯示。本專案的 GUI 已經有顯示。指令列（`test-*`）沒有顯示時，可以改用 WPE WebKit（1.1 節）。**[不確定]**

---

## 4. 廣告

**結論：有條件可行，但沒有開源的參考實作，工作量大、風險高。** 參考實作都不播放廣告，也不回報廣告事件。用戶端插入的廣告沒有公開規則。播放與回報的做法要從混淆過的 `base.js` 反向工程。伺服器插入（SSAP）的分段可以照 SABR 的順序播放，但廣告事件的回報方式不明。由 lead 決定是否投入（L5）。

### 4.1 怎麼查

讀 YD、YDS、GV、FT、YJ 的廣告與 SABR 程式。用 `rg` 在 BJS 找欄位名稱。用 `gh` 搜尋 YD、FT、GV、YJ 的 issue。

### 4.2 用戶端插入的片頭與片中廣告

| 項目 | 事實 | 來源 |
|---|---|---|
| 片頭廣告（舊格式） | `adPlacements[].adPlacementRenderer`，`adPlacementConfig.kind` 是 `AD_PLACEMENT_KIND_START`，內容是 `instreamVideoAdRenderer` | YD `yt/_video.py:3987-3988` |
| 片頭廣告（新格式） | `adSlots[].adSlotRenderer`，`triggerEvent` 是 `SLOT_TRIGGER_EVENT_BEFORE_CONTENT`，內容在 `playerBytesAdLayoutRenderer.renderingContent` | YD `yt/_video.py:3991-3995`，FT `src/renderer/helpers/api/local.js:897-920` |
| 廣告長度與可略過時間 | `instreamVideoAdRenderer.playerVars` 的 `length_seconds`，與 `skipOffsetMilliseconds` | YD `yt/_video.py:3999`、`:4003` |
| 廣告的影片 ID | `playerVars` 的 `video_id`。播放器也要求 `externalVideoId` | BJS:3798、BJS:3765 |
| 片中廣告的時間 | `triggerEvent` 對應：`CONTENT_OFFSET` 是片中，`AFTER_CONTENT` 是片尾，`CONTENT_PAUSED` 是暫停時。片中的時間在 `mediaTimeRangeTrigger.offsetStartMilliseconds` | BJS:3889、BJS:3748 |
| 正片的等待 | 片頭廣告的時間結束前，伺服器不給正片。YD 等待廣告長度（可略過的廣告等到可略過時間） | YD `yt/_video.py:4013-4015`，`yt_dlp/downloader/common.py:465-470` |
| SABR 的等待 | 伺服器用 `NextRequestPolicy.backoff_time_ms` 要求用戶端等待 | GV `protos/video_streaming/next_request_policy.proto:8`，`src/core/SabrStream.ts:533-537` |
| SABR 的廣告狀態 | `SabrContextUpdate` 的範圍有 `CONTENT_ADS = 4` | GV `protos/video_streaming/sabr_context_update.proto:10` |
| 片中廣告的取得 | 播放器送 `/youtubei/v1/player/ad_break` | BJS:8098，GV `protos/video_streaming/cuepoint.proto:12` |
| 要求不給廣告 | YD 可以送 `adPlaybackContext.pyv`，只對 `mweb`、`web_music` 有效 | YD `yt/_video.py:2795-2798`，YD README 第 1888 行 |

參考實作的做法：

- YD：只等待廣告的時間，不播放。**[記錄，不採用]**（等於略過廣告）
- FT：舊格式顯示倒數後等待（`src/renderer/components/FtShakaVideoPlayer/FtShakaVideoPlayer.vue:2863-2876`）。SABR 照 `backoff_time_ms` 等待（`src/renderer/helpers/player/SabrSchemePlugin.js:304-326`）。都不播放廣告。**[記錄，不採用]**
- YD 的 `adPlaybackContext.pyv`：要求伺服器不給廣告。**[記錄，不採用]**（等於封鎖廣告）
- YJ、NP、NPA：沒有廣告的程式。YJ 把廣告節點列在略過清單（`src/parser/parser.ts:77-92`）。

照原樣播放要做的事：

1. 讀 `adPlacements` 與 `adSlots`，列出每個廣告的位置（片頭、片中的時間、片尾）與影片 ID。
2. 每個廣告影片用同一個身分送 `player` 請求，產生該影片 ID 的 PO token（2.3 節），取得串流後播放。網頁播放器怎麼取得廣告的影音資料，開源程式沒有。**[不確定]**（T6）
3. 片頭廣告播完，才開始取正片的資料。SABR 回 `backoff_time_ms` 時照樣等待。
4. 片中廣告：到 `offsetStartMilliseconds` 時，送 `player/ad_break`，播放回應的廣告，再回到正片。
5. 回報廣告事件（4.3 節）。
6. 不提供略過按鈕。可略過的廣告也完整播放（lead 決定 71 第 5 點）。`skipOffsetMilliseconds` 只讀取，不使用。

### 4.3 要回報的事件

| 項目 | 事實 | 來源 |
|---|---|---|
| 事件與網址 | 廣告的追蹤物件有 `impressionPings`、`startPings`、`firstQuartilePings`、`secondQuartilePings`、`thirdQuartilePings`、`completePings`、`progressPings`、`skipPings`、`pausePings`、`resumePings`、`mutePings`、`errorPings`、`abandonPings` 等 | BJS:3232 |
| 可見度事件 | `activeViewViewablePings`、`activeViewMeasurablePings`、`activeViewFullyViewableAudibleHalfDurationPings` 等 | BJS:3232 |
| 廣告的心跳 | 廣告時段的資料包含 `adBreakHeartbeatParams`。播放器的心跳端點是 `/player/heartbeat` | BJS:11604，YJ `src/core/Actions.ts:27`、`:39` |
| 一般播放的回報 | `playbackTracking.videostatsPlaybackUrl` 與 `videostatsWatchtimeUrl` | YJ `src/parser/parser.ts:380-386`，`src/core/mixins/MediaInfo.ts:210-248` |

- 開源程式都沒有送廣告事件。追蹤物件在回應中的路徑、網址的替換規則、`progressPings` 的時間點，都只能從 BJS 反向工程。**[不確定]**（T6）
- 回報格式要以使用者在瀏覽器實測的請求為準（T6）。BJS 的版本和取得日期不明，欄位可能已經改變。

### 4.4 伺服器插入（SSAP）

| 項目 | 事實 | 來源 |
|---|---|---|
| UMP 區塊 | `CUEPOINT_LIST = 69`、`STITCHED_REGIONS_OF_INTEREST = 70`、`STITCHED_SEGMENTS_METADATA_LIST = 71` | GV `protos/video_streaming/ump_part_id.proto:49-51` |
| 插入點 | `CuepointInfo` 有 `sequence_number` 與 `time_range`。`Cuepoint` 有事件（START、CONTINUE、STOP、PREFETCH 等）、總長度、`start_sequence_number` | GV `protos/video_streaming/cuepoint_info.proto:7-21`，`cuepoint.proto:5-23` |
| 請求要回報 | `ssap_playback_infos`（欄位 24），內容有 `ad_cpns`、`ads_config`、`state`、`cuepoint_id`、`start_time_ms`、`duration_ms` | GV `protos/video_streaming/video_playback_abr_request.proto:23-26`，`ssap_playback_info.proto:4-32` |
| GV 的做法 | 收到插入點就記下，狀態寫 `RATECONTROL_CLIENT`，在之後每個請求回報。STOP 時移除 | GV `src/core/SabrStream.ts:714-751`、`:923`、`:940` |
| YDS 的做法 | 只回報插入點 ID 加上數值 11。註解寫「不知道這個值的意思，但 11 可以接受，而且是必要的」 | YDS `yt_dlp/extractor/youtube/_streaming/sabr/processor.py:830-833` |
| 同一插入點 | 影片與音訊各收到 1 個 `CUEPOINT_LIST`，ID 相同，請求只送 1 個 | YDS `processor.py:799-803` |
| 分段中繼資料 | emsg 的 `Stitched-Video-Id`、`Stitched-Video-Cpn`、`Stitched-Video-Duration-Us`、`Is-Ad-Break-Finished` | GV `src/utils/EmsgSegmentMetadata.ts:163-178` |
| `/player` 的訊號 | `daiConfig` 的 `enableServerStitchedDai`、`daiType` | BJS:4827 |

分段的順序：

- 插入的廣告分段和正片在同一個時間軸與分段編號中（`sequence_number`、`start_sequence_number`）。所以照伺服器給的分段編號依序播放，就是照原樣播放。
- 播放器不可以跳過插入點的分段編號。使用者沒有跳轉時，播放器不可以略過插入點的時間範圍。
- GV 與 YDS 都沒有針對廣告分段的特別處理。廣告分段是否用不同的 `itag`，沒有資料。**[不確定]**（T5）
- `STITCHED_REGIONS_OF_INTEREST` 與 `STITCHED_SEGMENTS_METADATA_LIST` 沒有 protobuf 定義。**[不確定]**

### 4.5 沒有回報或回報錯誤時，服務的反應

公開資料（YD、FT 的 issue）：

| 情況 | 事實 | 來源 |
|---|---|---|
| 沒有等待片頭廣告 | 下載前要等待廣告時間的一部分 | https://github.com/yt-dlp/yt-dlp/issues/15144 |
| 固定等 6 秒 | 為了避免「假緩衝」造成 HTTP 403 | https://github.com/yt-dlp/yt-dlp/issues/14645 |
| 沒有載入或等待廣告 | 部分影片與用戶端回 403 | https://github.com/yt-dlp/yt-dlp/pull/15220 |
| SSAP 實驗 | YD 曾經警告 SSAP 實驗會干擾格式網址 | https://github.com/yt-dlp/yt-dlp/issues/14479 |
| SABR 等待迴圈 | 影片開始時要等 16～24 秒，倒數結束後又重新等待。是否和廣告有關，沒有確認 | https://github.com/FreeTubeApp/FreeTube/issues/9190 |

- 沒有找到「沒有送廣告事件時，服務停止播放」的公開資料。**[不確定]**
- 本專案不實測「不回報」的情況。理由：不回報等於不照原樣播放廣告，違反決定 71 的界線。

### 4.6 工作量估計

估計依據：參考實作的程式行數（GV 的 SABR 核心約 2,600 行 TypeScript，YDS 的 SABR 約 4,500 行 Python）。本專案沒有實作過廣告，所以數字只是量級。**[不確定]**

| 項目 | 內容 | 估計 | 參考 |
|---|---|---|---|
| Y-SABR | SABR 請求、UMP 解析（已排入 backlog） | 2～3 週 | GV `SabrStream.ts` 1055 行、`SabrUmpProcessor.ts` 325 行等 |
| Y-PLAY | Premium 的播放（已排入 backlog） | 1～2 週 | 前研究第 11 節 |
| 引擎的輔助程序與 PO token | 第 2、3 節 | 1 週 | FT 的 2 個檔案共 325 行（`ftm/poTokenGenerator.js`、`src/botGuardScript.js`） |
| SABR 的廣告等待 | `backoff_time_ms` 與 `CONTENT_ADS` | 1 天 | YDS 約 10 行，FT 約 25 行 |
| SSAP 的最小處理 | 回報插入點，照分段編號播放 | 1～2 天 | GV 38 行，YDS 約 50 行 |
| SSAP 的完整處理 | 廣告界線、`ad_break`、每個廣告的 CPN、回報 | 2～4 週，風險高 **[不確定]** | 沒有開源實作 |
| 用戶端插入廣告的播放 | 廣告影片的 `player` 請求與 SABR、片頭與片中切換 | 1～2 週，風險高 | 沒有開源實作 |
| 廣告事件的回報 | 30 種以上的事件、可見度、心跳 | 2～4 週，風險高 | 沒有開源實作。只能讀 BJS（約 3 MB，混淆過） |
| 字幕 | 第 5 節 | 2～3 天 | 現有 `src/subs.rs` 的 WebVTT |

合計的算法（1 週 = 5 天）：

| 合計 | 包含的項目 | 下限 | 上限 |
|---|---|---|---|
| 廣告 | SABR 的廣告等待（0.2 週）、SSAP 的最小處理（0.2～0.4 週）、SSAP 的完整處理（2～4 週）、用戶端插入廣告的播放（1～2 週）、廣告事件的回報（2～4 週） | 5.4 週 | 10.6 週 |
| 免費帳號比 Premium 多的部分 | 廣告，加上引擎的輔助程序與 PO token（1 週）、字幕（0.4～0.6 週） | 6.8 週 | 12.2 週 |

- Y-SABR 與 Y-PLAY 是 Premium 也要做的任務，不算在上表。
- 本文件的整數寫法：廣告約 5.5～10.5 週，免費帳號比 Premium 多約 7～12 週。L5 與 6.1 節用同一組數字。
- 3 項風險高的項目（SSAP 的完整處理、用戶端插入廣告的播放、廣告事件的回報）占 5～10 週。
- 服務改版時，廣告的程式和 SABR 一樣要跟著改（前研究 L5）。

---

## 5. 字幕

**結論：可行，條件是 BotGuard 通過（T3）。** 有 PO token 後，字幕請求加 3 個參數。格式可以選 WebVTT，用現有的 `src/subs.rs`。

### 5.1 怎麼查

讀 YD 的字幕程式與 PO token 規則，讀本專案的字幕模組。

### 5.2 查到什麼

| 項目 | 事實 | 來源 |
|---|---|---|
| 字幕清單 | `player` 回應的 `captions.playerCaptionsTracklistRenderer.captionTracks[].baseUrl` | YD `yt/_video.py:4419-4429` |
| 要 PO token 的判斷 | 網址的 `exp` 有 `xpe` 或 `xpv`。Premium 也要 | YD `yt/_video.py:4430-4433`，`yt/_base.py:91-93` 的註解 |
| 參數 | `pot`（PO token）、`potc=1`、`c`（用戶端名稱，`WEB`） | YD `yt/_video.py:4439-4443` |
| 綁定 | 字幕的 PO token 綁定影片 ID | YD `pot/utils.py:58-59` |
| 格式 | `fmt` 可以是 `json3`、`srv1`～`srv3`、`ttml`、`srt`、`vtt` | YD `yt/_video.py:143`、`:4377-4383` |
| 本專案 | `src/subs.rs` 已經解析 WebVTT（Netflix 用） | `src/subs.rs` |

要做的事：

1. 引擎的輔助程序同時產生字幕用的 PO token。播放器 token 也綁定影片 ID，可能可以共用。**[不確定]**（T7）
2. 字幕請求加 `pot`、`potc=1`、`c=WEB` 與 `fmt=vtt`。
3. 用 `src/subs.rs` 解析，接到現有的字幕選單。
4. 修改 REQ-YT-023（第 1 版不顯示字幕）。這由 sa 與 pm 決定。

不確定的部分：

- 字幕的 PO token 和 GVS 的 PO token 能不能共用（T7）。**[不確定]**
- `vtt` 格式的樣式與位置資訊是否足夠（T7）。**[不確定]**

---

## 6. 結論表

| 項目 | 判定 | 條件或理由 | 實測 |
|---|---|---|---|
| 1. 引擎與身分 | 要實測 | WebKitGTK 的實際 User-Agent 是 Linux 上的 Safari 字串。拿到的格式不明。播放器要用同一個 User-Agent 與 `INNERTUBE_CONTEXT` | T1、T2 |
| 2. BotGuard | 要實測 | Chromium 與 Android WebView 有使用中的實作。WebKitGTK 沒有。token 只傳字串 | T3 |
| 3. 程序與記憶體 | 有條件可行 | 引擎在輔助程序執行，取得 token 後結束。不可以載入播放器的程序（多約 94 MiB） | T4 |
| 4. 廣告 | 有條件可行，風險高 | 用戶端插入的播放與回報沒有開源參考，要反向工程 BJS。SSAP 照分段編號播放 | T5、T6 |
| 5. 字幕 | 可行 | 條件是 BotGuard 通過。用 WebVTT | T7 |

### 6.1 免費帳號的判定

**有條件可行。** 下列條件全部成立才可行。任 1 項不成立就不可行。

1. BotGuard 在 WebKitGTK（或 lead 選的引擎）內不修改地執行，取得的 PO token 讓 SABR 持續播放 5 分鐘以上（T3）。
2. 播放器用引擎的實際 User-Agent 與 `INNERTUBE_CONTEXT`，沒有 403，也沒有身分不一致的錯誤（T1、T2）。
3. lead 同意引擎在輔助程序執行，與它的記憶體與啟動時間（L1～L4，T4）。
4. lead 同意投入廣告的播放與回報，包含讀 BJS 的廣告程式（L5）。工作量：廣告約 5.5～10.5 週，免費帳號比 Premium 多約 7～12 週（4.6 節）。廣告照原樣播放，不跳過、不封鎖、不縮短。可略過的廣告也完整播放。
5. 前研究第 11 節「免費帳號的一般影片」的條件 1～4 也成立（Y-JSC、Y-SABR、條款）。

---

## 7. 要 lead 決定的事項

| 編號 | 事項 | 事實 | 選項 |
|---|---|---|---|
| L1 | 引擎 | WebKitGTK：各發行版都有，實際身分是 Linux 上的 Safari 字串，格式不明（T1）。CEF：身分是 Chrome，和 Netflix 一致，要帶約 150～200 MB 以上的檔案，發行版沒有套件（1.1 節） | A：WebKitGTK。B：CEF。另外：選定引擎後，如果這個引擎拿到 HLS，是否接受改走 HLS。HLS 不是選引擎的理由，只是選定引擎之後的結果（決定 56，1.3 節） |
| L2 | BotGuard 的頁面 | 方式 A、B 都載入實際的 YouTube 網頁（2.1 節）。A 依賴混淆過的內部物件，B 由本專案的腳本呼叫 BotGuard 的入口 | A：網頁自己的 `WebPoClient`。B：實際網頁加 BG 的流程 |
| L3 | 輔助程序 | 引擎在播放器程序內多約 94 MiB，而且不會釋放。輔助程序合計約 300 MiB 以上，執行時間不明（3.2、3.3 節） | A：每次播放啟動 1 次，取得 token 後結束。B：選片期間常駐，播放前結束。另外：輔助程序是否另訂記憶體上限 |
| L4 | 播放器的 HTTP 身分 | 播放器用 `ureq` 2，TLS 與 HTTP 特徵和引擎不同（1.2 節） | A：維持 `ureq`，只對齊 User-Agent 與 `INNERTUBE_CONTEXT`。B：改用和引擎相同的 libsoup 3（新增相依套件）。影音資料不可以經過引擎 |
| L5 | 廣告 | 廣告的播放與回報沒有開源參考，要反向工程 BJS。廣告約 5.5～10.5 週，免費帳號比 Premium 多約 7～12 週，風險高（4.6 節）。前研究 L2 的同意只涵蓋 `n` 與 signature 函式 | A：投入，範圍包含用戶端插入、SSAP、事件回報。B：不投入，免費帳號維持「不支援」 |
| L6 | 登入 | GVS 的 PO token 在登入時綁定 Data Sync ID（2.3 節）。引擎的頁面要用同一個帳號的 cookie | A：使用者在引擎的視窗登入，正本在引擎，輔助程序把 cookie 交給播放器。B：使用者貼上 cookie（前研究第 2 節），正本在播放器，播放器交給引擎。流向與 log 的規則見 2.2 節。帳號密碼只由使用者輸入 |
| L7 | 字幕 | 有 PO token 後可以顯示字幕（第 5 節） | 交 sa 與 pm 修改 REQ-YT-023 |

---

## 8. 要使用者帳號實測的項目

帳號由 coordinator 處理。實測由 qa 執行。不記錄 cookie、token、email 的值。只記錄欄位名稱、狀態碼、數字、畫面結果。

T3、T4 要等 lead 決定 L1～L3，並有輔助程序的原型。T1、T5、T6、T7 只用瀏覽器。

T5～T7 先用 Chrome 做。每次記下瀏覽器名稱、版本與 `User-Agent` 的值。Chrome 的身分和 L1 選的引擎可能不同，廣告與字幕的結果也可能不同。所以 L1 選定引擎後，要用選定的引擎再做 1 次 T5～T7。

| 編號 | 前提 | 要確認什麼 | 步驟 | 預期結果 |
|---|---|---|---|---|
| T1 | 免費帳號，WebKitGTK 的瀏覽器（例如 GNOME Web） | WebKitGTK 的實際身分拿到的格式 | 1. 開啟網頁檢查器（Web Inspector）。2. 播放 1 部一般影片。3. 記下 `youtubei/v1/player` 請求的 `User-Agent` header 與 `context.client` 的 `clientName`、`clientVersion`、`browserName`、`osName`。4. 記下回應的 `streamingData` 有哪些欄位（`serverAbrStreamingUrl`、`hlsManifestUrl`、`adaptiveFormats[0].url`） | `User-Agent` 和 1.2 節相同，或記下差異。記下格式種類 |
| T2 | T3 成立 | 播放器和引擎的 HTTP 特徵不同時，服務的反應 | 用 L4 選的 HTTP 方式播放 1 部一般影片 5 分鐘。記下每個 HTTP 狀態碼與 `StreamProtectionStatus` | 沒有 403。`StreamProtectionStatus` 都是 1 |
| T3 | 免費帳號，L1～L3 已決定，輔助程序原型 | BotGuard 在引擎內是否通過 | 1. 用輔助程序產生 PO token。2. 播放 1 部一般影片 5 分鐘。3. 記下 `estimatedTtlSecs` 的值、BotGuard 與產生 token 的時間（毫秒）。4. 方式 A 時，記下網頁的 `WebPoClient` 是否存在 | 5 分鐘內沒有 `StreamProtectionStatus` 3。記下秒數與時間 |
| T4 | T3 | 輔助程序的資源 | 1. 用 `tools/lowload.sh` 包住，量輔助程序全部程序的 PSS（宿主程式、`WebKitWebProcess`、`WebKitNetworkProcess`）。2. 在網頁檢查器記下 `googlevideo.com` 的請求數 | 記下 PSS 與執行秒數。`enable-media` 為 false 時，`googlevideo.com` 的請求數是 0 |
| T5 | 免費帳號，Chrome | 廣告的種類 | 播放 5 部一般影片各 2 分鐘。在 DevTools 記下：`player` 回應有沒有 `adPlacements`、`adSlots`，每個廣告的 `triggerEvent` 或 `kind`，`daiConfig` 的 `daiType`。SABR 回應有沒有 `CUEPOINT_LIST`、`backoff_time_ms` 的值 | 記下 5 部的結果（擴充前研究的 T4） |
| T6 | T5 有用戶端插入的廣告 | 廣告的影音與回報 | 1. 播放 1 部有片頭廣告的影片。2. 在 DevTools 記下廣告期間每個請求的主機名稱、路徑與送出時間（秒），不記參數值。3. 記下廣告的影音是另一個 `player` 請求，還是同一個 SABR 請求 | 記下請求清單與廣告影音的取得方式 |
| T7 | 免費帳號，Chrome | 字幕的 PO token | 1. 播放 1 部有字幕的影片，開啟字幕。2. 記下 `timedtext` 請求的參數名稱（`pot`、`potc`、`c`、`fmt`、`exp`）。3. 比較 `pot` 的長度和 SABR 請求的 PO token 長度是否相同 | 記下參數名稱與長度 |

---

## 9. 查證紀錄

- 本研究的網路請求只有：GitHub（`git clone` 與 `gh api`）、crates.io（`cargo info`）、Repology API、搜尋引擎。
- 沒有請求 YouTube、Google、`googlevideo.com`、`googleapis.com` 的網域。
- 3.2 節的 LOCAL 實測只載入本機字串的空白 HTML。沒有網路請求。
- 3.2 節的量測步驟（腳本放在 scratchpad，沒有進 repo）：
  1. 用 `NF_HEADLESS_X11=1 GDK_BACKEND=x11 tools/headless.sh python3 -I <腳本>` 執行。
  2. 腳本建立 `WebKit2.Settings`（4.1 API），把 `enable-media`、`enable-webgl`、`enable-webaudio` 設成 false。
  3. 用這個設定建立 `WebKit2.WebView`，放進 1280×720 的 `Gtk.OffscreenWindow`，顯示視窗。
  4. 呼叫 `load_html`，內容是 `<!DOCTYPE html><html><head><title></title></head><body></body></html>`，base URI 是 `about:blank`。呼叫後立刻量第 1 次（「載入前」）。
  5. 收到 `load-changed` 的 `FINISHED` 後等 0.5 秒，用 `evaluate_javascript` 執行 `String(1+1)`。取得結果後等 10 秒，量第 2 次。
  6. 呼叫視窗的 `destroy`，等 5 秒，量第 3 次，然後結束。
  7. 每次量測讀 `/proc/<pid>/smaps_rollup` 的 `Pss:` 與 `Rss:`。pid 是腳本自己（`os.getpid()`），加上 `pgrep -a WebKit` 列出的全部程序。量測期間本機沒有其他 WebKit 程序。
  8. 基準：另一個腳本只建立並顯示 `Gtk.OffscreenWindow`，3 秒後讀自己的 `smaps_rollup`。
- 第三方網頁只讀到搜尋引擎的摘要，沒有開原文。標成 **[不確定]** 或寫明「只讀到搜尋摘要」。
- 原始碼放在 scratchpad，研究後不留在 repo。沒有安裝引擎、yt-dlp 或外掛，沒有執行參考實作。
