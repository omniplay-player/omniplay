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
| REQ-XPL-025 | 播放器可以用服務網頁用戶端的身分連線：網頁用戶端的協定、User-Agent、網站給的 ESN 前綴，與這個平台上真實的 CDM。條件有 3 個：(1) User-Agent 的作業系統和實際執行的平台相同；(2) ESN 前綴取自網站回應，不寫死其他裝置類型的前綴；(3) 要求的串流規格不超過網頁用戶端在這個平台上能取得的規格。播放器不假冒官方 App、其他裝置類型、特定裝置型號或認證裝置。 | review 檢查程式碼：User-Agent 的作業系統欄位符合建置的目標平台。ESN 前綴來自網站回應，程式碼沒有其他裝置類型的 ESN 前綴常數。要求的串流規格清單和研究文件記錄的網頁用戶端規格相同。Linux 版（`src/msl.rs`）也照這 3 項檢查 1 次。 | 各平台開發 |
| REQ-XPL-021 | 平台 DRM 路線與網頁 EME 路線只用平台的受保護播放管線。播放器不使用把解密後的樣本交回程式的 API，例如 Android `MediaDrm.CryptoSession` 的解密函式。播放器不讀回解密後的畫面或音訊。 | review 檢查程式碼：沒有呼叫交回解密樣本的 API，沒有從平台播放器讀取解碼後畫面或音訊的呼叫。 | 各平台開發 |
| REQ-XPL-022 | 每個平台都不取出、不印出、不儲存內容金鑰。log 不含 cookie、token、金鑰。 | 每個平台的 qa 報告附上搜尋結果：用 cookie 名稱、`eyJ`、`Bearer` 搜尋 log，0 筆結果。review 檢查沒有讀取或輸出金鑰的程式碼。 | 各平台開發 |
| REQ-XPL-023 | App 名稱、圖示、商店頁面與介面不使用任何服務的商標、logo 與品牌配色。服務名稱的純文字只用在來源標示與登入提示（REQ-MSV-062）。 | review 檢查每個平台的 App 名稱、圖示、商店頁面草稿與介面截圖。 | 各平台開發 |
| REQ-XPL-024 | 共用核心不含平台專用的程式碼。平台專用的部分放在各平台的目錄。 | 共用核心用 `cargo build --target <平台的目標>` 對每個已開發的平台建置成功。review 檢查共用核心沒有平台專用的條件編譯以外的平台程式碼。 | 各平台開發 |

## 決定紀錄

| 項目 | 決定 | 來源 |
|---|---|---|
| 平台 DRM 的硬界線 | 加密影片只走 CDM `DecryptAndDecodeFrame` 或平台的受保護播放管線。不用交回解密樣本的 API。不偽造身分，license 伺服器拒絕時判定不可行。AGENTS.md 已改 | lead 決定 55 |
| 網頁用戶端身分 | 用網頁用戶端的協定與平台上真實的 CDM，不算偽造身分。現有 Linux 版（Chrome 的 User-Agent、網站給的 ESN 前綴、Chrome 的 Widevine CDM）在範圍內。假冒官方 App、其他裝置類型、特定裝置型號、認證裝置，或為了更高規格改用其他平台的身分，算偽造身分。理由：網頁用戶端的身分和實際的安全等級一致，服務看到的就是真實的條件。待 lead 確認 | coordinator 提問、sa 解釋 |
| 平台 id 與研究範本 | 依 `docs/platforms/plan.md` 第 5 節 | lead |

## 待決定

| 項目 | 問題 | 決定者 |
|---|---|---|
| 研究順序 | 依使用者的裝置與用戶數排序。 | pm |
| 實測裝置 | 每個平台要哪些真實裝置與開發者帳號。 | coordinator 轉使用者 |
