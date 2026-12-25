# 多平台需求（全原生 player）

本文件寫出多平台 player 的需求，每條都可驗收。來源是 coordinator 轉達的使用者規畫（2026-12-14）。技術規畫由 lead 寫在 `docs/platforms/plan.md`，排序由 pm 寫在 roadmap。用詞與條目格式和 `docs/requirements/player.md` 相同。

## 前提

- 目前只寫研究階段（X0）的需求與共通界線。各平台的開發需求等 X0 結論出來後再寫。
- 每個平台的研究任務叫 `X0-<平台 id>`，pm 已登錄在 `tasks/backlog.md`。平台 id 與研究範本依 `docs/platforms/plan.md` 第 5 節。
- Android 系列（`android`、`androidtv`、`firetv`）與 Apple 系列（`ios`、`tvos`）的 DRM 路徑相同。後做的研究只寫和先做的研究不同之處，相同的部分引用先做的文件。引用算回答了這一項。
- X0 判定某個平台不可行時，pm 依結論從 roadmap 移除或延後，sa 刪除或修改對應條目。
- 各服務的實測只由 qa 執行，用各自的租約。

## 用詞

| 詞 | 意思 |
|---|---|
| 平台 | player 執行的作業系統或裝置類型 |
| 共用核心 | Rust 寫的 engine、catalog、MSL、字幕、多來源與設定檔，各平台共用 |
| CDM 路線 | 播放器自己載入 Widevine CDM 函式庫，呼叫 `DecryptAndDecodeFrame`。現在的 Linux 版用這條路線 |
| 平台 DRM 路線 | 播放器把加密串流交給平台的 DRM 與播放器，例如 Android 的 MediaDrm、Apple 的 FairPlay、Windows 的 PlayReady、TV 的 EME |
| 官方用戶端 | 服務自己發布的 App 或網頁版 |
| 側載 | 不經過商店，直接安裝到裝置 |

平台 id 如下（lead 定案）：

| 平台 id | 平台 |
|---|---|
| `linux` | Linux 桌面（現有版本，不做 X0） |
| `windows` | Windows |
| `macos` | macOS |
| `ios` | iOS 與 iPadOS |
| `android` | Android 手機與平板 |
| `androidtv` | Android TV 與 Google TV |
| `firetv` | Fire TV |
| `tvos` | Apple TV（tvOS） |
| `tizen` | Samsung TV（Tizen） |
| `webos` | LG TV（webOS） |
| `roku` | Roku |

## 1. 平台研究（X0）

下表的條目對每個 `X0-<平台 id>` 各適用 1 次。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-XPL-001 | 研究最先回答 license 問題（範本第 2 項）：每個已加入的服務會不會把 license 發給這個平台上的非官方用戶端。內容包含 VMP 簽章、裝置認證、安全等級。 | 檢查 `docs/platforms/<平台 id>/research.md` 第 2 節。每個服務各有結論（可行、不可行、要實測）與來源。commit 紀錄中，第 2 節比其他節先完成。 | X0 |
| REQ-XPL-002 | license 問題的結論是「不可行」時，研究停止，其他問題不再研究。研究文件寫出停止的理由。 | 結論是「不可行」的研究文件只有第 2 節、第 8 節（結論）與停止理由。pm 在 roadmap 記錄這個結論。 | X0 |
| REQ-XPL-003 | 研究文件照範本的 8 項分節：(1) DRM 路徑與 API；(2) license 要求；(3) CDM 或 DRM 元件的取得方式與授權；(4) 最高解析度與條件；(5) 共用核心的接法與建置工具，能不能在 Linux 上建置（iOS 與 tvOS 先查 xtool）；(6) 商店政策與側載；(7) 播放進度回報、字幕、音軌的做法；(8) 結論與建議的任務拆分。TV 平台另寫遙控器輸入的做法。 | 檢查研究文件。8 項各有結論（可行、有條件可行、不可行、要實測）與來源。TV 平台（`androidtv`、`firetv`、`tvos`、`tizen`、`webos`、`roku`）另有遙控器輸入一段。 | X0 |
| REQ-XPL-004 | 研究文件列出要真實裝置或使用者帳號實測的項目，每項有步驟與需要的裝置。研究文件也列出不可行或風險高的項目，每項有替代做法或「沒有替代做法」。 | 檢查研究文件。結論是「要實測」的每一項都有步驟。結論是「不可行」或風險高的每一項都有替代做法或寫明沒有。 | X0 |
| REQ-XPL-005 | 研究只讀公開文件、平台文件與開源程式。研究期間不送請求到服務，不登入，不取出金鑰。研究文件沒有 token、cookie 或金鑰的實際值。 | review 檢查研究文件與 X0 的 commit。沒有違反 AGENTS.md 硬界線的做法。用 `rg 'eyJ|Bearer [A-Za-z0-9]'` 搜尋研究文件，0 筆結果。`sttc_lint` 0 finding。 | X0 |

## 2. 共通界線

各平台的開發任務都適用本節。里程碑暫寫「各平台開發」，X0 之後由 lead 拆分。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-XPL-020 | 播放器不偽造裝置資訊、安全等級、簽章，也不偽造官方 App 的身分（App id、簽章、憑證）。播放器不要求使用者 root、越獄或關閉平台的安全機制來播放加密內容。 | review 檢查每個平台的程式碼與研究文件。license 請求帶的用戶端資訊是這個播放器與這個平台的真實值。安裝說明沒有 root、越獄或關閉安全機制的步驟。 | 各平台開發 |
| REQ-XPL-025 | 播放器可以用服務網頁用戶端的身分連線，不算偽造身分。可以：網頁用戶端的公開協定；未修改的 CDM 或平台 DRM，裝置證明由它們自己產生；User-Agent 寫實際的瀏覽器家族與作業系統（版本號可以更新）；ESN 用服務給這類用戶端的字首，後段照這類用戶端的規則產生。不可以：假冒官方 App 的 App id、簽章、憑證、API 金鑰或端點身分；修改 CDM 或平台 DRM、竄改輸出、偽造 VMP 簽章；宣稱其他作業系統或瀏覽器；用其他裝置類型、特定型號或認證裝置的 ESN 字首；宣稱較高的安全等級、HDCP 等級或裝置能力；在 manifest 請求的 profiles 中，宣告這個平台網頁用戶端沒有的編碼能力。伺服器依身分給的解析度，播放器照單全收。原生平台照平台瀏覽器的公開協定，服務只接受官方 App 時判定不可行。 | review 檢查每個平台的程式碼：User-Agent 的瀏覽器家族與作業系統符合實際的 CDM 與建置目標。ESN 字首來自網站回應，程式碼沒有其他裝置類型的 ESN 字首常數。沒有修改 CDM 的程式碼，沒有宣稱安全等級、HDCP 或裝置能力的欄位。manifest 請求的 profiles 清單，每一項都在研究文件記錄的網頁用戶端 profiles 中。Linux 版（`src/msl.rs`）也照這幾項檢查 1 次。 | 各平台開發 |
| REQ-XPL-021 | 平台 DRM 路線與網頁 EME 路線只用平台的受保護播放管線。播放器不使用把解密後的樣本交回程式的 API，例如 Android `MediaDrm.CryptoSession` 的解密函式。播放器不讀回解密後的畫面或音訊。 | review 檢查程式碼：沒有呼叫交回解密樣本的 API，沒有從平台播放器讀取解碼後畫面或音訊的呼叫。 | 各平台開發 |
| REQ-XPL-022 | 每個平台都不取出、不印出、不儲存內容金鑰。log 不含 cookie、token、金鑰。 | 每個平台的 qa 報告附上搜尋結果：用 cookie 名稱、`eyJ`、`Bearer` 搜尋 log，0 筆結果。review 檢查沒有讀取或輸出金鑰的程式碼。 | 各平台開發 |
| REQ-XPL-023 | App 名稱、圖示、商店頁面與介面不使用任何服務的商標、logo 與品牌配色。服務名稱的純文字只用在來源標示與登入提示（REQ-MSV-062）。 | review 檢查每個平台的 App 名稱、圖示、商店頁面草稿與介面截圖。 | 各平台開發 |
| REQ-XPL-024 | 共用核心不含平台專用的程式碼。平台專用的部分放在各平台的目錄。 | 共用核心用 `cargo build --target <平台的目標>` 對每個已開發的平台建置成功。review 檢查共用核心沒有平台專用的條件編譯以外的平台程式碼。 | 各平台開發 |

## 3. Windows（路徑 B）

來源：lead 決定 124（`handoff/KICKOFF-lead.md`）與 `docs/platforms/windows/research.md` 8.2 節第 4～9 項。目標：Windows 版在使用者的 Windows 電腦（winni，Windows 11 x86_64）上能選片並播放 Netflix。

- 只走路徑 B：Media Foundation 加 PlayReady。路徑 A（Widevine CDM）與做法 C（內嵌瀏覽器）不做（決定 63）。T3-W 不做（決定 124）。
- 順序照 8.2 節。T3-P 通過前，只派 X1-windows-build 與 X1-windows-mfprobe（決定 61、124）。
- 在 Windows 電腦上的執行與實測由使用者做，qa 依使用者交回的 log 寫報告（決定 63 L4）。`tools/headless.sh` 不適用於 Windows。qa 只經 `ssh winni` 用唯讀指令。
- 會取 license 的項目先向 lead 申請 Netflix 租約，結束後歸還，確認 license 已釋放。
- 第 2 節的共通界線都適用。身分照 REQ-XPL-025：User-Agent 寫 Edge 與 Windows（L1）。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-XPL-030 | Windows 版的建置。在 Linux 交叉編譯 Windows 的執行檔。目標照 lead 決定 63 L3：先用 `x86_64-pc-windows-gnu` 與 mingw。mingw 建置不了必要的元件時，lead 請使用者確認 `cargo-xwin` 的授權，再改用 `x86_64-pc-windows-msvc`。改掉 `docs/platforms/windows/research.md` 5.2 節列出的 Linux 專用程式碼：設定與資料的資料夾用 `%APPDATA%` 與 `%LOCALAPPDATA%`，不用 `XDG_*` 與 `HOME`。訊號處理改用 `ctrlc`。不用 `libc` 的 `_exit`、`mmap`、`getrusage`。Linux 專用的部分用 `#[cfg(unix)]` 或 `#[cfg(target_os = "linux")]` 保留，Linux 版的行為不變。Windows 版沒有 Widevine CDM 的路徑：`cdm/shim.cpp` 不進 Windows 的建置。Windows 版遇到要 CDM 的內容時，不改用 libav（決定 54）。在 `browse` 中播放這種內容時，播放失敗，但程式不結束（UX-WIN-CDM-ERROR，lead 決定 149 補充）：stderr 印 1 行錯誤，畫面換成現在的錯誤畫面（REQ-UX-070 的開始失敗），錯誤畫面的文字說明這個平台不能播放這個內容。按返回或 `Esc`，回到開始播放前的畫面（REQ-BRW-024）。之後可以繼續選片，`Q` 照常結束。其他指令遇到要 CDM 的內容時，照舊印 1 行錯誤後結束，結束碼 1。平台專用的程式碼放在平台的目錄（REQ-XPL-024）。這個任務不送請求到任何服務。 | (1) 在 Linux 執行 Windows 目標的 `cargo build --release`：結束碼 0，產生 `omniplay.exe`。lead 在 issue 寫明完整的指令。(2) Linux 版的 `cargo build --release`、`cargo test`、`cargo clippy` 都通過，測試數和建置前相同。(3) `tools/headless.sh ./target/release/omniplay test-play 20` 播放 Sintel，結果和建置前相同。(4) 使用者在 winni 執行 `omniplay.exe --version`：印出版本，結束碼 0。執行時 SmartScreen 的警告用「其他資訊 > 仍要執行」通過，不關閉 SmartScreen、Smart App Control 或 Defender（REQ-XPL-020）。(5) 使用者在 winni 執行 1 次會寫設定的指令：設定檔在 `%APPDATA%` 下面。資料夾沒有 `.config` 與 `.local`。(6) review 檢查：Windows 的建置沒有 `libc::`、`std::os::unix`、`XDG_` 的呼叫。 (7) UX-WIN-CDM-ERROR：使用者在 Windows 電腦執行 `omniplay.exe browse --fake`，lead 在 issue 寫明完整的指令與假資料的位置。紀錄寫明電腦名稱與組建號碼（決定 149）。(7a) 從詳細頁播放 1 部片：5 秒內畫面出現錯誤畫面，有錯誤文字。stderr 有 1 行錯誤。之後等 10 秒，視窗仍在，程序沒有結束。(7b) 按 `Esc`：回到同一部片的詳細頁。再按 `Esc`：回到選片畫面，焦點與捲動位置和播放前相同。(7c) 從主打區或展開卡片直接播放：一樣出現錯誤畫面，按 `Esc` 回到選片畫面。(7d) 連續播放失敗 3 次後，程序仍在，畫面可以操作。按 `Q` 結束，結束碼 0。(7e) review 檢查：Windows 建置的 `browse` 播放路徑在 CDM 失敗時回傳錯誤，沒有呼叫 `std::process::exit`。Linux 版的行為不變，(2)、(3) 照常通過。 | X1-windows-build；(7) 是 UX-WIN-CDM-ERROR |
| REQ-XPL-031 | 路徑 B 的播放模組 `mfplay` 與探測程式（T2）。模組用 Media Engine（`IMFMediaEngine`）加 MSE（`IMFMediaSourceExtension`）送入加密的 fMP4 分段。DRM 用 Media Engine 的 EME（`IMFMediaKeys`，lead 決定 148）：`IMFMediaEngineClassFactory3::CreateMediaKeySystemAccess` 取得 `IMFMediaKeys2`，用 `CreateSession2(MF_MEDIAKEYSESSION_TYPE_TEMPORARY)` 建暫時工作階段，再用 `IMFMediaEngineEME::SetMediaKeys` 接到 Media Engine。不用 `IMFContentDecryptionModule`。解密與解碼都在系統的 PlayReady 受保護管線中，仍是決定 55 的路徑 B。key system 是 `com.microsoft.playready.recommendation`，電腦支援時用 `.3000`。畫面在 Media Engine 的交換鏈中，用 DirectComposition 顯示。探測程式播放 Microsoft 的公開 PlayReady 測試內容（https://test.playready.microsoft.com ），不送請求到串流服務。log 印 1 行 `[mfplay] license ok level=<SL2000 或 SL3000>` 或 `[mfplay] license error code=<錯誤碼>`。播放 10 秒後印 1 行 `[mfplay] size=<寬>x<高>`，數值來自 `IMFMediaEngine::GetNativeVideoSize`。log 不印 challenge、license 與金鑰的內容，只印長度。 | 使用者在 winni 執行探測程式，播放測試內容 60 秒，交回 log 與 1 張螢幕截圖。(1) 60 秒內出現畫面，截圖的影片區域不是全黑。受保護的畫面在截圖中是黑色時，改由使用者目視確認，記在 qa 報告。(2) log 有 `license ok level=` 與 `size=`。qa 報告記下安全等級與解析度。(3) log 用 `rg -i 'challenge|license' ` 搜尋，結果只有上面的 2 種行與長度，沒有 base64 或十六進位的內容。(4) review 檢查第 2 節與 REQ-XPL-032。 | X1-windows-mfprobe |
| REQ-XPL-032 | 路徑 B 的硬界線（`docs/platforms/windows/research.md` 1.5 節）。不用 `IMFMediaEngine::TransferVideoFrame` 讀畫面。不用 `IMFSourceReader` 讀加密內容。不把 PlayReady 的解密 MFT 輸出到本程序。本程序只拿交換鏈的控制代碼，不讀它的內容。音訊在受保護程序中解密、解碼、播放，PCM 不經過本程序。CDM 的工作階段只用 `MF_MEDIAKEYSESSION_TYPE_TEMPORARY`，不做離線下載。只拆 PlayReady 的外層封包，取出 challenge 與 HTTP 標頭，不解析 challenge 與 license 本體，不寫檔（lead 決定 155，依 #476 的稽核）。輸出保護的視窗用 `MF_MEDIA_ENGINE_OPM_HWND` 指定，不宣告 HDCP 等級。T3-P 的實測（#463，lead 決定 171）在這些界線下取得 license：key system `com.microsoft.playready.recommendation`，robustness 2000，安全等級 SL2000。log 只有 challenge 與 license 的長度（9706、1432 bytes）。X1-windows-play 照同一組設定，不提高 robustness 或安全等級。 | review 檢查 `mfplay` 與 X1-windows-play 的 diff。(1) `rg 'TransferVideoFrame|IMFSourceReader|PERSISTENT' ` 在 Windows 的程式碼是 0 筆結果。(2) challenge 與 license 的變數沒有寫檔或印出的呼叫。(3) 音訊沒有經過 `cpal` 或其他本程序的輸出。(4) X1-windows-play 的 key system 與 robustness 和 #463 相同。 | X1-windows-mfprobe、X1-windows-play |
| REQ-XPL-033 | T3-P：Netflix 是否把 PlayReady 的 license 發給本專案。前提是 REQ-XPL-031 通過。由使用者在 winni 執行，用 Netflix 租約。身分：User-Agent 寫 Edge 與 Windows（L1）。manifest 的 `drmType` 與 `drmVersion` 照 T1-E 記錄的值。profiles 只宣告路徑 B 實際支援，而且 T1-E 記錄到的項目。HDR 與 4K 不宣告，除非 lead 另外確認。ESN 用 T1-E 記錄的字首（REQ-XPL-025）。最多送 1 次 license 請求。停止條件：license 請求的結果是錯誤時，路徑 B 判定不可行。不重試，不改 User-Agent、profiles、ESN 或其他身分資訊，不改用路徑 A 或做法 C。Windows 研究停止，X1-windows-play 與 X1-windows-ui 不派。pm 在 roadmap 記錄這個結論，sa 刪除或修改 REQ-XPL-034、035。取得 license 時，播放 60 秒，再送 release。探測程式處理 `CTRL_BREAK`（X1-WIN-T3P-PROBE，lead 決定 151）：收到時，有 license 就先送 release，等回應或最多 10 秒，再結束。還沒送 license 請求時，不再送，直接結束。release 期間再收到 1 次 `CTRL_BREAK`，release 照樣做完。release 不算在「最多 1 次 license 請求」裡。實測時，取得 license 後在第 30～50 秒之間送 1 次 `CTRL_BREAK` 結束探測程式，驗證真正的釋放。誰送、怎麼送，lead 在 issue 寫明。TD-NFLEASE-WIN 的前置確認用 `--fake`，沒有真的 license，不能代替這項驗證。 | 使用者交回探測程式的 log，qa 寫 `docs/qa/X1-WIN-T3P.md`。(1) log 的 license 請求只有 1 次。(2) 報告記下結果：license，或錯誤碼與錯誤訊息。錯誤時，報告寫「路徑 B 不可行」，之後的 log 沒有第 2 次 license 請求。(3) 取得 license 時：報告記下安全等級（SL2000 或 SL3000）與 `size=` 的解析度。log 有 release，之後歸還租約。lead 確認 license 已釋放：接著在 Linux 播 1 集沒有 E123。(4) log 與報告沒有 cookie、token、license、ESN 的完整值（REQ-XPL-022）。 (5) `CTRL_BREAK`（X1-WIN-T3P-PROBE）：(5a) 實測前，在 home 用 `--fake` 執行探測程式（探測程式要有不連網的 `--fake` 模式），播放中送 `CTRL_BREAK`。log 有釋放的行，程序在 10 秒內結束。不送請求到任何服務。(5b) 實測取得 license 時：log 有 `CTRL_BREAK` 的接收行，之後有 `license released`，`license released` 早於結束的行。程序在送出後 10 秒內結束。(5c) 歸還租約後 10 分鐘內，lead 在 Linux 播 1 集 60 秒。log 的 `E123` 0 行。(5d) 實測沒有取得 license 時（錯誤或在請求前收到 `CTRL_BREAK`）：log 的 license 請求不超過 1 次，沒有 release 請求。(5e) review 檢查：Windows 建置有 `CTRL_BREAK` 的處理，處理後先走 release 再結束，沒有直接呼叫 `std::process::exit`。 | X1-WIN-T3P；程式部分 X1-WIN-T3P-PROBE |
| REQ-XPL-034 | Windows 版播放 Netflix。REQ-XPL-033 已取得 license（#463，lead 決定 171）。請求的參數照 #463 實測被接受的值，不改（決定 171 第 2 點）。唯一的例外是 profiles 加 1 項字幕格式（lead 決定 190 第 2 點）：manifest 的 `drmType` 是 `playready`，`drmVersion` 是 30。profiles 只宣告 5 項：`heaac-2-dash`、`heaac-2hq-dash`、`playready-h264hpl30-dash`、`playready-h264hpl31-dash`、`webvtt-lssdh-ios8`。第 5 項是字幕格式的宣告，不是身分資訊，本程式能解析與畫 WebVTT，在 REQ-XPL-025 的範圍內（決定 190 第 2 點）。加第 5 項後的實機驗證只送 1 次 license 請求。manifest 或 license 被拒時，不重試，不改其他項目，profiles 退回前 4 項，Windows 版字幕判定「目前不支援」，回報 lead（決定 190 第 3 點）。ESN 字首 `NFCDIE-03-`。`browserName` 是 `edgeoss`。User-Agent 是 Windows 上的 Edge（`Windows NT 10.0`，完整字串照 #463）。license 的 `challenge` 格式是 `soap`。key system `com.microsoft.playready.recommendation`，robustness 2000，安全等級 SL2000。這組宣告的是實際的作業系統、裝置類型與安全等級，在 REQ-XPL-025 的範圍內（決定 171 第 3 點）。改任何 1 項都是 1 次新的 license 嘗試，要 lead 另外決定。解析度：這組 profiles 的影片只有 432 與 540 兩種高度，選最高的 540（960×540）。更高的解析度要再宣告 profiles，不在本條（決定 171 第 4 點）。核心沿用 Linux 版的 manifest、MSL、進度回報（`events.rs`）。加密內容用 `mfplay` 播放。沒有加密訊號的內容可以用 libav（決定 59 補充 3、4）。播放結束、按返回、關閉視窗、程式結束時，核心送 stop 與 license release，Windows 層關閉 CDM 的工作階段。硬體情境重設（睡眠、換螢幕）時，Windows 層重建工作階段，核心重新取 license，從同一個位置繼續播放。重新取 license 是否占用新的播放名額 **[不確定]**，qa 依實測記錄。log 照 Linux 版印 license 取得、release、進度回報的行，另外印 `[mfplay] size=`。 | win-lead 在 home 用租約執行，驗收方法照 lead 決定 167（加密的片不截圖，用引擎統計判定畫面）。qa 依交回的 log 寫報告。(1) 選 1 集播放 5 分鐘：60 秒內出現畫面，log 有 license 取得、start、至少 1 次 keepAlive。(2) 按返回：log 有 stop 與 release。在 Netflix 網頁版的「繼續觀看」，這一集的進度在 5 分鐘 ±30 秒。(3) 播放中關閉視窗：log 有 stop 與 release，之後歸還租約。接著在 Linux 播 1 集沒有 E123。(4) 播放中讓電腦睡眠 30 秒再喚醒：30 秒內恢復播放，位置和睡眠前相差 10 秒以內。報告記下有沒有 E123。(5) log 搜尋 cookie 的值、`eyJ`、`Bearer`：0 筆結果（REQ-XPL-022）。只有 cookie 名稱、沒有值的 log 行不算（lead 裁定，#534）。(6) log 有 1 行 `license ok level=SL2000` 與 1 行 `size=960x540`。manifest 請求的 profiles 只有上面 5 項，`drmType` 是 `playready`。依決定 190 第 3 點退回前 4 項時，profiles 只有前 4 項，報告寫明字幕「目前不支援」。(7) review 檢查：`drmType`、`drmVersion`、ESN 字首、`browserName`、User-Agent、`challenge` 的值和 #463 相同。profiles 是 #463 的 4 項加 `webvtt-lssdh-ios8`，沒有其他差異。 | X1-windows-play、X1-WIN-NF-SUBS |
| REQ-XPL-035 | Windows 版的 UI 圖層、字幕與音軌。UI（eframe 與 wgpu）畫在影片圖層的上面，用 DirectComposition 疊合。UI 圖層用 premultiplied alpha。字幕沿用核心的 `subs` 與 `subs_render`，畫在 UI 圖層，不用 Media Engine 的文字軌。字幕的樣式與位置和 Linux 版相同。控制列、選片畫面、詳細頁的行為和 Linux 版相同。音軌切換：從目前的位置送入另一條音訊串流的分段。MSE 不允許換編碼時，重建 `SourceBuffer`。 | 使用者在 winni 用租約執行，交回 log 與螢幕截圖。(1) 開啟 1 集的中文字幕：截圖的字幕文字在影片上面，位置和 Linux 版相同（誤差在畫面高度的 5 % 以內）。影片區域在截圖中是黑色時，由使用者目視確認字幕疊在影片上。(2) 控制列顯示時，截圖的控制列在影片上面，影片沒有被蓋成黑色以外的底色。(3) 播放中切換音軌：3 秒內聽到新的語言，log 有切換的行，播放位置和切換前相差 2 秒以內。(4) 選片畫面選 1 部片，開詳細頁，播放，返回：每一步和 Linux 版的結果相同。 | X1-windows-ui |
| REQ-XPL-036 | 正式版的 GitHub Release 附上 Windows 執行檔（X1-WIN-AUTOUPDATE 的前提，lead 技術段落）。`tools/release.py promote` 把 CI windows job 建出的 `omniplay.exe` 改名成 `omniplay-windows-<版號>.exe`，附到 GitHub Release。另附 `SHA256SUMS`，內容含這個 exe 與 X1-WIN-PKG 的 zip。exe 來自同一個 tag commit 的 CI artifact，不在本機另外建。rc 不附。例外：tag commit 的 `.github/workflows/build.yml` 沒有 `v*` tag 觸發時，promote 不附 Windows 檔案，印 1 行 `windows assets skipped: <tag> predates tag-triggered CI`，其他照常出版。有觸發但找不到 artifact 時照樣停止。沒有手動略過的參數。v0.19.0 屬於這個例外，Windows 檔案從 0.20.0 開始附（lead 決定，#628 留言，TD-RELEASE-WIN-LEGACY）。只改 `tools/release.py` 與它的測試。 | (1) `tools/release.py` 的測試：promote 的上傳清單有 `omniplay-windows-<版號>.exe` 與 `SHA256SUMS`。rc 的上傳清單沒有這 2 個檔。(2) 測試：`SHA256SUMS` 有 exe 與 zip 各 1 行，雜湊和檔案內容相符。(3) 測試：CI artifact 的 commit 和 tag 的 commit 不同時，promote 停止並印出錯誤，不上傳。(4) v0.20.0 出版後，Release 頁面有這 2 個檔。用 `sha256sum -c SHA256SUMS` 檢查下載的檔，結果是 OK。(5) `tools/release.py` 的測試：tag commit 的 `build.yml` 沒有 `v*` 觸發時，上傳清單沒有 Windows 檔案，輸出有 `windows assets skipped:`，promote 的結束碼是 0。有觸發但沒有 artifact 時，照 (3) 停止。(6) v0.19.0 promote 的輸出有 `windows assets skipped: v0.19.0`，Release 頁面沒有 Windows 檔案。 | X1-WIN-RELEASE-EXE、TD-RELEASE-WIN-LEGACY |
| REQ-XPL-037 | Windows 版檢查新版（lead 技術段落第 1、2 點）。來源只有 `https://api.github.com/repos/omniplay-player/omniplay/releases/latest`，不帶 token，只看正式版。版號有 `-rc` 時不算新版。`browse` 啟動後在背景執行緒檢查，不擋啟動。最多每 24 小時 1 次。上次檢查時間存在 `settings.json` 的 `update_checked_at`。設定畫面有「檢查新版」開關，存在 `update_check`，預設開。關閉時不送請求。檢查失敗時只印 1 行 log，畫面不顯示錯誤。請求只送 GitHub 的 API 與 release 檔案網址。User-Agent 是 `omniplay/<版號>`。不送帳號、裝置或使用者資料。Linux 版第 1 版不檢查，也不顯示開關（lead 確認，2026-12-24）。每次檢查印 1 行 log：`[update] check current=<目前版號> latest=<最新版號> newer=<true 或 false>`，失敗時印 `[update] check failed`（lead 確認，2026-12-24）。 | (1) 單元測試：`0.19.0` 小於 `0.20.0`，`0.20.0` 小於 `0.20.1`，`0.21.0-rc.1` 不算新版，相同版號不算新版。(2) 單元測試：上次檢查在 24 小時內時不送請求，超過 24 小時才送。(3) 單元測試：`update_check` 是關閉時不送請求。(4) 單元測試：請求失敗時印 1 行 `[update] check failed`，不回傳錯誤給畫面。(5) 單元測試：請求的 User-Agent 是 `omniplay/<版號>`，網址只有上面的 API 與 release 檔案網址，沒有 token 或其他 header 值。(6) Linux 版的 `browse --fake` 啟動：log 沒有 `[update]`。 | X1-WIN-AUTOUPDATE |
| REQ-XPL-038 | Windows 版下載與比對新版（lead 技術段落第 3、4 點）。有新版時，選片畫面顯示 1 行通知與按鍵提示。使用者按下才下載，不自動下載，不自動安裝。下載 `omniplay-windows-<版號>.exe` 與 `SHA256SUMS`，存到 `%LOCALAPPDATA%\omniplay\update\`。下載在背景執行，可以繼續選片與播放。用 `sha2` 比對 exe 的雜湊和 `SHA256SUMS` 的值。不符時刪掉下載的檔，畫面顯示更新失敗。`SHA256SUMS` 和 exe 來自同一個 release，只能防下載損壞，不能防 release 被竄改。簽章驗證另開任務，第 1 版不做。PR 內文寫明這個限制。不新增相依套件，用現有的 `ureq`、`serde_json`、`sha2`。log 印 `[update] download ok=<true 或 false>`（lead 確認，2026-12-24）。 | (1) 單元測試：雜湊相符時保留檔案。雜湊不符時刪掉 exe 與 `SHA256SUMS`，回傳失敗。(2) 單元測試：`SHA256SUMS` 沒有這個 exe 的行時，判定失敗並刪檔。(3) CI windows job 用本機檔案當假的 release JSON 與檔案，不連網，跑完整的流程：檢查、下載、比對、改名（REQ-XPL-039）。流程通過。另跑 1 次雜湊不符的情況：下載資料夾沒有留下 exe。(4) 沒有新版時，選片畫面沒有通知。(5) PR 內文有雜湊只防下載損壞的說明。 | X1-WIN-AUTOUPDATE |
| REQ-XPL-039 | Windows 版替換執行檔（lead 技術段落第 5、6 點）。正在執行的 exe 不能覆寫。比對通過後，播放器把目前的 `omniplay.exe` 改名成 `omniplay.exe.old`，把新檔放到原位，再提示使用者重新啟動。下次啟動時刪掉 `omniplay.exe.old`。改名失敗時（例如資料夾沒有寫入權限），畫面顯示手動更新的說明，不要求管理員權限。播放中不替換：下載完成時正在播放，等回到選片畫面才替換。不關閉、不繞過 SmartScreen、Smart App Control、Defender（REQ-XPL-020）。不寫登錄檔，不建排程工作或服務。替換的程式放在 `src/platform/windows/`，其他程式放在 `src/update.rs`。log 印 `[update] replace ok=<true 或 false>`（lead 確認，2026-12-24）。 | (1) CI windows job 的假 release 流程（REQ-XPL-038 驗收 (3)）：改名後原位是新檔，`omniplay.exe.old` 存在。再啟動 1 次，`.old` 已刪除。(2) 單元測試：資料夾唯讀時改名失敗，原本的 `omniplay.exe` 不變，回傳顯示手動更新說明的結果。(3) 單元測試：播放中收到下載完成，不替換。回到選片畫面後才替換。(4) review 檢查：程式沒有呼叫登錄檔、排程工作、服務的 API，沒有要求管理員權限。(5) win-lead 在 home 實機做 1 次，時間在 17:00～22:00 以外：從舊的正式版更新到目前的正式版。重新啟動後 `omniplay --version` 是新版，`omniplay.exe.old` 已刪除。qa 依交回的 log 寫報告。 | X1-WIN-AUTOUPDATE |

## 決定紀錄

| 項目 | 決定 | 來源 |
|---|---|---|
| 平台 DRM 的硬界線 | 加密影片只走 CDM `DecryptAndDecodeFrame` 或平台的受保護播放管線。不用交回解密樣本的 API。不偽造身分，license 伺服器拒絕時判定不可行。AGENTS.md 已改 | lead 決定 55 |
| 網頁用戶端身分 | 現有 Linux 路線（Linux 上的 Chrome User-Agent、網站給的 ESN 字首、未修改的 Chrome Widevine CDM，L3）不算偽造身分。服務依這個身分給的條件照單全收。Linux 版的 manifest profiles 已由 lead 核對，在範圍內。可以與不可以的範圍見 REQ-XPL-025 | lead 決定 56 |
| 平台 id 與研究範本 | 依 `docs/platforms/plan.md` 第 5 節 | lead |
| Windows 移植 | 只走路徑 B（Media Foundation 加 PlayReady）。順序照研究 8.2 節。T3-P 被拒時 Windows 判定不可行，不重試，不改身分。T3-W 不做。實測由使用者在 winni 做（REQ-XPL-030～035） | lead 決定 63、124 |
| Windows 版 browse 的 CDM 播放失敗 | `browse` 中播放要 CDM 的內容時，錯誤顯示在畫面上，程式不結束，可以回到選片畫面。其他指令仍印 1 行錯誤後結束。優先順序低，不擋 0.8.0 與 0.9.0 | lead 決定 149 補充（`wt/lead-build/home-149-pm.md` 第 2 點），pm `wt/lead-build/ux-win-cdm-error-pm-sa.md` |
| Windows 版的字幕格式 | REQ-XPL-034 的 profiles 加 `webvtt-lssdh-ios8`，變成 5 項。其他請求內容不變。實機驗證只送 1 次 license 請求，被拒時退回 4 項，字幕判定目前不支援 | lead 決定 190 第 2、3 點 |
| Windows 版自動更新 | 正式版的 Release 附 `omniplay-windows-<版號>.exe` 與 `SHA256SUMS`（X1-WIN-RELEASE-EXE）。程式只查 GitHub 的 latest release，每 24 小時最多 1 次，可以關閉。使用者按下才下載，比對雜湊，改名替換，重新啟動後刪舊檔。不要求管理員權限，不繞過 SmartScreen。第 1 版不做簽章驗證（REQ-XPL-036～039） | lead 技術段落（X1-WIN-AUTOUPDATE） |
| Windows 檔案的舊 tag 例外 | tag commit 的 workflow 沒有 `v*` tag 觸發時，promote 不附 Windows 檔案，其他照常。v0.19.0 不附，REQ-XPL-036 (4) 改在 v0.20.0 驗（TD-RELEASE-WIN-LEGACY） | lead（#628 留言） |

## 待決定

| 項目 | 問題 | 決定者 |
|---|---|---|
| 研究順序 | 依使用者的裝置與用戶數排序。 | pm |
| 實測裝置 | 每個平台要哪些真實裝置與開發者帳號。 | coordinator 轉使用者 |
