# 多服務需求（Disney+ 與合併選片畫面）

本文件寫出多服務與設定檔選擇的需求，每條都可驗收。來源是 coordinator 轉達的使用者需求（2026-12-14）與 `tasks/backlog.md` 的 D0、M1～M6、P0、P1 列。版本是 0.4.0。用詞與條目格式和 `docs/requirements/player.md` 相同。

## 前提

- D0 研究結果決定 Disney+ 播放與 Disney+ 目錄是否可行。D0 判定某一項不可行時，pm 依結論刪除或修改對應條目。
- Disney+ 播放的任務依 lead 決定 59 拆成 D1-HLS、D1-LOGIN、D1-CATALOG、D1-PLAY、D1-PROFILE，見第 2 節。
- 含 Netflix 或 Disney+ 的驗收只由 qa 執行。播放前向 lead 申請這個服務的租約。
- 能用注入驗收的項目，必做驗收用注入。真實帳號的項目寫成選做，或依 `docs/workflow/release.md`「自主出版」處理。
- 開視窗或出聲音的驗收一律用主 tree 的 `tools/headless.sh <指令>` 執行。截圖用程式內部輸出的畫面。
- 本文件的 `nfview` 路徑與指令，在 TD-RENAME 之後讀成 omniplay 的名稱（`docs/requirements/cli.md` 第 6 節）。例如服務設定檔是 `~/.config/omniplay/services.json`，目錄快取在 `~/.cache/omniplay/catalog/`。
- 技術做法見 `docs/multiservice/plan.md`。第 7 節定了設定檔與目錄快取的位置與內容。
- 服務 id、log 欄位、注入變數、重新登入的輸入方式依 `docs/multiservice/plan.md` 第 9 節。服務 id 是 `netflix` 與 `disney`，log 欄位是 `service=<服務 id>`。

## 用詞

| 詞 | 意思 |
|---|---|
| 服務 | 提供影片的串流服務。目前是 Netflix 與 Disney+ |
| 已加入的服務 | 使用者在選片畫面保留的服務。移除的服務不算 |
| 服務設定檔 | `$XDG_CONFIG_HOME/omniplay/services.json`。沒有設定 `XDG_CONFIG_HOME` 時，用 `~/.config/omniplay/services.json`（REQ-CLI-054） |
| 選片畫面 | `nfview browse` 的首頁、搜尋頁與詳細頁 |
| 來源標示 | 寫出片子屬於哪個服務的純文字，例如「Netflix」「Disney+」。片名旁的標籤與首頁分區的標題都是來源標示 |
| 登入提示 | 和服務登入有關的提示，例如「請重新登入 Netflix」 |
| 登入資料 | 播放器連線到服務用的 cookie 或 token。存在本機設定目錄，播放器以外的程序不讀 |
| 登入失效 | 服務拒絕目前的登入資料，例如 cookie 過期 |
| 目錄快取 | `$XDG_CACHE_HOME/omniplay/catalog/<服務>/<設定檔 id 的雜湊>/home.json`。內容是最後一次成功取得的首頁，用來在登入失效時列出片子 |
| 設定檔 | 服務帳號下的使用者設定檔（profile），例如網頁版「誰在看？」畫面的項目。每個設定檔屬於 1 個服務 |
| 設定檔選單 | 選擇設定檔的 GUI 畫面與選單，多服務共用 |

## 1. Disney+ 研究

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-DSN-001 | 研究文件回答 8 個問題：(1) 登入與 token 的取得、更新、失效；(2) HLS（m3u8）串流格式與分段的取得方式；(3) cbcs 加密能否只走 CDM `DecryptAndDecodeFrame`，engine 要改哪些部分；(4) license 請求的格式與 release；(5) Linux 上 Widevine L3 的最高解析度；(6) 目錄 API（首頁、詳細、季與集、搜尋、繼續觀看、海報）；(7) 同時播放名額與錯誤碼；(8) 設定檔 API：列出、切換、PIN 鎖。 | 檢查研究文件（位置由 lead 定，建議 `docs/disney/research.md`）。8 項各有結論（可行、不可行、要實測）與來源。 | D0 |
| REQ-DSN-002 | 研究文件列出不可行或風險高的項目，每項有替代做法。研究文件也列出要使用者帳號實測的項目與步驟。 | 檢查研究文件。結論是「不可行」或「要實測」的每一項都有替代做法或實測步驟。 | D0 |
| REQ-DSN-003 | 研究只讀公開文件與開源程式。研究期間不送請求到 Disney+，不登入，不取出金鑰。研究文件沒有 token、cookie 或金鑰的實際值。 | review 檢查研究文件與 D0 的 commit。沒有違反 AGENTS.md 硬界線的做法。用 `rg 'eyJ|Bearer [A-Za-z0-9]'` 搜尋研究文件，0 筆結果。`sttc_lint` 0 finding。 | D0 |

## 2. Disney+ 播放

研究結果是 `docs/disney/research.md`（D0）。任務依 lead 決定 59 拆成 D1-HLS、D1-LOGIN、D1-CATALOG、D1-PLAY、D1-PROFILE。任務名稱是暫定，T1、T2 實測後由 lead 定案。D1-PROFILE 的條目在第 10 節。

D1 的共同條件（lead 決定 59）：

- 只支援無廣告方案。廣告方案不播放，不跳過廣告。
- 身分宣告 Linux 上的 Chrome，見 REQ-MSV-064。
- 服務只給 480p 時照樣接受，不改宣告的作業系統或裝置。

### 2.1 HLS 與 cbcs

這些條目不需要帳號。測試只用公開測試內容與 `tests/fixtures/hls/` 的假播放清單。公開測試內容有 2 組（lead 決定 59、60），登錄在 `src/testcontent.rs`：

- Angel One：HLS `cenc`，前 2 個分段沒有加密（clear lead），有 `EXT-X-DISCONTINUITY` 與 WebVTT 字幕。license 用 Widevine 的公開測試伺服器。
- Axinom Multi-DRM CBCS：HLS `cbcs`，多金鑰，分段用 `EXT-X-BYTERANGE`。license 要帶公開的測試 token。

開發指令是 `test-hls <cenc|cbcs> [秒數]`，一律加 `tools/headless.sh` 字首執行。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-DSN-020 | 播放器解析 HLS 主播放清單與各軌播放清單。主播放清單讀 `EXT-X-STREAM-INF`、`EXT-X-MEDIA`、`EXT-X-SESSION-KEY`。各軌播放清單讀 `EXT-X-MAP`、`EXTINF`、`EXT-X-KEY`、`EXT-X-BYTERANGE`、`EXT-X-DISCONTINUITY`。 | `cargo test` 用 `tests/fixtures/hls/` 的假播放清單檢查：影片變體、音軌、字幕軌的數量與屬性和假檔案相同。分段數量、時間總和、`EXT-X-BYTERANGE` 的位移和長度和假檔案相同。從 `EXT-X-SESSION-KEY` 取出的 PSSH 和假檔案的 base64 相同。 | D1-HLS |
| REQ-DSN-021 | 播放器只選 `avc1` 的影片軌與 AAC 音訊軌。影片選解析度上限以內最高的變體。其他編碼的軌略過，不算錯誤。 | `cargo test` 用含 `avc1`、`hvc1`、AAC、`ec-3` 的假主播放清單檢查：選到的影片是上限以內最高的 `avc1` 變體，音訊是 AAC。把上限改成 854×480 再檢查 1 次，選到 480p 的變體。 | D1-HLS |
| REQ-DSN-022 | 播放器依 `EXT-X-KEY` 與 `EXT-X-SESSION-KEY` 判定加密方式。`SAMPLE-AES-CTR` 是 `cenc`。`SAMPLE-AES` 加 Widevine 的 `KEYFORMAT` 是 `cbcs`。這 2 種走 CDM `DecryptAndDecodeFrame`。`AES-128`、沒有 Widevine `KEYFORMAT` 的 `SAMPLE-AES`、ClearKey 判定「不支援」，不播放。只有 FairPlay `skd://` 的 `SAMPLE-AES` 在 Linux 沒有可用的 DRM，所以不支援。在 Apple 平台上，它經 AVContentKeySession 處理，不受本條目限制（lead 決定 62）。每條軌各自判斷加密（lead 決定 59 補充 4）。影片軌有加密訊號時，影片只走 `DecryptAndDecodeFrame`。開頭沒有加密的分段（clear lead）也走 CDM（lead 決定 54）。音軌有加密訊號時，用 CDM `Decrypt` 解密再用 libav 解碼。音軌沒有加密訊號時，直接用 libav 解碼。 | `cargo test` 用 6 個假播放清單檢查判定結果：`cenc`、`cbcs`、`AES-128`、只有 FairPlay 的 `SAMPLE-AES`、ClearKey、影片加密而音軌不加密。前 2 個是加密路徑，中間 3 個是「不支援」。最後 1 個的影片走 `DecryptAndDecodeFrame`，音軌走 libav。再用 Angel One 的主播放清單與分段清單做假檔案，判定結果是 `cenc`，前 2 個分段也走加密路徑。review 檢查程式碼：沒有自己處理金鑰的程式。 | D1-HLS |
| REQ-DSN-023 | engine 播放分段清單的軌：下載 init 分段與各分段，支援 `EXT-X-BYTERANGE`。跳轉表由 `EXTINF` 的時間建立，跳轉目標是分段開頭。遇到 `EXT-X-DISCONTINUITY` 時，時間軸連續。 | 執行 `tools/headless.sh ./target/release/omniplay test-hls cenc 60`（Angel One）。10 秒內出現畫面與聲音。往前與往後各跳轉 2 次，log 的跳轉位置都是分段開頭。播放 60 秒，log 沒有解碼錯誤。log 的影片時間在 clear lead 與加密分段的交界處遞增，沒有回到 0。再執行 `tools/headless.sh ./target/release/omniplay test-hls cbcs 60`（Axinom），10 秒內出現畫面，log 的分段請求用 HTTP Range。`cargo test` 用含 `EXT-X-DISCONTINUITY` 的假播放清單檢查：分段的開始時間遞增，沒有回到 0。 | D1-HLS |
| REQ-DSN-024 | 現有 `cbcs` 路徑用 Axinom 的 Multi-DRM CBCS 測試內容驗證（研究文件 T5）。影片只走 `DecryptAndDecodeFrame`。CDM 拒絕 `cbcs` 時，判定 `cbcs` 串流不可行，不改用只解密的路徑。Axinom 的測試 token 登錄在 `src/testcontent.rs`，不寫進 log。license 請求只送到 Axinom 的測試伺服器。 | 執行 `tools/headless.sh ./target/release/omniplay test-hls cbcs 60`。60 秒內有畫面，log 沒有 `DecryptAndDecodeFrame status` 錯誤。用 token 的前 16 個字元搜尋 log，0 筆結果。review 檢查程式碼：license 網址只有 Axinom 的測試伺服器，沒有只解密的影片路徑。如果 CDM 拒絕，PR 寫明結果，lead 依研究文件第 3.3 節處理。 | D1-HLS |
| REQ-DSN-025 | 播放器下載 `SUBTITLES` 群組的分段，合併後交給現有的 WebVTT 解析器。合併時去掉重複的 cue。字幕時間依 `X-TIMESTAMP-MAP` 換算。 | 執行 `tools/headless.sh ./target/release/omniplay test-hls cenc 60`，用 `NFVIEW_UI_SCRIPT` 開啟 Angel One 的 1 條字幕。log 的字幕軌數量是 4，30 秒內畫面出現字幕。`cargo test` 用 Angel One 的 3 個 WebVTT 分段做假檔案檢查：合併後的 cue 數量是去掉重複後的數量。時間、設定與文字都相同的 cue 只算 1 個，因為 Angel One 把跨分段邊界的 cue 在 2 個分段各寫 1 次（PR #141 review 備註 1）。時間依 `X-TIMESTAMP-MAP` 換算後和假資料相同。研究文件 T4 確認字幕不是 WebVTT 時，本條目由 lead 改派新的字幕任務。 | D1-HLS |

### 2.2 登入

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-DSN-030 | `omniplay login disney` 用瀏覽器輔助登入（lead 決定 182、補充、補充 2，`docs/triage/DEF-DSN-PASSWORD-LOGIN.md` 7.2 節）。終端機輸入密碼的登入拿掉：網頁版的登入要 reCAPTCHA Enterprise，在終端機產生它等於繞過機器人檢查。email 驗證碼也不做。(1) 程式產生自己的 PKCE（`code_verifier` 與 `code_challenge`）與 `state`，組成授權網址，參數照網頁版。(2) 開瀏覽器（lead 決定 182 補充 2）：有 `--cdp <host:port>` 時，經 CDP 在現有的 Chrome 開 1 個新分頁，載入授權網址。沒有時，啟動系統的 Chrome 或 Chromium，用 omniplay 自己的 profile 目錄與 `--remote-debugging-pipe`。這是使用者登入用的視窗，依 `handoff/CREDENTIALS.md` 的例外開在使用者桌面。使用者只在這個視窗登入，reCAPTCHA 由瀏覽器處理。(3) 讀結果：程式用 CDP 監看這個分頁的導覽。網址變成 `www.disneyplus.com/identity/login/passkey`，而且有 `code` 時，在記憶體中取出 `code` 與 `state`，關閉這個分頁。這個頁面沒有 omniplay 的 `code_verifier`，換不到 token，不會用掉 `code`。中間經過的其他網址（例如 `login.disney.com` 的中繼頁）不處理。只監看自己開的分頁，不讀 cookie、storage、頁面內容或其他分頁。omniplay 自己啟動的瀏覽器，取得 `code` 後一起結束。用 `--cdp` 連現有的 Chrome 時，只關自己開的分頁，不結束瀏覽器（決定 182 補充 2 第 6 點）。(4) 備援：找不到瀏覽器、CDP 連不上，或 5 分鐘內沒有取得 `code` 時，改成貼網址。終端機印出授權網址，使用者在自己的瀏覽器登入，再把登入後的網址貼回終端機。輸入時不顯示字元。程式只在記憶體中解析這個網址。(5) 檢查：網址的主機不是 `www.disneyplus.com`、沒有 `code`、或 `state` 和 (1) 不同時，不送請求，顯示原因，結束碼不是 0。(6) 換 token：用 `code` 與 `code_verifier` 向 `login.disney.com/token` 換 token（`grant_type=authorization_code`）。成功時，才把登入資料寫到設定目錄下的 Disney+ 子目錄，檔案權限 0600，目錄權限 0700。之後的換新照 DEF-DSN-IDENTITY-REFRESH 的方式（REQ-DSN-031）。失敗時，不改登入資料檔，顯示 HTTP 狀態與錯誤碼（不印值），結束碼不是 0。只用網頁版註冊的 `redirect_uri` 與 `client_id`，不改用 `localhost` 或其他用戶端的值（決定 56）。不送 `POST /device/authorize`（決定 182 第 4 點）。任何時候都不印出、不記錄 `code`、`code_verifier`、token 與轉址後的網址。讀結果的是 omniplay 程式，agent 不讀、不轉述這些值。不從命令列參數或環境變數接受網址或 token。log 只印 `[disney] login browser step=<open、code 或 token> ok=<0 或 1>`，改成貼網址時另印 1 行 `[disney] login browser fallback=<no-browser、cdp 或 timeout>`。`--from-browser` 保留，當作第 2 種方法（REQ-DSN-032）。開發測試只用假的 CDP 端點與假的 HTTP 回應，不連 Disney+。 | `cargo test` 用假的 CDP 端點與假的 HTTP 回應檢查：(1) 授權網址有 `code_challenge`、`state`，每次執行的 `state` 不同。(2) 假 CDP 依序送出 `login.disney.com` 中繼頁與 `www.disneyplus.com/identity/login/passkey?code=...&state=...` 的導覽：只在第 2 個網址取出 `code`，關閉這個分頁，送 1 次換 token 的請求。用 `--cdp` 時，沒有結束瀏覽器的指令。omniplay 自己啟動的瀏覽器，程序在取得 `code` 後結束。log 依序有 `step=open ok=1`、`step=code ok=1`、`step=token ok=1`。(3) 假 CDP 送出另一個分頁的導覽，網址也有 `code`：不處理。(4) review 與測試檢查：程式送的 CDP 指令只有開分頁、監看導覽、關分頁，沒有讀 cookie、storage 或頁面內容的指令。(5) CDP 連不上、找不到瀏覽器、逾時（測試把時間縮短）：各自改成貼網址，log 有對應的 `fallback=`。(6) 貼上的網址 `state` 不同、沒有 `code`、主機不同：各自沒有送請求，結束碼不是 0，登入資料檔沒有改變。(7) 換 token 成功：登入資料檔的內容是假回應的 token，權限 0600，目錄 0700。換 token 的請求有 `grant_type=authorization_code` 與同一個 `code_verifier`。(8) 換 token 失敗：登入資料檔沒有改變，stderr 有 HTTP 狀態，結束碼不是 0。(9) 用假 `code`、假 token 與轉址網址搜尋 stdout、stderr 與 log，0 筆結果。review 檢查程式碼：沒有讀取密碼的程式。沒有讀取網址或 token 的參數或環境變數。沒有送 `device/authorize`。選做：使用者用真實帳號登入 1 次（有 `--cdp` 與沒有各 1 次），qa 接著播放 1 部片成功。 | D1-LOGIN；瀏覽器輔助登入是 DEF-DSN-PASSWORD-LOGIN |
| REQ-DSN-031 | access token 過期時，播放器用 refresh token 取得新的 token，再送原本的請求，並覆寫登入資料檔。refresh 失敗時，結果是登入失效，走 REQ-MSV-040、041 的流程，不當機。 | `cargo test` 用假的 HTTP 回應檢查：access token 過期時送 1 次 refresh，登入資料檔換成新 token，原本的請求成功。refresh 回傳錯誤時，結果是「登入失效」。 | D1-LOGIN |
| REQ-DSN-032 | `omniplay login disney --from-browser` 讓使用者貼上網頁版 SDK 的 refresh token（lead 決定 78、83）。值是 localStorage 的 `__bam_sdk_access--disney-svod-3d9324fc_prod` 鍵的 `context.refreshToken` 欄位。使用者先在 Chrome 登入網頁版，自己從 DevTools 複製值，在終端機貼上。輸入時不顯示字元。只接受 refresh token 的值。輸入的開頭是 `{` 時，不送請求，提示只貼 `context.refreshToken` 欄位的值。不接受 cookie，也不從命令列參數或環境變數接受 token。程式立刻用 refresh token 換 1 次 token。成功時，才把登入資料寫到 REQ-DSN-030 的檔案（0600，目錄 0700）。失敗時，不改登入資料檔，顯示原因，結束碼不是 0。refresh 請求用網頁用戶端的 header 與 UA（lead 決定 56），不送 cookie。之後的換新照 REQ-DSN-031。任何時候都不印出、不記錄 token 的值。 | `cargo test` 用假的 HTTP 回應檢查 3 種情況。(1) 換 token 成功：登入資料檔的內容是假回應的 token，權限 0600，目錄 0700。(2) 換 token 回傳錯誤：登入資料檔不存在，或和執行前相同（`stat` 的修改時間不變）；訊息寫出原因；結束碼不是 0。(3) 輸入空白、輸入的開頭是 `{`：不送請求，結果同 (2)。用假 token 搜尋 stdout、stderr 與 log，0 筆結果。`cargo test` 也檢查 refresh 請求：沒有 `Cookie` header，UA 是 Linux 的 Chrome。review 檢查程式碼：終端機輸入關閉回顯，沒有讀取 token 的參數或環境變數。帳號實測：使用者貼上 1 次，qa 接著播放 1 部片成功。通過時，REQ-DSN-030 的帳號實測也算通過。服務拒絕 refresh 時，qa 記錄回應的狀態碼與錯誤代碼，不記錄 token，lead 依決定 78 第 8 點處理。錯誤碼是 `invalid_grant` 時，先照 REQ-DSN-033 重新複製 1 次再判定。 | D1-LOGIN-BROWSER |
| REQ-DSN-033 | `docs/usage.md` 2.1 節說明 `--from-browser` 的步驟（lead 決定 81、83）：用無痕視窗登入網頁版、選設定檔、到首頁。在 DevTools 的 Console 執行 1 行指令，複製 `__bam_sdk_access--disney-svod-3d9324fc_prod` 鍵的 `context.refreshToken` 欄位。指令只回傳 `context.accessTokenType`，不在畫面顯示 token 的值。結果是 `"Account"` 才貼到終端機。文件寫明 6 件事：(1) 複製後馬上貼上，複製後不要重新整理或繼續使用網頁版，以免 token 輪替。(2) 貼上成功後關閉無痕視窗，不要按登出。(3) 失敗訊息有 `invalid_grant` 時，回網頁版重新整理，再複製 1 次。(4) token 的值不要截圖、不要貼到其他地方。(5) 網頁版的 token 換新後，網頁版可能要重新登入。(6) 第 1 種方法是 `omniplay login disney`（瀏覽器輔助登入，REQ-DSN-030），`--from-browser` 是第 2 種。終端機的密碼登入已經拿掉（lead 決定 182）。文件與範例不含任何 token 的值。 | `rg -n -- --from-browser docs/usage.md` 有結果。review 檢查文件：有 localStorage 的鍵名 `__bam_sdk_access--disney-svod-3d9324fc_prod` 與 `context.refreshToken` 欄位、只回傳 `accessTokenType` 的 Console 指令、`"Account"` 的確認、6 件注意事項。範例只用 `<refresh token>` 這類佔位文字。`omniplay login --help` 列出 `--from-browser`。 | D1-LOGIN-IDENTITY |

### 2.3 目錄

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-DSN-040 | Disney+ 的目錄接到 TD-MULTISRC 的 `Source`：首頁各排、詳細頁、季與集、搜尋、繼續觀看、海報。範圍依研究文件第 6 節。 | `cargo test` 用假的 HTTP 回應檢查 6 種請求：回傳的片名、id、排名、季與集的數量和假回應相同。海報網址不含 token。選做：qa 用真實帳號執行選片畫面，Disney+ 分區前 3 排和網頁版相同（REQ-MSV-001）。 | D1-CATALOG |
| REQ-DSN-041 | Disney+ 讀回觀看進度（使用者需求 `handoff/USER-DSN-PROGRESS-READ.md`，研究 `docs/disney/research-progress.md`，qa `docs/qa/NF-OBS-DSN-1221.md` 第 28 項 O1～O4，lead 決定 146 第 4 點）。送出進度已經完成（REQ-DSN-016），本條只做讀回。介面已經和 Netflix 共用，本條只補 Disney+ 的資料。(1) 詳細頁的接續播放：電影的書籤用 `getPage` 的 `data.page.personalization.userState.progress`。影集的目前這一集：`data.page.actions[]` 中 `type` 是 `playback`、`options[].type` 是 `resume` 的動作（O1），它的 `deeplinkId` 對到集清單中的那一集。季用 `episodes` 容器的 `focus.seasonId`，集用 `focus.itemId`（O2）。播放鍵的文字照 REQ-UX-011。集名列照 REQ-UX-067：有了目前這一集的資料，Disney+ 也顯示「第 N 季第 M 集：集名」。按播放鍵從書籤開始播放，和 Netflix 用同一套規則。(2) 集的進度：每次取得 1 季的集（`getSeason` 照舊，lead 決定 146 第 4 點），用這些集的 `personalization.pid` 送 1 次 `POST userState`（本文 `pids`），讀回應的 `data.entityStates.<pid>.progress`（O3）。網頁版開詳細頁與換季時都送這個請求（O3），不是網頁版沒有的請求種類（決定 74）。沒有任何 pid 時不送。回應不放進目錄快取檔，每次開詳細頁重新取。集清單的進度條與已看照現有的規則（REQ-UX-013）。(3) 首頁「繼續觀看」：`getSet` 項目的 `personalization.userState.progress` 與 `visuals.durationMs`（O4）。卡片的進度條與分鐘數照 REQ-UX-006。不多送請求。(4) 換算：書籤 = 片長 − `secondsRemaining`，最小 0。沒有 `secondsRemaining` 時，書籤 = 片長 × `progressPercentage` ÷ 100。沒有這個 pid、沒有片長，或百分比是 0 時，沒有書籤。看完與已看照現有的規則，不另寫 Disney+ 專用的規則（研究文件第 4.3 節）。(5) 不做：播放回應的 `playhead`，與 `getUpNext`（O5、O6 沒有觀察，第 1 版只用目錄的書籤）。卡片展開時的「目前的集」（`Source::current`）維持現狀。(6) 失敗：`userState` 失敗時，集清單照常顯示，各集沒有進度，播放不受影響。(7) explore 版本：omniplay 用 `v1.10`，`v1.10` 支不支援 `userState` **[不確定]**。本條不改版本。log：每次 `userState` 印 1 行 `[disney] userState status=<HTTP 狀態碼> pids=<個數> states=<回應的項目數>`。log 不印 pid、id、本文、token（REQ-MSV-061）。 | (1) `cargo test`：假的電影 `getPage` 有 `personalization.userState.progress` 時，書籤等於片長 − `secondsRemaining`。只有 `progressPercentage` 時，書籤等於片長 × 百分比 ÷ 100。(2) `cargo test`：假的影集 `getPage` 有 `resume` 的播放動作與 `focus.seasonId`、`focus.itemId` 時，目前這一集的 id 與季號和假資料相同。(3) `cargo test`：讀 1 季的集後，送 1 次 `POST userState`，本文的 pid 個數等於有 pid 的集數。各集的書籤符合 (4) 的算法，沒有在回應中的集沒有書籤。(4) `cargo test`：`userState` 回 HTTP 500 時，集清單照常回傳，各集沒有書籤，log 有 `status=500`，沒有 token、pid、本文。(5) `cargo test`：假的「繼續觀看」`getSet` 回應，卡片的書籤與片長符合 (4) 的算法。請求數和沒有本功能時相同。(6) qa 用 Disney+ 租約，和網頁版用同一個設定檔，10 分鐘內比對，先不播放：log 有 `[disney] userState status=200`，`states` 大於 0。看過一部分的影集，詳細頁的播放鍵是「接續播放」，集名列的集和網頁版的目前這一集相同。集清單中有進度的集和網頁版相同。「繼續觀看」的卡片都有進度條，已看的比例和網頁版相差 ≤ 5 %。之後播放 1 次，開始位置和網頁版的位置相差 ≤ 60 秒。`v1.10` 沒有 `userState` 時（HTTP 錯誤或 `states=0`），記錄結果交 pm 與 lead。 | DSN-PROGRESS-READ |

### 2.4 播放

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-DSN-010 | 播放器從命令列接受 Disney+ 網址或 id，開啟視窗並開始播放。影片只走 CDM `DecryptAndDecodeFrame`。 | qa 執行 `nfview play <Disney+ 網址>` 與 `nfview play <Disney+ id>` 各 1 次。兩次都在 10 秒內出現畫面與聲音。播放 60 秒，log 沒有解碼錯誤。 | D1-PLAY |
| REQ-DSN-011 | 播放器使用 license 允許的最高解析度，並在 log 印出解析度。 | qa 播放 1 部電影 60 秒。log 的解析度和研究文件第 12 節 T8 的結果相同。只有 480p 也算通過（lead 決定 59）。qa 報告記錄解析度數值。 | D1-PLAY |
| REQ-DSN-012 | Disney+ 的播放控制和 Netflix 相同：播放與暫停、跳轉、音量與靜音、全螢幕、字幕、音軌、快捷鍵。 | qa 用 1 部 Disney+ 電影執行 REQ-PLAY-010、020、030、040、050、060、070 的驗收。7 項都通過。跳轉的「fragment 開頭」改成 HLS 分段開頭。 | D1-PLAY |
| REQ-DSN-013 | 播放結束、按 `Q`、按 `Esc`、關閉視窗、Ctrl-C 時，播放器釋放 Disney+ 的 license。 | qa 用每種方式各結束 1 次。log 有 `license released`。每次結束後立刻再播同一部，不出現名額已滿的錯誤。 | D1-PLAY |
| REQ-DSN-014 | Disney+ 回傳名額已滿、地區限制、登入失效的錯誤時，播放器顯示中文訊息，說明原因與動作。訊息不寫服務名稱。 | 錯誤碼依研究文件第 (7) 項。播放公開測試內容，用 `NFVIEW_FAKE_LICENSE_ERR=disney:quota`、`disney:region`、`disney:auth` 逐一注入 3 種錯誤，畫面各顯示對應的訊息。選做：qa 用真實帳號遇到錯誤時核對訊息。 | D1-PLAY |
| REQ-DSN-015 | 帳號是廣告方案時，播放器不播放，顯示中文訊息：這個方案有廣告，目前不支援。訊息不寫服務名稱。播放器不跳過廣告，不改用其他串流。 | `cargo test` 用沒有無廣告權益的假回應檢查：結果是「不支援」，沒有送出播放請求。review 檢查程式碼：沒有略過廣告或改要其他串流的程式。 | D1-PLAY |
| REQ-DSN-017 | 選音軌只依語言與格式的偏好，不因為某條軌沒有加密就選它。同語言、同格式有加密與不加密 2 條時，選加密的那條（lead 決定 59 補充 4）。解密後的音訊只留在本程序記憶體中。影片不呼叫 CDM `Decrypt`。預設音軌（DSN-AUDIO-PREF，使用者要求，`handoff/USER-AUDIO-DEFAULT.md`，lead 決定 178，`docs/qa/NF-OBS-BATCH2.md` 第 30 項）：網頁版第 1 次播放選設定檔的播放語言。片子沒有這個語言時選 `en`。主播放清單的音軌都是 `AUTOSELECT=YES`，沒有 `DEFAULT`，網頁版不照播放清單的預設選軌。omniplay 開始播放時，照下面的順序選音軌的語言：(1) 換集時，沿用目前音軌的語言（REQ-PLAY-063），這條優先。(2) 設定檔的 `languagePreferences.playbackLanguage`。讀取來源是 GraphQL `me` 的 `account.activeProfile.attributes`。用 omniplay 已經送的 `me` 查詢，不另外加請求的種類。現有查詢沒有這個欄位時，照網頁版的欄位補上（決定 74）。和 `#EXT-X-MEDIA TYPE=AUDIO` 的 `LANGUAGE` 比對，大小寫不同算相同。(3) 片子沒有 (2) 的語言時，選 `en`。(4) 也沒有 `en`，或讀不到設定檔的語言時，照現在的規則。口述影像的音軌不當預設。同一種語言中的格式選擇，照現在的規則，加密的規則照本條前段。播放中換音軌時，omniplay 不送 `updateProfileLanguagePreferences`，不改設定檔（決定 178 第 2 點）。網頁版會改設定檔，之後所有片都用新語言。omniplay 換音軌只對這次播放與換集有效。本機不記住每部片或每個設定檔的選擇。網頁版每部片各自記住的證據沒有找到 **[不確定]**，照設定檔的語言做。開始播放時 log 印 1 行 `[disney] audio default lang=<語言> source=<next、profile、en 或 fallback>`，不印片名與設定檔名稱。 | `cargo test` 用假主播放清單檢查 3 種情況：同語言同格式有加密與不加密各 1 條，選到加密的那條；偏好語言只有不加密的軌，選到這條；偏好語言只有加密的軌，選到這條。review 檢查程式碼：音訊 PCM 沒有寫檔、沒有送到其他程序，影片沒有呼叫 `Decrypt`。預設音軌：(4) `cargo test` 用假主播放清單與假的設定檔語言檢查：(a) 設定檔是 `cmn-TW`，清單有 `cmn-TW` 與 `en`：選 `cmn-TW`，`source=profile`。(b) 設定檔是 `cmn-TW`，清單有 `en`、`ko`，沒有 `cmn-TW`：選 `en`，`source=en`。(c) 設定檔是 `cmn-TW`，清單只有 `ko`、`ja`：照現在的規則，`source=fallback`。(d) 讀不到設定檔的語言：照現在的規則。(e) 換集時目前音軌是 `ko`，設定檔是 `cmn-TW`：選 `ko`，`source=next`。(f) 設定檔語言的大小寫和清單不同：選到這個語言。(5) review 檢查：沒有送 `updateProfileLanguagePreferences` 的程式。沒有新增請求的種類。沒有記住音軌選擇的檔案或設定欄位。(6) qa 用 Disney+ 租約，播 2 部電影各 10 秒以內：有設定檔語言的片，log 的 `lang` 是設定檔的語言。沒有這個語言、有 `en` 的片，`lang=en`。播放中換音軌後離開，網頁版設定檔的 `playbackLanguage` 沒有改變。 | D1-PLAY；預設音軌是 DSN-AUDIO-PREF |
| REQ-DSN-016 | 播放器回報播放進度：開始、暫停、結束時各送 1 次，播放期間定期送出。同一次播放的回報用同一個工作階段 id。 | `cargo test` 用假的 HTTP 回應檢查：播放 1 次產生開始與結束的回報，工作階段 id 相同。選做：qa 播放 1 部電影 120 秒後結束，網頁版「繼續觀看」出現這部片。 | D1-PLAY |

## 3. 多來源目錄與首頁

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-001 | 目錄改成多來源介面。每個片名記錄所屬的服務。首頁依服務分區，每個已加入的服務各自有幾排。 | 兩個服務都登入，執行 `nfview browse`。首頁有 2 個分區，每區有服務名稱的標題。qa 在 10 分鐘內開該服務的網頁版首頁，比對每區，不比排名與順序（網頁版每次載入都不同，`docs/triage/DEF-NF-WEB-ORDER.md` 第 7.1 節，lead 決定 111）：(1) 網頁版有「繼續觀看」排時，omniplay 也有，片子的集合相同。(2) 網頁版的排的種類，omniplay 都有：繼續觀看、排名排（前 10 名）、依觀看紀錄推薦的排。網頁版沒有的種類不算。 | M1 |
| REQ-MSV-002 | 首頁的分區順序固定：Netflix 在前，Disney+ 在後。一個服務的目錄載入較慢時，另一個服務的分區先顯示。 | 設 `NFVIEW_INJECT_NET_DELAY=0:30:10000:catalog.disney` 執行 `nfview browse`。5 秒內出現 Netflix 分區。Disney+ 分區顯示載入中，延遲結束後 5 秒內出現。 | M1 |
| REQ-MSV-003 | 同一部片在兩個服務都有時，播放器不合併，兩個片名分別出現在各自的分區。 | qa 找 1 部兩個服務都有的片子。兩個分區各有 1 個片名，各自的來源標示正確。 | M1 |
| REQ-MSV-004 | 來源標示只用文字，不用 logo、圖示或品牌配色。 | review 檢查選片畫面截圖與資源檔。來源標示是純文字，沒有 logo、圖示，文字顏色和其他介面文字相同。 | M1 |

## 4. 合併搜尋

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-010 | 搜尋同時查所有已加入的服務。每個結果有來源標示。 | 兩個服務都登入，用 3 個中文與 3 個英文關鍵字搜尋。每次 3 秒內出現結果。每個結果都有來源標示。關鍵字包含「愛情」與「love」。每個服務各自檢查下面 2 項，2 項都要通過（pm 決定，`handoff/NFSEARCH-ACC-pm.md`）：(1) omniplay 自己穩定：同一個關鍵字搜尋 3 輪，前 5 個結果相同，順序也相同。(2) 和網頁版比對：qa 在同一分鐘內用網頁版搜尋同一個關鍵字，用片子的 id（Netflix 是 `videoId`）比對前 5 個結果，至少 4 個相同，不比順序。順序是否相同照實記在 qa 報告，不影響判定。不比順序的理由：Netflix 網頁版自己在 2 小時內的順序也會變（`docs/triage/DEF-NF-WEB-ORDER.md` 第 9.5 節）。Disney+ 用相同的 2 項（REQ-UX-052）。Disney+ 網頁版的順序是否也會變 **[不確定]**，還沒有觀察。 | M2 |
| REQ-MSV-011 | 一個服務的搜尋失敗時，另一個服務的結果照常顯示。畫面提示失敗的服務。 | 設 `NFVIEW_INJECT_NET_ERR=0:60:catalog.disney`，再搜尋。3 秒內出現 Netflix 的結果，畫面提示 Disney+ 搜尋失敗。改用 `catalog.netflix` 重做 1 次，結果相反。 | M2 |
| REQ-MSV-012 | 搜尋結果依服務分組，不合併同名的片子。 | 用 REQ-MSV-003 的片名搜尋。結果有 2 筆，來源標示不同。 | M2 |

## 5. 播放分派

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-020 | 使用者點選片子後，播放器走這部片所屬服務的播放與 license 流程。 | qa 從首頁與搜尋結果各點選 1 部 Netflix 片與 1 部 Disney+ 片。log 的 `service=` 欄位和來源標示相同（`service=netflix` 或 `service=disney`）。4 次都在 10 秒內開始播放。 | M3 |
| REQ-MSV-021 | 播放結束或按 `Esc` 後，回到點選前的選片畫面。立刻再播另一個服務的片子，兩邊都不出現名額已滿的錯誤。 | qa 播放 Netflix 片 60 秒，按 `Esc`，再播放 Disney+ 片 60 秒。log 有 2 次 `license released`。 | M3 |

## 6. 租約工具

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-030 | `tools/nflease.py` 依服務分別計算租約。每個服務同一時間最多 1 個租約，兩個服務的租約可以同時存在。 | lead 把 Netflix 租約發給 A，再把 Disney+ 租約發給 B，兩次都成功。再發第 2 個 Netflix 租約，工具拒絕並印出目前的持有者。`status` 列出 2 個服務的持有者。 | M4 |
| REQ-MSV-031 | Netflix 的現有規則不變：同一時間 1 個租約，播完檢查 license 已釋放。唯一的例外是 REQ-MSV-032 的第 2 路試用（lead 決定 90）。lead 沒有啟用試用時，行為和 M4 之前相同。 | 用 M4 之前的 `tools/nflease.py` 使用方式執行 `grant`、`run`、`return`。結果和 M4 之前相同。沒有啟用試用時，再發第 2 個 Netflix 租約，工具拒絕。 | M4、NF-LEASE-TRIAL |
| REQ-MSV-032 | Netflix 第 2 路試用（lead 決定 90，issue #214）。預設關閉，只有 lead 明確啟用才有效。原路照舊用現有的檔案、鎖與格式，舊版程序可以繼續更新與歸還。原路的租約過期但仍在播放時，保留原路。第 2 路只在原路的持有者是 USER-BROWSE 時核發，持有者只能是 qa 的 pane，代表開發與 qa 共用。Netflix 同一時間合計最多 2 路，一般的 `grant` 不產生第 3 路。Disney+ 的規則不變。第 2 路有自己的狀態與播放鎖。操作第 2 路要明確指定槽位。錯誤的 pane、過期、重複 `run` 都拒絕。`return` 與撤銷不跨槽，執行中不直接清除持有者，不誤殺重用的 PID。`status`、巡查與 hook 列出 2 路。試用每次只允許 1 次無頭試播，最長 30 秒。出現 E123 或 license 未釋放時，工具停止第 2 路的試用，通知 lead 與 coordinator，不自動重試。E123 後至少等 10 分鐘，由 lead 再評估。未釋放時，解除前不發新的試用租約。原路的播放不受影響。 | 用 `tools/test_nflease.py` 在獨立的暫存狀態目錄執行，子程序用 mock，不操作正式租約，不發真的通知。測試至少有這些案例，全部通過：(1) 沒有啟用試用：行為和 REQ-MSV-031 相同。(2) 舊版程序占著原路的鎖：第 2 路可以發放，原路照常更新與歸還。(3) 原路不是 USER-BROWSE：拒絕發放第 2 路。(4) 2 路並行時要求第 3 路：拒絕。(5) 錯誤的 pane、過期、重複 `run`、沒有指定槽位：拒絕。(6) 2 路交錯歸還與撤銷：只影響指定的槽位，原路的程序沒有收到訊號。(7) 原路過期但仍在播放：原路保留。(8) 第 2 路的程序異常結束、PID 被重用：工具不對新的程序送訊號。(9) mock 回報 E123：第 2 路停止，通知的內容送到 mock，10 分鐘內再發第 2 路被拒絕。(10) mock 回報 license 未釋放：新的試用被拒絕，原路的播放沒有中斷。PR 附回歸結果與回退步驟。實際試播由 qa 在 coordinator 確認方案至少 2 路、有空位與使用者的觀賞狀態後才做，不屬於本條驗收。 | NF-LEASE-TRIAL |

## 7. 登入失效

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-040 | 一個服務登入失效時，選片畫面照樣列出這個服務的片子。片子來自目錄快取。分區顯示「登入已失效」與目錄快取的取得時間。目錄快取超過 7 天或不存在時，分區只顯示登入提示與「重新登入」按鈕。登入失效要看得出來（使用者回報，lead 決定 181 第 2 點）：分區進入登入失效的狀態時，不論有沒有快取，分區的最上方都有 1 列「登入已失效」，右邊有「重新登入」按鈕。這一列和片子的卡片不同樣式，用中性的顏色與文字，不用服務的品牌配色。尺寸與顏色由 designer 在設計文件定。按下按鈕，或鍵盤焦點移到按鈕按 `Enter`，開啟這個服務的重新登入畫面（REQ-MSV-041）。啟動時有快取的情況，現在只有 1 行 17 px 的灰字，改成這一列。進入登入失效的狀態（lead 決定 181 補充，`docs/triage/RELOGIN-181.md` 第 2 節）：(1) 啟動時讀首頁，服務回「沒有登入」或登入已失效時，分區進入這個狀態，不當成網路錯誤。網路錯誤照現在的做法。(2) 啟動後，這個服務的任何請求收到「沒有登入」時，分區也進入這個狀態。包含卡片的詳細資料與目前集數、首頁的排換新、選單頁（例如我的清單）與它的下一批、人物頁與類型頁、加入或移出清單。這時只改狀態，分區上方出現「登入已失效」列，不開重新登入畫面，不另送請求。分區已經載入的片子保留。詳細頁、搜尋、播放收到「沒有登入」時，照現在開重新登入畫面（REQ-MSV-041）。(3) 選單頁收到「沒有登入」時，不顯示錯誤框與「重試」，也不顯示英文的錯誤文字，改成同樣的「登入已失效」列與按鈕。(4) 狀態要分得出 3 種：啟動時失效而且有快取、啟動時失效而且沒有快取、啟動後才失效。只有第 1 種顯示快取的取得時間。(5) 不為了偵測登入失效而定時送請求。限制：登入在使用者沒有操作這個服務時失效，要等這個服務的下一個請求才會顯示這一列。(6) 重新登入成功後，這一列消失（REQ-MSV-043）。log：進入這個狀態時印 1 行 `login expired service=<netflix 或 disney> part=<start、card、row、page、list 或其他請求的種類>`，沿用現在的格式。已經在這個狀態時，之後的請求再收到「沒有登入」，不再印。 | 先正常執行 `nfview browse` 1 次，產生目錄快取。設注入變數 `NFVIEW_FAKE_AUTH_EXPIRED=disney` 再執行。Netflix 分區正常。Disney+ 分區列出目錄快取的片子，顯示「登入已失效」與取得時間，時間和快取檔的取得時間相同。把快取檔的取得時間改成 8 天前，再執行 1 次，Disney+ 分區只有登入提示與按鈕。刪除快取檔，結果相同。對 Netflix 重做 1 次。UX-RELOGIN-VISIBLE：(a) 有快取與沒有快取 2 種情況，截圖的 Disney+ 分區最上方都有「登入已失效」列與「重新登入」按鈕，Netflix 分區沒有。log 有 1 行 `login expired service=disney part=start`。有快取時，這一列旁邊有快取的取得時間，沒有 17 px 的灰字。(b) 用 `NFVIEW_UI_SCRIPT` 點按鈕：1 秒內出現 Disney+ 的重新登入畫面。用鍵盤把焦點移到按鈕按 `Enter`：結果相同。(c) 用假回應讓啟動時的首頁回「沒有登入」：分區進入登入失效的狀態，結果和 (a) 相同。用假回應讓首頁的請求網路錯誤：分區沒有「登入已失效」列。(d) review 檢查截圖：這一列不用服務的品牌配色與標誌。(e) 啟動時登入有效，之後用假回應讓 Disney+ 卡片的詳細資料回「沒有登入」，再展開 1 張 Disney+ 卡片：1 秒內分區最上方出現這一列，沒有快取的取得時間。沒有開重新登入畫面。分區的片子和之前相同。log 有 1 行 `login expired service=disney part=card`。(f) 接 (e)，再展開 2 張 Disney+ 卡片：log 沒有新的 `login expired`。(g) 用假回應讓 Disney+ 的「我的清單」頁回「沒有登入」，開這一頁：畫面沒有錯誤框、「重試」與英文錯誤文字，有這一列與按鈕。(h) 用假回應讓首頁的排換新與「我的清單」的下一批各回「沒有登入」：各自進入這個狀態，結果和 (e) 相同。(i) 接 (e)，按「重新登入」並用 REQ-MSV-042 的測試用登入資料檔完成：這一列消失。(j) review 檢查：沒有為了偵測登入而定時送請求的程式。 | M5、UX-RELOGIN-VISIBLE |
| REQ-MSV-041 | 使用者點選登入失效服務的片子，或按分區的「重新登入」按鈕（REQ-MSV-040）時，播放器開啟這個服務的重新登入畫面。畫面有 3 項：登入提示、可以用的登入方法與步驟、「重新檢查」與「取消」按鈕。登入方法照這個服務現在能用的方法列出（lead 決定 181 第 3 點）：Disney+ 的第 1 個方法是瀏覽器輔助登入 `omniplay login disney`（REQ-DSN-030，lead 決定 182 補充）：執行指令，在 omniplay 開出的瀏覽器視窗登入，登入完成後 omniplay 自己取得結果。開不了瀏覽器或逾時時，改成把登入後的網址貼回終端機。第 2 個方法是 `omniplay login disney --from-browser`，步驟照 `docs/usage.md` 的「從瀏覽器帶入登入」：先在 Chrome 登入網頁版，再執行指令，貼上網頁版的 refresh token。畫面不提密碼登入。Netflix 照 REQ-CLI-002（`omniplay login netflix`）。畫面不放帳號密碼的輸入欄位。使用者在終端機執行登入指令，自己輸入登入資料。`Esc` 與「取消」關閉畫面，回到選片畫面。按 `Q` 結束程式，和選片畫面的其他地方相同（lead 決定 104）。畫面開著時沒有播放，結束時照 REQ-PLAY-090 的順序收尾，背景的登入檢查（REQ-MSV-042）停止。`docs/usage.md` 的重新登入畫面段落寫出 `Q`。 決定 208 之後，方法清單照 REQ-MSV-085。 | 用 REQ-MSV-040 的注入點選 1 部 Disney+ 片。1 秒內出現重新登入畫面，登入提示寫出 Disney+。第 1 個方法是 `omniplay login disney` 與瀏覽器輔助登入的步驟（含貼網址的備援），第 2 個方法是 `omniplay login disney --from-browser`。畫面沒有「密碼」2 個字。對 Netflix 重做 1 次，指令照 REQ-CLI-002（`omniplay login netflix`）。畫面沒有文字輸入欄位。按「取消」，回到選片畫面。再開啟畫面，按 `Esc`，回到選片畫面。用 `NFVIEW_UI_SCRIPT` 開啟畫面後送 `Q`，程序 2 秒內結束，結束碼 0，Netflix 與 Disney+ 各做 1 次，不用真實帳號。 | M5、DEF-RELOGIN-Q、UX-RELOGIN-VISIBLE；Disney+ 的方法順序是 DEF-DSN-PASSWORD-LOGIN |
| REQ-MSV-042 | 重新登入畫面開啟期間，播放器每 2 秒檢查這個服務的登入資料檔有沒有更新。檢查只看修改時間，不讀內容。登入資料檔有更新或使用者按「重新檢查」時，播放器重新載入登入資料，再試 1 次。 | 用測試用的登入資料檔（路徑由 lead 寫在派工內容），不動真實的登入資料檔。開啟重新登入畫面後，更新測試檔的修改時間。3 秒內 log 有重新載入的紀錄。按「重新檢查」，1 秒內 log 有重新載入的紀錄。review 檢查程式碼：檢查更新只讀修改時間。 | M5 |
| REQ-MSV-043 | 重新登入成功後，播放器回到選片畫面並開始播放使用者點選的片子，不用重新啟動程式。從分區的「重新登入」按鈕開啟時，沒有點選的片子：回到選片畫面，重新讀這個服務的首頁，分區的「登入已失效」列消失，不開始播放。 | 選做：使用者用 `nfview-rc` 人工確認時，在終端機執行登入指令並輸入真實的登入資料。10 秒內開始播放點選的片子。分區的「登入已失效」消失。從按鈕開啟時：用 REQ-MSV-042 的測試用登入資料檔與假回應，更新測試檔後 5 秒內回到選片畫面，分區的「登入已失效」列消失，log 沒有開始播放的行。 | M5、UX-RELOGIN-VISIBLE |
| REQ-MSV-044 | 目錄快取只有片名、id、排名、海報網址（不含查詢參數）與取得時間。目錄快取不含 cookie、token、`authURL`、金鑰。每次成功取得首頁後，播放器覆寫目錄快取。 | 兩個服務都正常執行 1 次 `nfview browse`。用 `jq` 列出快取檔的欄位，只有上述 5 種。用 cookie 名稱、`authURL`、`eyJ`、`Bearer` 與 `?` 搜尋快取檔，0 筆結果。 | M5 |

## 8. 移除與加回服務

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-050 | 使用者可以從選片畫面移除一個服務。移除後，這個服務的分區與搜尋結果消失。設定存在服務設定檔，保留到下次啟動。 | 移除 Disney+。1 秒內 Disney+ 分區消失。搜尋 REQ-MSV-003 的片名，只有 Netflix 的結果。結束後重新執行 `nfview browse`，仍然沒有 Disney+。服務設定檔中 Disney+ 的 `enabled` 是 `false`。 | M6 |
| REQ-MSV-054 | 服務設定檔權限 0600，不含登入資料。服務設定檔不存在時，所有已登入的服務都算加入。 | 移除再加回 Disney+ 後，`stat -c %a` 輸出 `600`。用 cookie 名稱、`eyJ`、`Bearer` 搜尋服務設定檔，0 筆結果。刪除服務設定檔再執行 `nfview browse`，兩個分區都出現。 | M6 |
| REQ-MSV-051 | 移除服務只把服務設定檔的 `enabled` 改成 `false`，不刪除登入資料。移除前的確認畫面寫明「登入資料保留，加回時不用重新登入」。 | 移除 Disney+ 前，確認畫面有這句話。移除後，用 `stat -c '%Y %s'` 檢查 Disney+ 登入資料檔，修改時間和大小不變。 | M6 |
| REQ-MSV-052 | 使用者可以加回移除的服務。登入資料仍然有效時，不用重新登入。登入資料失效時，走 REQ-MSV-041 的重新登入畫面。 | 加回 Disney+。5 秒內出現 Disney+ 分區，不出現重新登入畫面。設 `NFVIEW_FAKE_AUTH_EXPIRED=disney` 再移除、加回 1 次，出現重新登入畫面。 | M6 |
| REQ-MSV-053 | 所有服務都移除時，選片畫面顯示訊息與「加入服務」按鈕，不顯示錯誤。 | 移除 Netflix 與 Disney+。畫面顯示訊息與「加入服務」按鈕，log 沒有錯誤。按鈕列出 2 個服務。 | M6 |

## 9. 安全界線

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-060 | Disney+ 適用 Netflix 的硬界線：只走 CDM、不取出金鑰、解碼後的畫面與解密後的音訊不離開本程序、不讀取 Disney+ 登入資料檔以外的帳號資料。 | review 檢查 Disney+ 相關的程式碼。沒有違反 AGENTS.md 硬界線的做法。 | D1-HLS、D1-LOGIN、D1-CATALOG、D1-PLAY、D1-PROFILE |
| REQ-MSV-061 | log、issue、PR、qa 報告不含 Disney+ 的 token、cookie 或金鑰。CDN 網址路徑中的簽章參數（含 `=` 或 `~` 的路徑段）在 log 中遮罩。 | D1-LOGIN、D1-CATALOG、D1-PLAY、D1-PROFILE、DEF-DSN-MULTIMAP 與 M 系列任務的 qa 報告附上 2 個搜尋結果，都是 0 筆：(1) 用 `rg 'eyJ|Bearer [A-Za-z0-9]'` 搜尋 log。(2) 用 `rg 'hmac=|psid=|aid=|did='` 搜尋 log（lead 決定 86 第 6 點）。 | D1-LOGIN、D1-CATALOG、D1-PLAY、D1-PROFILE、DEF-DSN-MULTIMAP |
| REQ-MSV-062 | 介面不使用 Netflix 與 Disney+ 的商標、logo 與品牌配色。海報是內容提供的圖片，可以顯示。 | review 檢查選片畫面、播放畫面、重新登入畫面的截圖與資源檔。沒有 logo、品牌配色。服務名稱只出現在來源標示與登入提示。其他訊息照 DEF-BRAND-TEXT 不寫服務名稱。 | M1 |
| REQ-MSV-063 | 0.4.0 起，程式執行期間會出現新檔案的目錄比 REQ-PLAY-113 多 2 個：服務設定檔的目錄 `~/.config/omniplay/`、目錄快取的目錄 `$XDG_CACHE_HOME/omniplay/catalog/`。REQ-PLAY-113 的海報目錄是 `$XDG_CACHE_HOME/omniplay/posters/`（lead 決定 99）。路徑照 REQ-CLI-054 的對照表（lead 決定 58、75）；舊名稱 `~/.config/nfview/`、`$XDG_CACHE_HOME/nfview/catalog/` 只用在 TD-RENAME-DIRS 之前的版本。Disney+ 的登入資料在 `~/.config/omniplay/` 下的 Disney+ 子目錄（REQ-DSN-030）。Disney+ 的 CDM 檔案位置依 D0 結論，由 lead 補列。 | 照 REQ-PLAY-113 的方法，瀏覽、移除與加回服務、播放 60 秒後執行 `fd --newer`。結果只有 REQ-PLAY-113 的目錄與這 2 個目錄的檔案。 | M6 |
| REQ-MSV-064 | Disney+ 的請求宣告 Linux 上的 Chrome：User-Agent 與 `x-bamsdk-*` 平台字串寫 Chrome 與 Linux。播放器不用研究文件第 0.2 節列出的 Android TV 身分：client id、UA、裝置資訊、App id。 | `cargo test` 檢查 Disney+ 請求的 User-Agent 含 `Linux` 與 `Chrome`，不含 `Android`。用 `rg -n -i 'android|shield|com.disney.disneyplus' src` 搜尋，結果不在 Disney+ 的程式中。review 檢查程式碼：沒有違反 REQ-XPL-025 的身分宣告。 | D1-LOGIN、D1-CATALOG、D1-PLAY |

## 10. 設定檔選擇

設定檔選單多服務共用。P1 做多服務共用的資料結構與 Netflix 的 catalog、MSL。P2 做多服務共用的畫面：選擇畫面、切換選單、PIN 輸入框。Disney+ 的設定檔由 D1-PROFILE 接上同一個選單。選擇與切換一律在 GUI 的選單完成，不可只靠命令列參數或環境變數。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-PRF-001 | 研究文件說明 Netflix 設定檔的 5 件事：(1) 取得設定檔清單（名稱、是否兒童、是否有 PIN、頭像）；(2) 切換的請求與回應，切換後 catalog、MSL、進度回報要帶什麼；(3) PIN 的驗證流程與錯誤回應；(4) 切換會不會影響其他裝置正在播放的 session；(5) 要用真實帳號實測的項目與步驟。研究只讀參考實作，不送請求到 Netflix。 | 檢查 `docs/catalog/api.md` 新增的設定檔一節。5 項各有結論與來源。`sttc_lint` 0 finding。 | P0 |
| REQ-PRF-010 | 一個已加入的服務還沒有記住的設定檔時，第一次開選片畫面前，播放器顯示這個服務的設定檔選單。選單標題寫服務名稱，列出帳號下所有設定檔的名稱，有 PIN 的設定檔有鎖的標示。使用者用滑鼠或鍵盤選擇。 | 刪除服務設定檔，執行 `tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse`。5 秒內出現設定檔選單，項目和假資料的設定檔清單相同（2 個以上，含 1 個有 PIN）。用滑鼠選 1 個沒有 PIN 的設定檔，5 秒內出現首頁。刪除服務設定檔再做 1 次，改用方向鍵與 `Enter` 選擇，結果相同。 | P2 |
| REQ-PRF-011 | 播放器記住每個服務上次選的設定檔，下次啟動直接使用，不顯示設定檔選單。記住的內容只有設定檔 id，存在服務設定檔這個服務的 `profile` 欄位。 | 做完 REQ-PRF-010 後結束，再執行 `tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse`。不出現設定檔選單，5 秒內出現首頁，首頁是上次選的設定檔的資料。用 `jq` 讀服務設定檔，`profile` 欄位是選定的設定檔 id，沒有 PIN 與設定檔名稱。 | P2 |
| REQ-PRF-012 | 記住的設定檔已不在帳號的設定檔清單中時，播放器顯示設定檔選單，不顯示錯誤。 | 把服務設定檔的 `profile` 改成假資料中沒有的 id，執行 `tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse`。5 秒內出現設定檔選單，log 沒有錯誤。 | P2 |
| REQ-PRF-013 | 選片畫面上，每個服務有自己的設定檔切換選單。切換只影響這個服務的分區與搜尋結果。切換後不顯示上一個設定檔的資料，包含目錄快取。 | 執行 `tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse`，從切換選單換到另一個沒有 PIN 的設定檔。5 秒內分區換成新設定檔的假資料，沒有上一個設定檔的片名。服務設定檔的 `profile` 更新成新的 id。目錄快取的路徑用設定檔 id 的雜湊，`fd` 列出的路徑沒有明文 id。 | P2 |
| REQ-PRF-014 | 目錄、繼續觀看、清單、播放進度回報與 license 都用選定的設定檔。 | `cargo test` 用假的 HTTP 回應檢查：切換後的每種請求都帶選定的設定檔。選做：qa 用 2 個沒有 PIN 的設定檔 A 與 B，在 B 播放 1 集 60 秒。網頁版 B 的「繼續觀看」有這一集，A 沒有。 | P1 |
| REQ-PRF-015 | 選擇有 PIN 的設定檔時，選單顯示 PIN 輸入框，輸入的字元遮蔽。PIN 正確時切換。PIN 錯誤時顯示訊息，使用者可以再輸入或取消。取消時保留原來的設定檔。 | 執行 `tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse`，選假資料中有 PIN 的設定檔。輸入錯誤的 PIN，畫面顯示錯誤訊息，仍在 PIN 輸入框。按「取消」，回到原來的設定檔。再選 1 次，輸入假資料的正確 PIN，5 秒內出現這個設定檔的首頁。輸入時畫面只顯示遮罩字元。 | P2 |
| REQ-PRF-016 | PIN 只在 GUI 的輸入框輸入。播放器不把 PIN 寫進 log、檔案、錯誤訊息，不接受從命令列參數或環境變數傳入 PIN。PIN 送出請求後，播放器從記憶體清除 PIN。 | 做完 REQ-PRF-015 後，用假資料的正確 PIN 與錯誤 PIN 搜尋 log、服務設定檔與目錄快取，0 筆結果。review 檢查程式碼：PIN 只傳給驗證請求，送出後清除，沒有讀取 PIN 的參數或環境變數。 | P2 |
| REQ-PRF-017 | log 不含設定檔 id。設定檔名稱可以顯示在畫面上。 | 做完 REQ-PRF-010～015 後，用假資料的所有設定檔 id 搜尋 log，0 筆結果。 | P1 |
| REQ-PRF-018 | Netflix 真實帳號的設定檔清單和網頁版相同，選定的設定檔用在目錄。 | qa 執行 `nfview browse`（真實帳號，刪除服務設定檔）。設定檔選單的名稱和網頁版「誰在看？」相同。選 1 個沒有 PIN 的設定檔，首頁前 3 排和網頁版同一設定檔相同。有 PIN 的設定檔由使用者用 `nfview-rc` 人工確認，不擋出版。 | P2 |
| REQ-PRF-030 | 每個服務的目錄介面可以列出帳號下的設定檔。每個設定檔有 id、名稱、是否兒童、是否有 PIN。 | `cargo test` 用假的 HTTP 回應檢查：列出的設定檔和假回應的內容相同，數量 2 個以上，含 1 個有 PIN。 | P1 |
| REQ-PRF-031 | 播放器把每個服務選定的設定檔 id 寫進服務設定檔這個服務的 `profile` 欄位，啟動時讀回。記住的 id 不在設定檔清單中時，回傳「要重新選擇」的結果，不回傳錯誤。 | `cargo test` 檢查：寫入後讀回的 id 相同。服務設定檔只多 `profile` 欄位，沒有 PIN 與設定檔名稱，權限 0600。讀回的 id 不在假清單中時，結果是「要重新選擇」。 | P1 |
| REQ-PRF-032 | 目錄快取與 browse 的快取鍵包含設定檔。目錄快取的路徑用設定檔 id 的雜湊，不用明文 id。 | P1 的部分：`cargo test` 檢查 2 個設定檔的目錄快取路徑不同，路徑字串不含假資料的設定檔 id。切換設定檔後，讀目錄快取只得到新設定檔的資料。P2 的部分：`cargo test` 檢查 browse 的快取鍵包含設定檔。切換設定檔後，browse 讀快取只得到新設定檔的資料。 | P1（目錄快取路徑）、P2（browse 的快取鍵，issue #173） |
| REQ-PRF-033 | 目錄介面可以用 PIN 切換到有 PIN 的設定檔。PIN 正確時切換成功。PIN 錯誤時回傳「PIN 錯誤」的結果，和其他錯誤分開。PIN 只傳給驗證請求，送出後從記憶體清除。 | `cargo test` 用假的 HTTP 回應檢查正確與錯誤的 PIN 各 1 次，結果符合敘述。review 檢查程式碼：PIN 不寫 log、不寫檔、不進錯誤訊息，送出後清除。 | P1 |
| REQ-PRF-020 | Disney+ 用同一個設定檔選單。兩個服務都沒有記住的設定檔時，播放器依序顯示 Netflix 與 Disney+ 的選單。每個服務分別記住與切換設定檔。 | 兩個服務都登入，刪除服務設定檔，執行 `nfview browse`。先後出現 2 個選單，標題分別寫 Netflix 與 Disney+。選完後服務設定檔有 2 個 `profile` 欄位。切換 Disney+ 的設定檔後，Netflix 分區的片名不變。REQ-PRF-012、015、016、017 對 Disney+ 重做，結果相同。 | D1-PROFILE |

## 11. 沒有加密的內容

來源是 lead 決定 54（`handoff/KICKOFF-lead.md`）。沒有加密的內容可以用 libav 在本程序內解碼。加密內容的界線不變。

libav 解碼路徑由第 1 個用到它的服務任務實作。依 `docs/multiservice/roadmap.md` 的服務順序，暫定是 YouTube 一般影片的開發任務，本節里程碑暫寫「YouTube 一般影片（暫定）」。R-youtube 確認一般影片沒有加密。

lead 決定 68、71 維持這個暫定。R-youtube-free 判定免費帳號不可行時，里程碑改回 Tubi，由 pm 決定。最終任務 ID 由 pm 通知，sa 再對齊。路徑不加新的相依套件，不加 feature flag。

用詞：

- 加密訊號：MP4 與 DASH 的 `pssh`、`tenc`、`sinf`、`encv`、`enca` box，manifest 的 `ContentProtection`。HLS 的 `#EXT-X-KEY` 與 `#EXT-X-SESSION-KEY`，`METHOD` 是 `NONE` 的除外。
- 不加密串流：manifest 與所有分段都沒有加密訊號的串流。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLR-001 | 播放器用 1 個函式判斷串流有沒有加密。判斷只看串流本身，不看服務名稱或設定。任何 1 個加密訊號出現，結果就是「加密」。 | `cargo test` 為每種加密訊號各有 1 個案例，結果都是「加密」。`METHOD=NONE` 與完全沒有加密訊號的案例，結果是「不加密」。案例至少 10 個，全部通過。 | YouTube 一般影片（暫定） |
| REQ-CLR-002 | 不加密串流用 libav 在本程序內解碼播放。log 的 `[video]` 行印出 `path=clear`。加密串流的 `[video]` 行印出 `path=cdm`。 | 用 `tools/headless.sh` 播放 lead 指定的公開不加密測試串流。10 秒內出現畫面與聲音，log 有 `path=clear`。執行 `tools/headless.sh ./target/release/nfview test-play`，log 有 `path=cdm`。 | Y-PLAY-SABR |
| REQ-CLR-003 | 只要 manifest 或任何 1 個分段有加密訊號，整部片走 CDM。開頭不加密的分段（clear lead）也走 CDM。播放中不切換路徑。 | 用測試檔：前 3 個分段沒有加密訊號，之後的分段有。播放 60 秒，log 只有 `path=cdm`，沒有 `path=clear`。 | YouTube 一般影片（暫定） |
| REQ-CLR-004 | 金鑰要由播放器自己取得的加密內容判定「不支援」：HLS `AES-128`、沒有 DRM `KEYFORMAT` 的 `SAMPLE-AES`、ClearKey。播放器顯示錯誤訊息，不取得金鑰，不解密，不解碼。金鑰由平台 DRM 處理的 `SAMPLE-AES` 不在本條目內，走 CDM 或平台的受保護播放管線（lead 決定 62，REQ-DSN-022）。 | 用 3 種測試 manifest 各執行 1 次。畫面顯示「不支援」的訊息，程序正常結束。`cargo test` 用假的 HTTP 回應檢查：播放器沒有送出金鑰網址的請求。 | YouTube 一般影片（暫定） |
| REQ-CLR-005 | CDM 路徑失敗時，播放器顯示錯誤，不改用 libav。播放器不另外尋找不加密或保護較低的串流。 | `cargo test` 注入 CDM 失敗：結果是錯誤，沒有建立 libav 解碼器，沒有多送 manifest 請求。review 檢查程式碼：加密判斷之後沒有回到 libav 的路徑。 | YouTube 一般影片（暫定） |
| REQ-CLR-006 | libav 解碼後的畫面與音訊只留在本程序記憶體中。播放器不寫檔，不經管線送到其他程序，不把分段存到磁碟。 | 播放不加密串流 60 秒時，照 REQ-PLAY-112 檢查 `/proc/<pid>/fd`，結果相同。照 REQ-PLAY-113 檢查新檔案，沒有分段檔。YouTube 用 REQ-YT-024 的同一次 60 秒播放檢查（Y-PLAY-WIRE）。review 檢查 Y-PLAY-SABR 的 `src/youtube_media.rs`：分段只在記憶體，沒有寫檔的程式。 | Y-PLAY-SABR、Y-PLAY-WIRE |
| REQ-CLR-007 | 服務在串流中插入的廣告（SSAI）照原樣播放。播放器不移除、不跳過、不改寫廣告片段。 | 用測試檔：HLS 播放清單有 `#EXT-X-DISCONTINUITY` 隔開的廣告分段。播放完，log 的已播分段數和播放清單的分段數相同。review 檢查程式碼：沒有辨識或跳過廣告的邏輯。 | YouTube 一般影片（暫定） |

## 12. YouTube

來源是 R-youtube 的研究文件（PR #121，`docs/youtube/research.md`）與 lead 決定 68、71、72、84、197。規格與計畫見 `docs/youtube/spec.md`、`docs/youtube/plan.md`。使用者接受使用條款的風險（2026-12-15）。帳號是免費帳號，沒有 Premium（決定 71）。任務照決定 197 拆成 Y-LOGIN、Y-PLAY、Y-CATALOG、Y-ADS-PLAY、Y-SUBS、Y-UI。Y-JSC、Y-SABR、Y-BGPROTO 已完成。

第 1 版的範圍：

- 支援免費帳號。廣告照原樣播放，見 REQ-YT-022。Premium 帳號沒有廣告。
- 只播一般影片。一般影片沒有加密，走第 11 節的 libav 路徑。租借影片不在第 1 版。
- BotGuard 只在實際的瀏覽器引擎內執行，見 REQ-YT-021。引擎是 WebKitGTK（lead 決定 72）。有 PO token 時顯示字幕，見 REQ-YT-023。
- 可以送的請求只有 `docs/youtube/spec.md` 第 3 節的表。不送 `log_event` 等遙測請求（決定 197）。
- YouTube 的畫面要等 UX-MOCKUP-YT 經使用者確認才實作（決定 197）。
- 服務 id 是 `youtube`（`docs/multiservice/plan.md` 第 9 節，lead 9fd1669）。

### 12.1 base.js 函式

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-001 | `base.js` 與求解程式只在沙箱的 JavaScript 引擎內執行（lead 決定 200）。引擎沒有檔案、網路、行程的權限。計時器以外的系統功能都不提供。引擎在獨立的子行程執行，作業系統禁止這個子行程存取檔案、連網路、開新的行程（lead 決定 201 第 4 點，`wt/lead-build/y-jsc-isolate.md`）。子行程在讀第 1 行輸入之前進入沙箱。任何 1 步失敗時，播放器回 `ProtocolChanged`，log 寫出是哪 1 步，不改成沒有沙箱的執行。Windows 版沒有開放 YouTube（REQ-YT-060），這個子行程印「此平台不支援」並結束。 | `cargo test` 在沙箱內各執行 1 次讀檔、送網路請求、開行程的程式，3 次都失敗，沒有產生檔案或連線。review 檢查程式碼：引擎沒有註冊檔案、網路、行程的函式。Y-JSC-ISOLATE 加測（Linux）：測試啟動 1 個子行程，進入作業系統的沙箱後，依序做 5 件事，每件都失敗：讀 `/etc/hostname`、在暫存目錄建檔、連 `127.0.0.1` 的 TCP 埠、執行 `/bin/true`、`fork`。review 檢查：進入沙箱的步驟在讀第 1 行輸入之前，沒有「沙箱失敗就不用沙箱」的分支。 | Y-JSC、Y-JSC-EJS、Y-JSC-ISOLATE |
| REQ-YT-002 | 播放器只在沙箱的 JavaScript 引擎內執行整份 `base.js`（lead 決定 200，取代原本「只抽出函式，不執行整個 `base.js`」的做法）。沙箱的權限照 REQ-YT-001：沒有檔案、網路、行程的權限。`base.js` 需要的瀏覽器物件（例如 `window`、`document`、`navigator`、`location`）只給空的替身，不接到真的系統功能。求解程式（yt-dlp 的 EJS，原始碼固定版本放在 `vendor/yt-dlp-ejs/`）也只在沙箱內執行。EJS 的授權不能併入時，求解程式由 lead 另定，本條的路徑隨之修改。求解程式分析 `base.js` 的語法樹，找到 `n` 與 signature 函式，交給全域入口。之後每次只呼叫入口。播放器不在沙箱外執行 `base.js` 或求解程式，不用系統上的 Deno、Node 或 Bun。任何一步失敗都回 `ProtocolChanged`，畫面提示「服務協定改變」，不改用其他用戶端，不跳過 `n`。log 只寫步驟與錯誤名稱，不寫 `base.js` 原文，不寫 `n` 與 signature 的值。 | `cargo test` 用合成的假 `base.js` 檢查：(1) 頂層程式可以執行：假檔案的頂層程式設定 1 個全域旗標，前處理後旗標已設定，`n` 與 signature 的結果和假檔案的預期值相同。(2) 假檔案的頂層程式各做 1 次讀檔、送網路請求、開行程，3 次都失敗，沒有產生檔案或連線。(3) 用全域字串表與 XOR 索引的假檔案（放在 `tests/fixtures/youtube/`，內容自己寫），`n` 與 signature 的結果和預期值相同。(4) 找不到 `n` 的假檔案回傳 `ProtocolChanged`。本機的 `#[ignore]` 測試 `solver_handles_a_real_ias_base_js` 用播放器 `4c4e7363` 的 `player_ias` 檔通過，PR 內文貼真實輸出與前處理的時間、記憶體。log 沒有 `n` 的結果。review 檢查：`vendor/yt-dlp-ejs/` 有授權檔與版本號，授權是 Unlicense、MIT、ISC、BSD 之一；沙箱外沒有執行 JavaScript 的程式；替身沒有接到檔案、網路、行程。 | Y-JSC-EJS |
| REQ-YT-003 | 每次執行有時間上限與記憶體上限。前處理（求解程式分析加執行整份 `base.js`）是 30 s、512 MiB。之後每次呼叫 `n` 或 signature 是 2 s、64 MiB（lead 決定 200）。超過上限時，播放失敗，畫面提示「服務協定改變」，log 寫出超過的是哪一個上限。 | `cargo test` 各執行 1 次無窮迴圈與大量配置記憶體的函式。2 次都在上限內停止，回傳錯誤，錯誤指出時間或記憶體。前處理的時間與記憶體上限也各測 1 次，錯誤指出是前處理的上限。 | Y-JSC、Y-JSC-EJS |
| REQ-YT-004 | `base.js` 不放進 repo。測試用的副本存在 `~/.cache/omniplay/`。單元測試只用合成的假檔案。前處理的結果依播放器版本與變體快取在 `~/.cache/omniplay/youtube/`，同版本不重做，讀取失敗時重做 1 次。快取也不放進 repo（lead 決定 200）。 | `git ls-files` 的結果沒有 `base.js` 的副本。review 檢查 `tests/fixtures/` 的 JavaScript 檔都是合成的，`vendor/yt-dlp-ejs/` 只有求解程式，沒有 `base.js`。`cargo test` 用假的播放器版本前處理 2 次：第 2 次讀快取，沒有再執行前處理。快取檔損壞時重做 1 次。 | Y-JSC、Y-JSC-EJS |

### 12.2 SABR 與 UMP

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-010 | 播放器產生 SABR 請求，解析 UMP 回應。SABR、UMP 與 `base.js` 的程式只放在 YouTube 的模組，engine 不含這些程式。 | `cargo test` 用合成的 UMP 資料檢查：每個區塊的種類、長度與媒體資料和合成資料相同。測試不連服務。`rg -n -i -w 'sabr|ump' src/engine.rs` 沒有結果。 | Y-SABR |
| REQ-YT-011 | 協定解析失敗時，播放失敗，log 寫出失敗的欄位，畫面提示「服務協定改變」。播放器不改用其他用戶端身分，不改要其他串流。 | `cargo test` 用 3 種損壞的合成 UMP 資料：長度錯誤、種類不明、資料被截斷。每種都回傳錯誤，錯誤寫出欄位名稱。review 檢查程式碼：錯誤之後沒有改用其他身分或串流的程式。 | Y-SABR |

### 12.3 帳號與播放

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-020 | 播放器宣告網頁用戶端與 Linux 上的 WebKitGTK（lead 決定 72）。User-Agent 是 WebKitGTK 實際的值，也就是 Linux 上的 Safari 字串。`INNERTUBE_CONTEXT` 用輔助程序從網頁取得的值（REQ-YT-027）。執行 BotGuard 時，宣告的身分是這個引擎的身分，見 REQ-YT-021。播放器不用其他用戶端身分，例如 Android、iOS、TV 的用戶端。 | `cargo test` 檢查 YouTube 請求的 User-Agent 含 `Linux` 與 `Safari`，不含 `Chrome`，和引擎回報的 User-Agent 相同。review 檢查程式碼：沒有其他用戶端名稱，沒有違反 REQ-XPL-025 的身分宣告。 | Y-PLAY |
| REQ-YT-021 | BotGuard 只在實際的瀏覽器引擎內不修改地執行。innertube 與串流的所有請求都用這個引擎實際的 User-Agent，不混用其他身分。播放器不回報不實的環境資料，例如 JSDOM、空的 canvas 函式。引擎只把 PO token、有效期與 `INNERTUBE_CONTEXT` 傳回播放器（REQ-YT-027），不傳任何影音內容，也不接觸影音內容。 | `cargo test` 檢查：所有 YouTube 請求的 User-Agent 和引擎回報的 User-Agent 相同。review 檢查程式碼與相依套件：沒有 JSDOM 這類模擬瀏覽器環境的套件。引擎和播放器之間只傳 REQ-YT-027 的資料。照 REQ-PLAY-112 檢查 `/proc/<pid>/fd`，影音資料沒有送到引擎的程序。 | Y-PLAY |
| REQ-YT-022 | 免費帳號的廣告照原樣播放（決定 71，決定 204 第 1 點的 L5 A）。播放器不自己跳過、不封鎖、不縮短任何廣告。略過只在使用者按下服務允許時出現的略過按鈕時發生（lead 決定 84 第 1 點，REQ-YT-081）。這是照服務的規則讓使用者選擇，不違反決定 71 的「不跳過」。播放器照服務的要求回報廣告的事件（REQ-YT-082）。Y-ADS-PLAY 第 1 版只播片頭廣告（REQ-YT-080）。片中廣告在 Y-ADS-MIDROLL 合併前，有實際廣告時停止播放。合併後照 REQ-YT-083 第 2 版播放。伺服器插入的廣告（SSAP）照舊停止（REQ-YT-028）。播放器不載入 `ad_status.js` 與 `pagead/id`（決定 204 第 1 點，T6 的 C4 成立）。 | review 檢查程式碼：除了使用者按下略過按鈕，沒有跳過、封鎖或縮短廣告的程式。沒有 `ad_status.js`、`pagead/id` 的請求。qa 用使用者的免費帳號實測（決定 191 的本機實測，視窗用 `tools/headless.sh`）：找 1 部這次載入有片頭廣告的影片（`docs/qa/YT-OBS.md` 的 `V9Z1TM9x560`、`hSf_sSSortI`、`awUH8xkJlAw`），最多試 5 次。廣告完整播放後正片開始，正片播 60 秒。另 1 次在略過時間按略過，回到正片。log 有各事件的回報，只有清單名稱與主機。 | Y-ADS-PLAY |
| REQ-YT-023 | 取得 PO token 後，播放器顯示 YouTube 的字幕（lead 決定 72）。字幕選單列出影片的字幕軌，字幕請求帶 PO token。沒有 PO token 時，字幕選單只有「關閉」，播放器不送字幕請求，影片照常播放。 | `cargo test` 用假的 HTTP 回應各播放 1 次。有 PO token：字幕選單的軌和假回應相同，字幕請求帶 PO token。沒有 PO token：字幕選單只有「關閉」，沒有字幕請求。選做：qa 用使用者的帳號播放 1 部有字幕的一般影片，開啟 1 條字幕，30 秒內畫面出現字幕。 | Y-SUBS |
| REQ-YT-025 | `omniplay login youtube` 有 2 種登入方式（lead，PR #820）：(a) 沒有參數時，開專用瀏覽器登入（REQ-MSV-081，決定 208）。找不到瀏覽器時，直接改用 (b)。5 分鐘內沒有登入時，印出 `omniplay login youtube --paste`，結束碼 1。(b) `--paste` 是沒有瀏覽器時的貼上方式（lead 決定 72）：從 stdin 讀 1 行瀏覽器的 `Cookie` request header，終端機輸入時不回顯。2 種方式寫的 cookie 檔相同。cookie 的正本存在播放器的設定目錄，權限 0600。log 只寫 cookie 的名稱與數量，不寫值。存檔路徑是 `~/.config/omniplay/youtube/cookies`，先寫暫存檔再 `rename`。內容沒有 `SAPISID` 也沒有 `__Secure-3PAPISID` 時，拒絕存檔，提示「這不是登入後的 cookie」。`omniplay logout youtube` 刪除這個檔案（`docs/youtube/plan.md` 第 2 節）。 | `cargo test` 用假的 cookie 檢查：存檔後權限 0600，內容和假 cookie 相同。用假 cookie 的值搜尋 stdout、stderr 與 log，0 筆結果，log 有名稱與數量。沒有 `SAPISID` 與 `__Secure-3PAPISID` 的假 cookie：回傳錯誤，提示「這不是登入後的 cookie」，沒有產生檔案。登出後檔案不存在。`--paste` 從 stdin 讀假 cookie，結果和上面相同。沒有參數、找不到瀏覽器時，進入 `--paste` 的貼上方式。瀏覽器方式的驗收照 REQ-MSV-081。review 檢查程式碼：cookie 不從命令列參數或環境變數讀取，寫入用暫存檔加 `rename`。 | Y-LOGIN、Y-LOGIN-BROWSER |
| REQ-YT-026 | 每次播放啟動 1 次 WebKitGTK 輔助程序，取得 PO token 後結束。有廣告時也只有這 1 次，不另外取廣告影片的 token（決定 204 第 4 點，取代決定 197 的 L4 暫定值）。輔助程序和解碼不同時執行。引擎的 `enable-media` 是 false。影音資料一律不經過引擎。播放器程序的 PSS 上限維持 300 MiB（REQ-PLAY-101）。輔助程序與它啟動的所有程序（含 WebKit 的子程序），PSS 合計不超過 800 MiB（lead 確認，`wt/lead-build/req-yt-026-pss.md`）。輔助程序在第 1 個畫面之前結束，所以和解碼不同時佔記憶體，2 者的合計不另外設上限。 | 播放 1 部影片 60 秒。log 有輔助程序的啟動與結束，結束時間早於第 1 個畫面。開始播放後，`pgrep` 找不到輔助程序。review 檢查程式碼：`enable-media` 是 false，引擎沒有收到分段資料。照 REQ-PLAY-101 量播放器程序的 PSS，結果不超過 300 MiB。輔助程序的 PSS 已由 qa 量 2 次（`docs/qa/YT-FIRST.md`「REQ-YT-026」段，NF-OBS 第 86 項）：含 WebKit 的子程序合計 554.2 MiB 與 625.1 MiB，執行 5.3 s 與 5.8 s，播放器 254.4 MiB 與 256.8 MiB。每 0.3 s 取 1 個樣本，實際的高峰可能更高。之後的驗收照這個量法：每 0.3 s 讀輔助程序與它所有子程序的 `/proc/<pid>/smaps_rollup`，取 `Pss` 合計的最大值，不超過 800 MiB（lead 確認，`wt/lead-build/req-yt-026-pss.md`）。 | Y-PLAY |
| REQ-YT-027 | 輔助程序用 WebKitGTK 載入實際的 YouTube 網頁，用網頁自己的 `WebPoClient` 取得 PO token（lead 決定 72 L2）。播放器只傳正片的影片 id（決定 204 第 4 點）。輔助程序交回播放器 3 項：PO token、token 的有效期（秒）、網頁的 `INNERTUBE_CONTEXT`（研究 2.2 節）。另附引擎的 User-Agent，給 REQ-YT-020 使用（`docs/youtube/plan.md` 第 3 節）。交回的資料不含影音資料。播放器經 stdin 把 cookie 交給引擎，引擎用不保存資料的 session。`WebPoClient` 不能用時，輔助程序回傳錯誤，由 lead 決定是否改用選項 B。 | 選做（T1 通過後）：qa 用使用者的 cookie 執行輔助程序 1 次，log 有取得 token 的紀錄與有效期，沒有 token 的值。`cargo test` 用假的輔助程序輸出檢查：播放器讀到 3 項，請求的 `INNERTUBE_CONTEXT` 和 User-Agent 和交回的值相同。review 檢查程式碼：播放器只把 cookie 交給輔助程序，輔助程序只交回上述 3 項與 User-Agent，雙方都不傳影音資料。cookie 不放在命令列參數或環境變數。輔助程序結束後，用假 cookie 的值搜尋引擎的資料目錄與暫存目錄，0 筆結果。 | Y-PLAY |
| REQ-YT-024 | 一般影片經 libav 播放。log 有 `service=youtube` 與 `path=clear`。 | 本機 qa 用使用者的帳號播放 1 部沒有廣告的一般影片 60 秒，用 `tools/headless.sh`（決定 191 的本機實測）。10 秒內出現畫面與聲音，log 有 `service=youtube` 與 `path=clear`，沒有解碼錯誤。 | Y-PLAY-WIRE |
| REQ-YT-028 | 什麼算排定了廣告（決定 204 第 2、3 點）：`player` 回應的 `adPlacements` 有 `instreamVideoAdRenderer` 或 `adSlotRenderer` 的項目時，才算實際廣告。只有 `clientForecastingAdRenderer` 的項目是預測，照常播放。不認得的 renderer 當成實際廣告，停止播放（寧可停止，也不跳過廣告播正片）。log 寫 `ads forecast_only=<n> real=<n> unknown=<n>`，只有數字。Y-ADS-PLAY 合併前：有實際廣告時停止，不播正片。SABR 出現 SSAP 的 cue point 時，也停止。2 種情況都提示「這部影片有廣告，播放器還不支援廣告」。Y-ADS-PLAY 第 1 版合併後：片頭廣告照 REQ-YT-080 播放，片中廣告照 REQ-YT-083。SSAP 照舊停止。 | `cargo test` 用假的 `player` 回應與假的 UMP 資料各播放 1 次：(1) 只有 `clientForecastingAdRenderer`：照常播放到假資料結束，log 有 `forecast_only=1 real=0 unknown=0`。(2) 有 `instreamVideoAdRenderer`：回傳上述提示，沒有送 SABR 請求，沒有建立解碼器。(3) 有 `adSlotRenderer`：同 (2)。(4) 有不認得的 renderer：同 (2)，log 有 `unknown=1`。(5) UMP 有 SSAP 的 cue point：回傳上述提示，停止送 SABR 請求，沒有再交分段給 libav。(6) 沒有 `adPlacements`，也沒有 cue point：照常播放。qa 實測：播 `fFf9Pt27mu0` 或 `xFlpdz-2oM4`（YT-OBS 判定只有預測）60 秒。這次載入出現實際廣告時，會照規則停止，換下一次載入再試，最多 3 次。 | Y-PLAY、DEF-YT-AD-FORECAST |
| REQ-YT-029 | 播放統計照 `player` 回應的 `playbackTracking` 送，值來自實際的播放狀態（spec 第 3 節）（lead 決定 204，`wt/lead-build/y-ads-play.md`）。`watchtime` 第 1 次在正片的第 1 個畫格後 3 s 送。之後間隔 10 s 送 2 次，再來每 40 s 送 1 次。暫停、跳轉、結束時立刻送。`playback` 與 `watchtime` 都帶 YouTube 的 cookie（和 `player` 請求同一份），header 的 `x-youtube-client-name`、`x-youtube-client-version` 和 `player` 請求相同。廣告播放時不送正片的 `watchtime`（Y-ADS-PLAY）。log 不寫 cookie 與網址的查詢字串。 | `cargo test` 用假時鐘：沒有暫停與跳轉時，`watchtime` 送出的時間是 3、13、23、63、103 s。暫停、跳轉、結束各送 1 次。每個統計請求都帶 cookie，2 個 header 和 `player` 請求相同。用假 cookie 的值搜尋 log，0 筆結果。log 沒有統計網址的查詢字串。Y-ADS-PLAY 加測：廣告播放期間沒有正片的 `watchtime`。 | DEF-YT-AD-FORECAST、Y-ADS-PLAY |

### 12.4 免費帳號研究

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-030 | 研究文件回答 lead 決定 71 的 6 項：(1) 引擎與身分：比較內嵌 WebKitGTK 與 CEF，寫出實際的 User-Agent 與拿到的串流格式；(2) BotGuard 在引擎內不修改地執行是否通過，PO token 怎麼傳回播放器；(3) 引擎的程序與記憶體，PSS 上限 300 MiB（REQ-PLAY-101）；(4) 廣告的取得、播放與回報；(5) 有 PO token 後顯示字幕要做的事；(6) 要使用者用免費帳號實測的項目。 | 檢查研究文件。6 項各有結論（可行、不可行、要實測）與來源。研究照 `docs/multiservice/research-template.md`。研究期間不送請求到 YouTube，不登入，不播放，不安裝引擎。`sttc_lint` 0 finding。 | R-youtube-free |

### 12.5 選片資料（Y-CATALOG）

來源是 `docs/youtube/plan.md` 第 4 節與 `docs/youtube/research.md` 第 7 節。只做資料層與單元測試，不接畫面（spec 第 7 節）。畫面由 Y-UI 照 UX-MOCKUP-YT 做。驗收都用 PR 的 CI 與假的回應，不連 YouTube（決定 191）。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-040 | `ServiceId` 加 `YouTube`，名稱是 `youtube`。現有的 `match` 只加分支。YouTube 沒有的功能回 `Unsupported`。YouTube 沒有設定檔：設定檔的函式回 `Unsupported`，設定檔畫面不顯示 YouTube。 | `cargo test`：`ServiceId::YouTube` 的名稱是 `youtube`。YouTube 的設定檔函式回 `Unsupported`。設定檔畫面的服務清單沒有 YouTube。CI 中 Netflix 與 Disney+ 的現有測試全部通過。review 檢查 diff：Netflix 與 Disney+ 的分支沒有改動。 | Y-CATALOG |
| REQ-YT-041 | 每張影片卡片有 5 個欄位：影片 id、標題、頻道名稱、長度（秒）、縮圖網址。縮圖取回應中寬度不超過 720 的最大 1 個。都超過 720 時，取最小的 1 個（lead 確認，`wt/lead-build/yt-catalog-lead-reply.md`）。直播、Shorts、會員專屬影片不在第 1 版（spec 第 1 節），資料層丟掉這些卡片，log 寫各種的數量（lead 確認，`wt/lead-build/yt-catalog-lead-reply.md`）。 | `cargo test` 用假的回應讀出卡片，5 個欄位都和假回應相同。縮圖用 2 組假資料：寬度 320、720、1280 時取 720；寬度 1280、1920 時取 1280。假回應有 1 個直播、1 個 Shorts、1 個會員專屬影片時，結果沒有這 3 張卡片，log 有 `[youtube] catalog skipped live=1 shorts=1 members=1`。 | Y-CATALOG |
| REQ-YT-042 | 首頁推薦：送 `POST /youtubei/v1/browse`，`browseId` 是 `FEwhat_to_watch`（研究第 7.2 節）。卡片照服務給的順序。 | `cargo test` 用假的 HTTP 回應：送出 1 個 `browse` 請求，`browseId` 是 `FEwhat_to_watch`。卡片的數量與順序和假回應相同。 | Y-CATALOG |
| REQ-YT-043 | 搜尋：送 `POST /youtubei/v1/search`，只帶使用者輸入的字串，不加排序或篩選參數（lead 確認，`wt/lead-build/yt-catalog-lead-reply.md`）。結果只取影片卡片，頻道與播放清單的結果第 1 版不列出（lead 確認，`wt/lead-build/yt-catalog-lead-reply.md`）。卡片照服務給的順序。 | `cargo test` 用假的 HTTP 回應：送出 1 個 `search` 請求，帶輸入的字串。假回應有 3 部影片、1 個頻道、1 個播放清單時，結果是 3 張影片卡片，順序和假回應相同。 | Y-CATALOG |
| REQ-YT-044 | 訂閱：送 `POST /youtubei/v1/browse`，`browseId` 是 `FEsubscriptions`（研究第 7.2 節）。結果是已訂閱頻道的影片卡片，不是頻道清單（lead 確認，`wt/lead-build/yt-catalog-lead-reply.md`）。 | `cargo test` 用假的 HTTP 回應：送出 1 個 `browse` 請求，`browseId` 是 `FEsubscriptions`。卡片的數量與順序和假回應相同。 | Y-CATALOG |
| REQ-YT-045 | 播放清單：資料層列出使用者的播放清單（id、標題、影片數），再依 id 讀出 1 個播放清單的影片卡片。2 種都用 `POST /youtubei/v1/browse`。列出播放清單時，`browseId` 是固定字串 `FEplaylist_aggregation`（qa `docs/qa/YT-OBS.md` 第 83 項）。讀 1 個播放清單時，`browseId` 是 `VL` 加播放清單 id（lead 補）。qa 看到的值字首是 `VLPL`，長度 36（`docs/qa/YT-OBS.md` 第 82 項）。網頁版的清單頁也列出 `WL`（稍後觀看）、`LL`（喜歡的影片）與收藏的其他人的清單（同一份紀錄）。 | `cargo test` 用假的 HTTP 回應：列出播放清單時送出 1 個 `browse` 請求，`browseId` 是 `FEplaylist_aggregation`。播放清單的 id、標題、影片數和假回應相同。讀 id 是 `PLtest` 的播放清單時，送出 1 個 `browse` 請求，`browseId` 是 `VLPLtest`，卡片的順序和假回應相同。 | Y-CATALOG |
| REQ-YT-046 | 推薦的其他影片：送 `POST /youtubei/v1/next`，帶影片 id，讀出推薦影片的卡片。下一頁：回應有 continuation token 時，資料層交回這個 token。要下一頁時，用同一種請求帶這個 token。沒有 token 時，不送下一頁的請求。 | `cargo test` 用假的 HTTP 回應：`next` 請求帶影片 id，推薦卡片和假回應相同。有 token 的假回應：下一頁請求帶同一個 token，請求的路徑和第 1 頁相同。沒有 token 的假回應：沒有送下一頁的請求。 | Y-CATALOG |
| REQ-YT-047 | 選片資料只送 `browse`、`search`、`next` 這 3 種請求（spec 第 3 節）。不送 `log_event` 等遙測請求（決定 197），不送訂閱、按讚、留言等寫入請求（spec 第 1 節）。請求的 User-Agent 照 REQ-YT-021，來源是輔助程序的 `--user-agent` 模式（lead 確認，`wt/lead-build/yt-catalog-lead-reply.md`）：這個模式只印 WebKitGTK 的預設 User-Agent 就結束，不連網路，不讀 cookie。每次啟動 omniplay 執行 1 次，結果放在記憶體，不寫檔。輔助程序不存在或失敗時，YouTube 的選片不送請求，提示「YouTube 元件沒有安裝」。程式不寫固定的 User-Agent 字串。cookie 的值不進 log（REQ-YT-025）。回應解析失敗時，回傳 `ProtocolChanged`，錯誤寫出失敗的欄位，不改用其他用戶端身分（決定 68 L5）。 | `cargo test` 用假的 HTTP 伺服器記錄 REQ-YT-042～046 的所有請求：路徑只有 `/youtubei/v1/browse`、`/youtubei/v1/search`、`/youtubei/v1/next`。所有請求的 User-Agent 和假輔助程序 `--user-agent` 模式印出的值相同，同一次執行只啟動這個模式 1 次。假輔助程序不存在、結束碼不是 0 時，各執行 1 次：沒有送出請求，回傳「YouTube 元件沒有安裝」的提示。用假 cookie 的值搜尋 log，0 筆結果。3 種損壞的假回應（缺少影片 id、欄位種類錯誤、JSON 被截斷）各回傳 `ProtocolChanged`，錯誤有欄位名稱。review 檢查程式碼：沒有其他請求路徑，沒有其他用戶端名稱，沒有固定的 User-Agent 字串，`--user-agent` 模式沒有網路請求，不讀 cookie，不寫檔。 | Y-CATALOG |

### 12.6 YouTube 畫面（Y-UI、Y-UI-WATCH、Y-CATALOG-NEXT）

來源是 lead 決定 199（使用者送出 UX-MOCKUP-YT 的確認表單，勾選紀錄 `docs/design/confirmations/UX-MOCKUP-YT-20261225-062025.json`）。示意稿是 `docs/design/UX-MOCKUP-YT.html` 的版本 2（PR #701）。

共通規則：

- 版面照版本 2 網頁式格狀，各區不混用（決定 199 第 1 點）。尺寸、顏色、字級由 design 寫在 `docs/design/<TaskID>.md`。
- YouTube 是獨立分頁（M2）。YouTube 的影片不進 Netflix 與 Disney+ 的合併清單（決定 199 第 2 點）。
- 只讀。不送訂閱、按讚、留言、加入清單等寫入請求（spec 第 1 節，決定 199 第 4 點）。示意稿的「訂閱」「加入清單」按鈕不做。
- 不用 YouTube 的商標、標誌、品牌配色與專用字型。服務名稱只用純文字（REQ-MSV-004）。
- 縮圖用 `GET` 下載回應中的圖片網址。主機只用回應指定的（例如 `i.ytimg.com`）。不帶 cookie，不帶 PO token。快取放海報快取的目錄（lead 決定 99）。spec 第 3 節已加這種請求（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。
- 驗收的方式照決定 191：邏輯用 PR 的 CI 與假資料。畫面由本機 qa 用 `tools/headless.sh` 加 `--fake` 檢查。真實帳號只在 REQ-YT-061、067 各實測 1 次。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-060 | 上方列在「全部｜Netflix｜Disney+」之後加「YouTube」分頁，只用純文字。按下後進入 YouTube 的畫面。「全部」與合併模式的繼續觀看、首頁同類排、我的清單、搜尋都不含 YouTube 的影片（決定 199 第 2 點）。拆開模式也是同一個分頁。Windows 版沒有 WebKitGTK（spec 第 1 節），不顯示這個分頁（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。YouTube 的播放不寫進本機播放紀錄（第 13.2 節）（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。 | `cargo test` 用假資料（Netflix、Disney+ 與 YouTube 各 5 張卡片）：合併模式的首頁、我的清單、搜尋結果與「全部」篩選中，YouTube 卡片數都是 0。播放 1 部 YouTube 假影片後，`play_history.json` 沒有新的項目。qa 用 `tools/headless.sh` 開 `browse --fake`：上方列有「YouTube」分頁，按下後出現 REQ-YT-061 的畫面。Windows 的 CI build：分頁清單沒有 YouTube。 | Y-UI |
| REQ-YT-061 | YouTube 畫面的左側導覽有「首頁」「訂閱」「播放清單」3 項。目前的項目有醒目標示。示意稿另有「稍後觀看」「紀錄」2 項，不在 Y-CATALOG 的範圍，第 1 版不做（pm 決定，0.21.0 不開任務，使用者要求時再登錄）。用滑鼠與鍵盤都能選：方向鍵移動焦點，`Enter` 開啟。 | qa 用 `browse --fake` 依序選 3 項：主區換成對應的頁，導覽的標示跟著移動。只用鍵盤再做 1 次，結果相同。qa 用使用者的 cookie 實測 1 次（決定 191 的本機實測）：首頁、訂閱、播放清單各出現至少 1 張卡片。 | Y-UI |
| REQ-YT-062 | 首頁是 REQ-YT-042 的卡片格，照服務給的順序。每張卡片有縮圖、縮圖右下角的長度、標題（最多 2 行）、頻道名稱。回應有觀看次數與上傳時間的文字時，接在頻道名稱後面，照原樣顯示；沒有時不顯示（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。示意稿的主題篩選列（全部、音樂等）第 1 版不做（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。使用者後來要求，改照 REQ-YT-130～132 做（Y-HOME-CHIPS）。捲到最下面時，用 continuation token 載入下一頁（REQ-YT-046）。按下卡片開啟播放頁（REQ-YT-066）。 | `cargo test` 用假回應：卡片的順序與 4 個欄位和假回應相同。有觀看次數與上傳時間的卡片顯示這 2 項，沒有的卡片不顯示。捲到最下面送出 1 個下一頁的請求，沒有 token 時不送。qa 用 `browse --fake` 檢查：格狀排列，卡片有上述欄位，按下卡片開啟播放頁。 | Y-UI |
| REQ-YT-063 | 在 YouTube 分頁中，上方列的搜尋框只搜尋 YouTube（REQ-YT-043）。結果是清單：左邊縮圖，右邊標題、頻道名稱、觀看次數與上傳時間、說明的摘要。摘要和觀看次數只在回應有時顯示（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。只列影片。示意稿的「影片｜頻道｜播放清單｜本週」篩選不做（REQ-YT-043，lead 確認）。捲到最下面時載入下一頁。在其他分頁搜尋時，結果不含 YouTube（REQ-YT-060）。 | `cargo test` 用假回應：YouTube 分頁的搜尋只送 `search` 請求，沒有送 Netflix 或 Disney+ 的搜尋。結果的順序和假回應相同。在「全部」搜尋時，沒有送 YouTube 的 `search` 請求。qa 用 `browse --fake` 檢查：結果是清單，沒有篩選列。 | Y-UI |
| REQ-YT-064 | 「訂閱」頁是 REQ-YT-044 的影片卡片格，標題是「訂閱的最新影片」。示意稿上方的頻道頭像列要有頻道清單，不在 REQ-YT-044 的範圍，第 1 版不做（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。「播放清單」頁是 REQ-YT-045 的清單格：每格有縮圖、縮圖上的影片數、標題。按下 1 個播放清單，主區換成它的影片卡片格。 | `cargo test` 用假回應：訂閱頁的卡片和假回應相同。播放清單的格數、影片數、標題和假回應相同。按下 1 個播放清單，送出 1 個 `browse` 請求，卡片和假回應相同。qa 用 `browse --fake` 檢查 2 個頁的版面。 | Y-UI |
| REQ-YT-065 | YouTube 畫面的狀態：(1) 沒有登入：用未登入模式（REQ-YT-095）（lead 決定 209，`wt/lead-build/y-anon.md`）。首頁、搜尋、播放照常。訂閱、播放清單、觀看紀錄顯示「登入後可用」與 1 個「登入」按鈕，不送請求。(2) 輔助程序不存在或失敗：顯示「YouTube 元件沒有安裝」（REQ-YT-047）。(3) 協定解析失敗：顯示「服務協定改變」。(4) 結果是 0 筆：顯示「沒有結果」。(5) 1 張卡片缺少必要欄位時，只丟掉這張卡片，log 寫丟掉的數量，其他卡片照常顯示。回應有項目但 1 張都讀不出來時，才是 (3)（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。 | `cargo test` 各做 1 次 (1)～(5)：(1) 沒有 cookie 檔：首頁送出不帶 cookie 的 `browse` 請求。假回應有卡片時顯示卡片。訂閱與播放清單的狀態是「登入後可用」，沒有送出請求。(2) 假輔助程序結束碼不是 0：狀態是「YouTube 元件沒有安裝」。(3) JSON 被截斷：狀態是「服務協定改變」。(4) 0 張卡片：狀態是「沒有結果」。(5) 5 張卡片中 1 張沒有影片 id：顯示 4 張，log 有丟掉 1 張。5 張都沒有影片 id：狀態是「服務協定改變」。qa 用 `browse --fake` 看 (1) 與 (4) 的畫面。 | Y-UI、Y-ANON |
| REQ-YT-066 | 播放頁的版面照版本 2：左邊是播放器，下面依序是標題、頻道名稱、說明（含章節）、留言。右邊是推薦的其他影片清單（REQ-YT-046）。播放用 Y-PLAY-WIRE 的播放路徑。按下推薦的影片，換成那部影片的播放頁。示意稿的「訂閱」「加入清單」按鈕不做。 | qa 用 `browse --fake` 開 1 部假影片的播放頁：版面有上述 6 區，沒有「訂閱」「加入清單」按鈕。按下推薦的第 1 部，播放頁換成那部影片。 | Y-UI-WATCH |
| REQ-YT-067 | 章節：`next` 的回應有章節時，說明區顯示章節清單，每項是開始時間與標題。目前播放的章節有醒目標示。按下 1 個章節，跳到它的開始時間（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。回應沒有章節時，不顯示章節區（決定 199 第 3 點）。 | `cargo test` 用有 3 個章節的假回應：章節清單的時間與標題和假回應相同。播放位置在第 2 個章節內時，標示是第 2 項。按下第 3 項，播放位置跳到它的開始時間，誤差 1 s 以內。沒有章節的假回應：沒有章節區。qa 用使用者的 cookie 實測 1 部有章節的影片：章節清單和網頁版相同，按下 1 項會跳到那裡。 | Y-UI-WATCH |
| REQ-YT-068 | 說明：顯示 `next` 回應的說明文字。超過 3 行時收合，有「更多」可以展開（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。說明中的連結只顯示文字，按下不開瀏覽器（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。 | `cargo test` 用 10 行說明的假回應：預設顯示 3 行與「更多」，按下後顯示全部 10 行。2 行說明的假回應：沒有「更多」。qa 用 `browse --fake` 檢查：按下連結文字沒有開啟其他程式。 | Y-UI-WATCH |
| REQ-YT-069 | 留言預設收合，顯示「留言」。回應有留言數時，接在後面顯示。使用者按下時，才送 1 次留言的接續請求，顯示留言者、內容、時間。捲到留言的最下面時，才送下一頁的請求。再按 1 次收合。同一個播放頁再展開時，不重送請求（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。離開播放頁時丟掉留言。回覆的串不展開（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。沒有輸入框，不送留言、按讚、回覆（決定 199 第 3、4 點）。 | `cargo test` 用假的 HTTP 伺服器：開啟播放頁後，留言的接續請求是 0 個。按下「留言」，送出 1 個。再收合再展開，仍是 1 個。捲到最下面，送出第 2 個，帶回應的 token。沒有 token 時不送。請求的路徑只有 `next`。qa 用 `browse --fake` 檢查：預設收合，展開後有留言，畫面沒有輸入框。 | Y-UI-WATCH |
| REQ-YT-070 | 廣告播放中的播放頁照版本 2：播放器上一直顯示「廣告」標示、「第 n 則，共 m 則」與剩餘秒數。可以略過的廣告在略過時間前顯示「n 秒後可略過」，之後顯示「略過廣告」按鈕（REQ-YT-022）。不可以略過的廣告只有倒數。沒有「跳過全部廣告」。標題後面加「（廣告後開始）」。說明、章節與留言在廣告期間收起，推薦清單照常顯示。廣告期間進度條不能拖曳，鍵盤的跳轉（左右鍵、數字鍵）也不作用。略過只能用服務允許時出現的略過按鈕（決定 84 L1）（lead 確認，`wt/lead-build/yt-ui-lead-reply.md`）。 | `cargo test` 用假的廣告排程（2 則，第 1 則 5 s 後可略過，第 2 則不可略過）：第 1 則開始後 5 s 前狀態是「n 秒後可略過」，之後是「略過廣告」。按下後直接回到正片，第 2 則不播（REQ-YT-081）。不按時，第 2 則的標示是「第 2 則，共 2 則」，沒有略過按鈕。廣告期間拖曳進度條、按左右鍵、按數字鍵各 1 次，播放位置都不變。說明、章節、留言是收起的狀態。qa 用 `browse --fake` 的假廣告檢查畫面。前提是 Y-ADS-PLAY 合併。 | Y-UI-WATCH |
| REQ-YT-071 | 資料層從 `next` 的回應讀出 3 項：章節（開始時間、標題）、說明文字、推薦影片的卡片（REQ-YT-046）。回應沒有章節時，章節是空的，不是錯誤。觀看次數與上傳時間的文字也一起讀出，給 REQ-YT-062、063 使用。 | `cargo test` 用假回應：章節的數量、時間、標題和假回應相同。說明文字和假回應相同。沒有章節的假回應回傳空清單，不回傳錯誤。 | Y-CATALOG-NEXT |
| REQ-YT-072 | 留言用 `next` 的接續請求取得（決定 199 第 4 點）。資料層提供 2 個函式：讀第 1 頁，讀下一頁。每頁回傳留言（留言者、內容、時間）、留言數（回應有時）與下一頁的 token。資料層自己不送請求，只在畫面呼叫時送。只讀：沒有送留言、按讚、回覆的函式。請求路徑只有 `next`，不送 `log_event`（決定 197）。解析失敗回傳 `ProtocolChanged`，寫出失敗的欄位。 | `cargo test` 用假的 HTTP 伺服器：建立資料層後請求數是 0。讀第 1 頁送出 1 個 `next` 請求，帶 `next` 回應中留言區的 token。讀下一頁帶上一頁的 token。留言的欄位與數量和假回應相同。2 種損壞的假回應各回傳 `ProtocolChanged`，有欄位名稱。review 檢查程式碼：沒有寫入請求的函式，沒有其他請求路徑。 | Y-CATALOG-NEXT |

### 12.7 廣告（Y-ADS-PLAY 第 1 版、Y-ADS-MIDROLL）

來源是 lead 決定 204、`docs/qa/YT-OBS.md` 與技術段落 `wt/lead-build/y-ads-play.md` 第 2 節。驗收的邏輯用 PR 的 CI、假的 `player` 回應與假的 UMP 資料，不連網路。帳號實測見 REQ-YT-022。畫面的樣式由 design 先寫 `docs/design/Y-ADS-PLAY.md`。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-080 | 片頭廣告（播放位置 0 的 `adPlacements`）照原樣播放。播放器從 `player` 回應讀每則廣告的 `externalVideoId`、長度、略過時間（`skipOffsetMilliseconds`）與 `pings` 清單。廣告的影音和正片在同一條 SABR 送來（決定 204 第 4 點，T2 判定 B）。播放器照 `MEDIA_HEADER` 的 `video_id` 分出廣告與正片的分段。先把廣告的分段交給 engine，廣告播完再交正片的分段。正片的分段可以先收進緩衝，但廣告播完才開始播。廣告與正片的格式（itag）不同時，engine 在廣告結束時換成正片的軌。片頭廣告不只看 `adPlacements` 的位置 0（lead 決定 218，`docs/qa/Y-ADS-OBS6.md`：`awUH8xkJlAw` 沒有位置 0 的項目，仍有片頭廣告）。清單外的廣告（lead 決定 245 第 4 點）：正片開始前收到的分段，`MEDIA_HEADER` 的影片 id 不是正片，也不是 `player` 回應裡任何 1 則廣告的 `externalVideoId`。這時停止播放，顯示 `ADS_MSG`（「這部影片有廣告，播放器還不支援廣告」）。不播這段，也不丟掉這段的分段改播正片。log 記 1 行 `unlisted ad: stop`，只記數字與影片 id 的前幾碼。播放前不先等 SABR 回應找清單外的廣告：第 1 個 SABR 請求在 engine 載入時才送。之後再觀察到清單外的廣告時，lead 重新判斷要不要播。未命名的 part 57、67 只在有片頭廣告時出現。log 只記這 2 個 part 的長度與出現時間，不解讀內容，不當判斷的依據。 | `cargo test` 用 2 則片頭廣告的假資料：播放順序是廣告 1、廣告 2、正片。廣告結束前，正片的分段沒有交給 engine 播放。2 則廣告與正片的 itag 都不同時，3 段都播完，沒有解碼錯誤。沒有 `adPlacements` 的假資料，UMP 先送清單外影片 id 的分段，再送正片：播放停止，結果是 `ADS_MSG`。沒有任何正片的分段交給 engine 播放。log 有 1 行 `unlisted ad: stop`。qa 比較開播到第 1 個畫格的時間（照 r959 的方法）：已登入時，平均和 v0.23.0 相差 0.2 s 以內（TD-YT-UNLISTED-NOWAIT）。有 part 57、67 的假資料：log 有它們的長度與出現時間，播放順序和沒有這 2 個 part 時相同。qa 未登入實測（lead `wt/lead-build/y-ads-priority.md`，YouTube 不用租約，`tools/headless.sh`）：用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`，沒有 cookie 檔。播 1 部這次載入有片頭廣告的影片（候選同 REQ-YT-022），最多試 5 次。廣告完整播放後，正片開始，再播 60 秒，沒有錯誤。log 有 `mode=anon`。 | Y-ADS-PLAY、TD-YT-UNLISTED-NOWAIT |
| REQ-YT-081 | 廣告播放時，控制列一直顯示「廣告」標示、「第 n 則，共 m 則」與剩餘秒數，文字和 REQ-YT-070 相同（lead 確認）。廣告期間不能跳轉：拖曳進度條、左右鍵、數字鍵都不作用。可以略過的廣告在略過時間前顯示「n 秒後可略過」，到了略過時間才顯示「略過廣告」按鈕。沒有略過時間的廣告，整則都沒有按鈕，只有倒數。使用者按下時，送這則廣告的 `skipPings`，直接回到正片。同一時段的下一則廣告也不播（決定 204 第 8 點，T5 的觀察）。不自動略過，不提前顯示按鈕。版面照現有的播放器控制列，不用品牌配色。 | `cargo test` 用假資料：(1) 略過時間 5 s 的廣告：5 s 前沒有按鈕，顯示「n 秒後可略過」。5 s 後 500 ms 內出現「略過廣告」按鈕。(2) 按下：送出 `skipPings` 的每個網址各 1 次，下一個播的是正片，第 2 則廣告沒有播。不按時，廣告播完，沒有 `skipPings`。(3) 沒有略過時間的廣告：整則都沒有按鈕。(4) 廣告期間拖曳進度條、按左右鍵、按數字鍵各 1 次，播放位置都不變。2 則廣告的第 1 則，控制列的文字是「廣告」、「第 1 則，共 2 則」與剩餘秒數。 | Y-ADS-PLAY |
| REQ-YT-082 | 廣告回報照 `player` 回應裡這則廣告的 `pings` 清單，在實際發生的事件送（決定 204 第 7 點）。事件與清單：曝光 `impressionPings`、開始 `startPings`、四分位 `firstQuartilePings`～`thirdQuartilePings`、完成 `completePings`、`progressPings`（照 `offsetMilliseconds`）、略過 `skipPings`、關閉 `closePings`、錯誤 `errorPings`、暫停 `pausePings`、繼續 `resumePings`、靜音 `mutePings`、取消靜音 `unmutePings`。時間用 engine 實際的播放位置，不估計。`activeView*` 的清單不送（要網頁腳本算的數值，播放器沒有）。`www.youtube.com` 的網址帶 YouTube 的 cookie，其他主機不帶 cookie。送出在獨立的執行緒，失敗只記 log，不擋播放。不送 `log_event`（決定 197）。log 只寫清單名稱與主機，不寫網址的查詢字串。 | `cargo test` 用假的 HTTP 伺服器播放 1 則廣告：每個發生的事件送出對應清單的每個網址各 1 次。`progressPings` 的送出時間和 `offsetMilliseconds` 相差 1 s 以內。`activeView*` 的網址 0 次。非 `www.youtube.com` 的請求沒有 cookie。回報伺服器回 500 時，廣告與正片照常播放，log 有錯誤。log 沒有查詢字串與 cookie 的值。review 檢查程式碼：請求的網址只來自 `pings` 清單與 spec 第 3 節的表，沒有 `log_event`。 | Y-ADS-PLAY |
| REQ-YT-083 | 片中廣告（第 2 版，lead `wt/lead-build/y-ads-priority.md`，使用者決定先做有廣告的影片能播）：播放到 `adPlacements` 的時間位置時，送 `POST /youtubei/v1/player/ad_break`（決定 204 第 5 點）。回應照 REQ-YT-028 判斷。(1) 只有預測（`clientForecastingAdRenderer`）：照常播放。(2) 有實際廣告：照 REQ-YT-080 的方式播廣告。正片停在這個時間位置，緩衝裡超過這個位置的正片分段先不播。廣告依序播完後，正片從這個位置接著播。使用者的跳轉跳過片中位置時（跳到這個位置之後 1 s 以上），這個時段的廣告照樣播完。播完後，正片從使用者跳到的位置接著播，不退回片中位置。跳轉不會讓這個時段變成「已播」而沒有播廣告（lead 准，`wt/lead-build/r955.md` 必查 1）。控制列與略過照 REQ-YT-081，回報照 REQ-YT-082，廣告的分段收不到或解碼失敗照 REQ-YT-084 停止。(3) 同一個時間位置只送 1 次 `ad_break`，播過的廣告時段不再播。正片開始播以後，正片 stage 重取的 player 回應才第 1 次出現片頭廣告的位置時，不送 `ad_break`，照常播放。原因：正片已經開始，片頭廣告的時間已過（lead 決定 240 第 3 點 (c)）。有登入與未登入（REQ-YT-095）都照同樣的規則。未登入時請求不帶 cookie。(4) SSAP 照舊停止（REQ-YT-028）。廣告的影音怎麼送來（同一條 SABR，或另外的請求）是 [待觀察]，技術做法由 lead 定。Y-ADS-MIDROLL 是 blocked，條件是觀察到 1 次實際播出的片中廣告（lead 決定 218，`docs/qa/Y-ADS-OBS6.md`：5 部影片的 `ad_break` 回應都只有預測）。實際廣告的送法沒有資料，不先寫做法。qa 之後的 YouTube 實測遇到片中廣告時，照 `wt/lead-build/y-ads-obs6.md` 記錄。Y-ADS-MIDROLL 合併前照第 1 版：有實際廣告時停止播放，提示「這部影片有片中廣告，播放器還不支援」，不跳過廣告播正片。 | `cargo test` 用假資料，正片 120 s，片中廣告位置在 30 s，有登入與未登入（暫時的 `HOME`，沒有 cookie 檔）各做 1 次：(1) 播放位置到 30 s：送出 1 個 `ad_break` 請求。未登入時沒有 `Cookie` header。(2) 回應只有 `clientForecastingAdRenderer`：照常播放，沒有播廣告。(3) 回應有 2 則 `instreamVideoAdRenderer`：播放順序是正片到 30 s、廣告 1、廣告 2、正片從 30 s 開始（誤差 1 s 以內）。廣告結束前，30 s 以後的正片分段沒有交給 engine 播放。(4) 在第 1 則按「略過廣告」：第 2 則沒有播，正片從 30 s 開始。(5) 廣告的分段損壞：停止，回傳錯誤，正片沒有接著播。(6) 播完回到正片後往回跳到 20 s 再播過 30 s：沒有第 2 個 `ad_break` 請求。(7) 第 1 次 player 回應沒有片頭廣告的位置，正片開始播以後，正片 stage 重取的回應才有片頭廣告的位置：沒有送 `ad_break`，正片照常播放。(8) 回應有 2 則 `instreamVideoAdRenderer`，正片播到 20 s 時跳到 50 s：送出 1 個 `ad_break` 請求。播放順序是廣告 1、廣告 2、正片從 50 s 開始（誤差 1 s 以內）。正片沒有退回 30 s。廣告結束前，正片的分段沒有交給 engine 播放。qa 實測（YouTube 不用租約，`tools/headless.sh`）：有登入（決定 191 的本機實測）與未登入（暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`，沒有 cookie 檔）各 1 次。找 1 部這次載入有片中廣告的影片，最多試 5 次。候選影片是 [待觀察]，qa 先在網頁版找。廣告完整播放後，正片從廣告前的位置接著播，再播 60 秒，沒有錯誤。 | Y-ADS-PLAY、Y-ADS-MIDROLL |
| REQ-YT-084 | 廣告的分段收不到或解碼失敗時，整部影片停止，提示錯誤。不跳過廣告播正片（決定 197）。 | `cargo test` 讓假的 UMP 資料缺少廣告的分段，或廣告分段的資料損壞，各執行 1 次：都回傳錯誤，正片的分段沒有交給 engine 播放。 | Y-ADS-PLAY |

### 12.8 畫質、連續播放、續播、登入失效

來源是 lead 的盤點 `wt/lead-build/yt-fill-local.md` 第 2 節（2026-12-25）。界線照 lead 的表。標 [待觀察] 的項目由 qa 在網頁版觀察後補。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-090 | 播放器從 `player` 回應的格式清單選畫質。只選不加密的格式（決定 59）。候選是 MP4 的 H.264（`avc1`）與 AV1（`av01`）。VP9 不做，因為 VP9 只有 WebM（lead 決定 207，`wt/lead-build/lead-yt5-reply.md`）。AV1 只選 8 bit、不是 HDR 的格式：`av01` 的位元深度欄位是 `08`，也沒有 HDR 的 `colorInfo`。AV1 的解碼器先用 `libdav1d`，沒有時用 libav 內建的 `av1`，2 個都沒有時不選 AV1。選法：不超過上限的最高解析度優先。同一個解析度有 H.264 時選 H.264，只有 AV1 的解析度才選 AV1（lead 決定 207，`wt/lead-build/lead-yt5-reply.md`）。上限是顯示器實際的高度與設定值的較小值，設定值預設 1080（lead 決定 207，`wt/lead-build/lead-yt5-reply.md`）。log 印 1 行 `[youtube] format itag=<n> codec=<名稱> height=<n>`。 | `cargo test` 用假的格式清單：(1) 上限 1080，有 1080p 的 H.264 與 AV1：選 H.264 1080p。(2) 上限 2160，2160p 只有 AV1：選 AV1 2160p。(3) 2160p 的 AV1 是 10 bit 或有 HDR 的 `colorInfo`：不選，改選下一個解析度。(4) 沒有 AV1 的解碼器：不選 AV1。(5) 顯示器高度 1080、設定值 2160：上限是 1080。(6) 有加密訊號的格式：不選。qa 實測（決定 191 的本機實測，`tools/headless.sh`）：設定值改成 2160，各播 1 部有 1440p、2160p 的一般影片 60 s。執行 `tools/measure.sh '^\./target/release/omniplay yt-play' 60`，記錄 CPU、PSS 與掉格。1080p 照 REQ-PLAY-100、102：avg CPU ≤ 40%，丟棄的畫面少於 1%。1440p、2160p 也符合這 2 個數值時，lead 再提高設定值的預設（lead 決定 207，`wt/lead-build/lead-yt5-reply.md`）。 | Y-FORMATS |
| REQ-YT-091 | 播放器選單（`player_menu.rs`）有「畫質」項目。清單是「自動」加上 REQ-YT-090 可以選的解析度，由高到低。預設是「自動」，照 REQ-YT-090 的規則選。不能選的解析度不列出。使用者選 1 個解析度時，播放器從目前的位置重開 SABR，用這個解析度繼續播。選的畫質只用在這部影片，不存檔（lead 決定 207，`wt/lead-build/lead-yt5-reply.md`）。版面由 design 定。 | `cargo test` 用假資料：選單的項目是「自動」與可以選的解析度，順序由高到低。選 720p 後，新的 SABR 請求用 720p 的格式，開始位置和選的時候的位置相差 1 s 以內。換下一部影片時，畫質回到「自動」。qa 實測：播放中選 1 次 720p 再選回「自動」，畫面與聲音照常，log 的 `height` 跟著改變。 | Y-QUALITY-MENU |
| REQ-YT-092 | 從播放清單開始播放時，1 部影片播完後，馬上接著播清單的下一部，照清單的順序。沒有倒數，沒有「取消」按鈕，和網頁版相同（qa `docs/qa/YT-FILL-OBS.md` 第 1 節：間隔不到 0.3 s，沒有倒數的畫面，`next` 也沒有倒數的欄位）。清單的順序與目前的位置用 `next` 回應的 `contents.twoColumnWatchNextResults.playlist.playlist`：`currentIndex`（從 0 開始）、`totalVideos`、`isInfinite`。`currentIndex + 1 < totalVideos` 時開下一部（lead 判斷，`wt/lead-build/yt-fill-obs-lead.md`）。清單的最後 1 部播完後，停在播放頁，不自動播清單外的影片（網頁版停在結尾，顯示建議影片）。推薦的其他影片不自動播放。從播放清單以外的地方開始播放時，播完就停止。網頁版有自動播放開關，清單的接續和這個開關無關（同一份紀錄）。清單外的自動播放不做：觀察的帳號開關是關閉的，沒有紀錄。播放器不做這個開關。下一部有廣告時，照 REQ-YT-022 播放。全螢幕播到底、接著播清單的下一部時，保持全螢幕，和 `Shift`+`N`（REQ-PLAY-075）與 REQ-UX-035 相同（lead 確認，issue #897）。 | `cargo test` 用有 3 部影片的假播放清單與假的 `next` 回應：(1) 從第 1 部開始，第 1 部結束後 1 s 內送出第 2 部的 `player` 請求，沒有倒數的狀態。第 2、3 部依序播放。(2) 第 3 部結束後，沒有新的 `player` 請求，畫面是播放頁。(3) 從第 2 部開始（`currentIndex` 是 1），接著播第 3 部。(4) 從首頁或推薦開始播放的影片，播完後沒有新的 `player` 請求。(5) 第 1 部在全螢幕播到底：第 2 部開始時仍是全螢幕，log 沒有 `window restore`。qa 實測 1 次：用 1 個公開的播放清單，從倒數第 2 部開始，看最後 2 部依序播完後停止。 | Y-AUTOPLAY-NEXT |
| REQ-YT-093 | 續播照網頁版（lead 判斷，`wt/lead-build/yt-fill-obs-lead.md`）：卡片有 `watchEndpoint.startTimeSeconds` 時，按下卡片從這個秒數開始播。欄位在 `lockupViewModel` 的 `rendererContext.commandContext.onTap.innertubeCommand.watchEndpoint.startTimeSeconds`（qa `docs/qa/YT-FILL-OBS.md` 第 2 節，觀看紀錄頁的 `browse` 回應）。卡片沒有這個欄位時從 0 開始。直接用 id 開片時不續播，從 0 開始（網頁版直接開網址也不續播，`player` 與 `next` 沒有續播位置）。位置在片尾前 5 s 以內時，從 0 開始。卡片的進度條用 `thumbnailOverlayProgressBarViewModel.startPercent`。首頁與訂閱的卡片有沒有這個欄位，qa 沒有看 [待觀察]，有就用。卡片沒有續播位置時，從 0 開始。第 1 版只保證有觀看紀錄頁以後才有續播的卡片（lead 決定，`wt/lead-build/yt-094-093-lead.md`）。觀看紀錄頁第 1 版不做（REQ-YT-061）。swe 在 PR 內文寫真實帳號的首頁與訂閱有沒有這個欄位，只記欄位名稱。不寫本機紀錄（REQ-YT-060）。播放位置要經統計請求回報給服務，觀看紀錄的位置才會更新。現有的統計請求有沒有送播放位置，由 swe 確認，寫在 PR 內文。 | `cargo test` 用假的 `browse` 與 `player` 回應：(1) 卡片的 `startTimeSeconds` 是 430、影片 797 s：開始位置是 430 s，誤差 1 s 以內。卡片的進度條是 `startPercent` 的值。(2) 卡片沒有這個欄位：從 0 s 開始。(3) `yt-play <id>` 直接開片：從 0 s 開始。(4) `startTimeSeconds` 是 794、影片 797 s：從 0 s 開始。驗收只用假的回應，不要求真實帳號的首頁有這個欄位（lead 決定，`wt/lead-build/yt-094-093-lead.md`）。選做：真實帳號有帶這個欄位的卡片時，qa 開啟 1 次，開始位置和網頁版觀看紀錄的連結相差 5 s 以內。 | Y-RESUME |
| REQ-YT-094 | YouTube 的 cookie 過期或失效時，播放器不當機，也不擋播放（lead 決定 209，`wt/lead-build/y-anon.md`）。未登入的訊號是回應的 `responseContext.mainAppWebResponseContext.loggedOut` 是 true。`player`、`next`、`browse` 的回應都有（qa `docs/qa/YT-FILL-OBS.md` 第 3 節，lead 確認）。首頁的內容不能用來判斷登入狀態。未登入的首頁可能只有提示，也可能有影片（qa `docs/qa/Y-ANON-OBS.md`）。收到 `loggedOut` 是 true 時：先照 REQ-MSV-084 背景更新 1 次。成功時用新的 cookie 繼續。失敗時改用未登入模式（REQ-YT-095），顯示不擋畫面的提示「登入已失效，可以重新登入」，有「重新登入」按鈕。播放照常，不停止。這取代原本「開登入失效畫面」的做法（決定 209 第 3 點）。「重新登入」執行專用瀏覽器的登入（REQ-MSV-081）。登入成功後，YouTube 分頁改回登入模式，重新讀目前的頁。沒有 cookie 檔不是失效，直接用未登入模式，不顯示這個提示。`player` 的 `playabilityStatus.status` 不是 `OK`（例如 `LOGIN_REQUIRED`）時，照 REQ-YT-095 停止並提示登入。log 寫 `service=youtube logged_out=1 status=<值>` 與 `mode=anon` 或 `mode=login`，不寫路徑與 cookie 的值。現在的行為由 swe 先確認，寫在 PR 內文。 | `cargo test` 用假的 HTTP 回應：(1) `browse` 的 `loggedOut` 是 true，假的背景更新失敗：YouTube 分頁改用未登入模式，首頁有卡片，畫面有「登入已失效，可以重新登入」的提示，沒有登入失效畫面。程序沒有結束，沒有 panic。(2) 播放中 `player` 的 `loggedOut` 是 true、`status` 是 `OK`：播放照常，啟動 1 次背景更新。背景更新失敗時出現同樣的提示，播放沒有停止，log 有 `logged_out=1 status=OK`。(3) 背景更新成功：沒有提示，之後的請求帶新的 cookie。(4) 按「重新登入」並登入成功（假的 `Cdp`）：提示消失，log 有 `mode=login`。(5) 沒有 cookie 檔：沒有提示，log 有 `mode=anon`。測試用的 cookie 檔放在暫時的 `XDG_CONFIG_HOME`，不碰真實的 cookie 檔（REQ-CLI-063）。qa 用 `browse --fake` 的登入失效假資料看提示。 | DEF-YT-RELOGIN |
| REQ-YT-095 | YouTube 未登入模式（lead 決定 209，`wt/lead-build/y-anon.md`）：沒有 cookie 檔，或 cookie 失效又更新失敗時（REQ-YT-094），首頁、搜尋、播放照常可以用。請求不帶 cookie。依據是 YT-FILL-OBS 第 3 節：未登入時 `player` 的 `status` 是 `OK`。首頁照網頁版（lead 判斷，`wt/lead-build/y-anon-obs-lead.md`，qa `docs/qa/Y-ANON-OBS.md`）：(a) 全新的未登入訪客，首頁只有提示（`feedNudgeRenderer`），0 部影片，焦點在搜尋欄位。(b) 同一次執行中播過影片，播放結束回到 YouTube 分頁時，首頁還是提示就重讀 1 次首頁。服務回影片就顯示影片。(c) 每次播放結束最多重讀 1 次。首頁已經有影片時不重讀。(d) log 印 `youtube home reload after=play`。(e) 不另外送請求製造觀看紀錄。服務在播放後回不回影片是 [待觀察]（網頁版播 30 s 後有 40 部左右，只觀察 1 個訪客）。登入只用來解鎖這些功能：訂閱、播放清單、觀看紀錄、續播位置（REQ-YT-093）、年齡限制與會員影片。未登入時，訂閱、播放清單與觀看紀錄的頁顯示「登入後可用」與 1 個「登入」按鈕，不送請求。按鈕執行專用瀏覽器的登入（REQ-MSV-081）。PO token 用 `omniplay-ytbg` 的不保存資料 session（`ephemeral=true`）。服務回的 `visitorData` 只放在記憶體，同一次執行的請求共用，程式結束就丟掉，不寫檔。`playabilityStatus.status` 不是 `OK` 時（例如服務要求確認不是機器人的 `LOGIN_REQUIRED`），停止播放，提示可以登入。不自動重試，不換用戶端身分。廣告照服務的規則播（REQ-YT-022）。Y-ADS-PLAY 2b 合併前，有廣告的影片照現有的規則停止並提示（REQ-YT-028）。User-Agent 不變，請求是網頁用戶端的公開協定（決定 56）。log 寫 `youtube mode=anon` 或 `mode=login`，不寫 cookie 與 `visitorData` 的值。 | `cargo test` 用暫時 `HOME`，沒有 cookie 檔，用假的 HTTP 回應：(1) 首頁送出 1 個 `browse` 請求，沒有 `Cookie` header。假回應是提示時，畫面是提示，焦點在搜尋欄位。(2) 搜尋 1 個詞，送出 `search` 請求，沒有 `Cookie` header，有結果。(3) 訂閱、播放清單的狀態是「登入後可用」，沒有送出請求。(4) 播放：`player` 請求沒有 `Cookie` header，假輔助程序收到 `ephemeral=true`。(5) 第 1 個回應的 `visitorData` 用在同一次執行之後的請求。暫時 `HOME` 下沒有含這個值的檔案。log 沒有這個值，有 `mode=anon`。(6) `player` 回 `LOGIN_REQUIRED`：停止，提示登入，沒有第 2 個 `player` 請求。(7) 假的 source 第 1 次回提示，第 2 次回 3 張卡片：播放結束後首頁有 3 張卡片，log 有 1 行 `youtube home reload after=play`。(8) 假的 source 每次都回提示：播放結束後只多 1 個 `browse` 請求。(9) 首頁第 1 次就有卡片：播放結束後沒有新的 `browse` 請求。qa 實測（YouTube 不用租約）：用暫時的 `HOME` 跑 main 的 browse，裡面沒有 YouTube 的 cookie。首頁是提示，焦點在搜尋欄位。搜尋 `big buck bunny` 有結果。播 `aqz-KE-bpKQ` 30 s 沒有錯誤（`tools/headless.sh`）。按 `Esc` 回到首頁，記錄卡片數。卡片仍是 0 張時只記錄，不判 FAIL，由 lead 判斷。 | Y-ANON |

### 12.9 漸進式載入（TD-YT-LOAD-TIME、Y-PROGRESSIVE-LOAD）

來源是使用者需求，lead 整理在 `wt/lead-build/y-progressive-load.md`（2026-12-25）。現況：v0.20.2 進首頁後 7.3 s 只有「載入中…」。本機 log 是 t=5.078 送出請求，t=12.340 收到第 1 頁 18 張。

- 先做 TD-YT-LOAD-TIME（REQ-YT-100），只加 log，不改行為。
- `browse` 要不要等 PO token、要不要快取 client-info，由 lead 依 REQ-YT-100 的結果決定，決定後另補 REQ [待觀察]。
- Y-PROGRESSIVE-LOAD（REQ-YT-101～105）只改畫面，不改請求。
- 骨架卡片、預留框的樣式與尺寸由 design 寫在 `docs/design/Y-PROGRESSIVE-LOAD.md`。
- 使用者列的「頻道」頁第 1 版不存在。REQ-YT-061 只有首頁、訂閱、播放清單 3 項。這裡改用訂閱頁與播放清單頁（pm 確認）。頻道頁做出來時再補 1 條 REQ。

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-100 | 載入時間的 log。首頁與搜尋的載入，每一步印 1 行 `youtube load page=<home 或 search> step=<名稱> t=<秒>`。t 和現有 log 的 t 相同，小數 3 位。步驟依序是：`ytbg-start`（輔助程序啟動）、`client-info`（`omniplay-ytbg --client-info` 回來）、`po-token`（PO token 回來）、`request`（`browse` 或 `search` 送出）、`response`（回應收到）、`parsed`（解析完成）、`first-card`（第 1 張卡片畫出）。這次載入沒有經過的步驟不印，例如輔助程序已經在執行。不改行為。不印 cookie、`visitorData`、PO token 的值。 | `cargo test` 用假的輔助程序與假的 HTTP 回應：首頁載入 1 次，log 有 7 行，順序和上面相同，t 不遞減。第 2 次載入沒有 `ytbg-start`。log 沒有假 PO token 與假 `visitorData` 的字串。swe 用 debug build 實測首頁 3 次、搜尋 1 次（`tools/headless.sh`），各步的 t 從 log 複製到 PR 內文。 | TD-YT-LOAD-TIME |
| REQ-YT-101 | 骨架卡片。進入首頁、訂閱頁、播放清單頁、搜尋結果時，請求送出前就畫出版面與骨架卡片。不再只顯示「載入中…」。骨架的數量是目前視窗能放下的數量：格狀頁是 1 個畫面的格數，搜尋結果是 1 個畫面的列數。骨架沒有文字，不能按，鍵盤焦點不停在骨架上。回應到達時，骨架換成卡片。卡片比骨架少時，多的骨架拿掉。回應是錯誤或 0 筆時，骨架換成 REQ-YT-065 的狀態。首頁是提示時，換成提示（REQ-YT-095）。log 印 `youtube load page=<頁> step=skeleton t=<秒>`。 | `cargo test` 用假的 source，回應延遲 2 s：進頁後第 1 個畫面就有骨架，畫面沒有「載入中…」。骨架的數量和視窗能放下的數量相同（用 2 種視窗大小各做 1 次）。按骨架沒有動作，`Tab` 不停在骨架。回應有 5 張卡片：畫面有 5 張卡片，沒有骨架。回應 0 筆：畫面是「沒有結果」，沒有骨架。4 種頁面各做 1 次。qa 用 main 的 browse 開首頁 1 次：log 的 `step=skeleton` 和進頁的 t 相差 0.2 s 以內，截圖有骨架。 | Y-PROGRESSIVE-LOAD |
| REQ-YT-102 | 分批顯示。1 個回應就是 1 批，到了就畫，不等同一頁的其他請求。捲到最下面載入下一頁時（REQ-YT-062、063），已經顯示的卡片不變。下面加 1 列骨架，回應到了換成卡片。捲動位置與鍵盤焦點不跳動。 | `cargo test` 用假的 source，首頁 18 張，下一頁延遲 2 s：捲到最下面後，前 18 張卡片的位置與順序不變，最下面有 1 列骨架，捲動位置不變。下一頁到達後，第 19 張以後是新卡片，焦點仍在原本的卡片。搜尋結果做 1 次，結果相同。 | Y-PROGRESSIVE-LOAD |
| REQ-YT-103 | 縮圖非同步載入。卡片的標題、頻道名稱、長度先畫。縮圖的位置先放預留框，尺寸和比例與縮圖相同。縮圖到了才補上，版面不移動。縮圖還沒到時，卡片照樣能按，能開播放頁。下載與重試沿用現有的縮圖載入器 `src/poster.rs`，不另訂一套（lead 確認，`wt/lead-build/req-yt-103-lead.md`）：(a) 網路錯誤或 HTTP 5xx：隔 1 s 重試 1 次。(b) HTTP 4xx（例如 404）：不重試。(c) 失敗後 60 s 內，同 1 張縮圖不再送請求。60 s 後重新進頁時，再試 1 次。(d) 失敗時保留預留框，log 寫失敗的數量。(e) 同時最多下載 4 個（4 個工作執行緒）。最新的請求先做，畫面上看得到的卡片先載入。 | `cargo test` 用假的縮圖伺服器，每張延遲 3 s：卡片的文字先出現，縮圖位置是預留框。縮圖到達前後，每張卡片的位置與大小相同。縮圖到達前按第 1 張卡片，播放頁開啟。1 張縮圖回 404：這張保留預留框，沒有第 2 個請求，log 有失敗 1 張。1 張縮圖回 503：只重試 1 次，共 2 個請求。20 張卡片時，同時進行的縮圖請求不超過 4 個。 | Y-PROGRESSIVE-LOAD |
| REQ-YT-104 | 觀看頁（REQ-YT-066）分區載入。按卡片進入時，標題、頻道名稱、縮圖用卡片已有的資料立刻畫出。播放器區在播放開始前顯示縮圖與載入標示。說明、章節、推薦清單各自先放骨架，`next` 的回應到了就換成內容，不等播放開始。推薦清單的縮圖照 REQ-YT-103。留言照 REQ-YT-069，按下才載入。等回應時顯示 3 列骨架。 | `cargo test` 用假的 source，`player` 延遲 3 s，`next` 延遲 1 s：進頁後第 1 個畫面有標題與頻道名稱，說明與推薦是骨架。1 s 後推薦有卡片，播放器仍在載入。按下「留言」，留言延遲 2 s：期間有 3 列骨架，之後換成留言。qa 用 main 的 browse 開 1 部影片：標題在播放開始前出現（截圖）。 | Y-PROGRESSIVE-LOAD |
| REQ-YT-105 | 漸進式載入只改畫面。請求的種類、數量與時機照現有的規則（REQ-YT-047、069）。不為了骨架或縮圖多送請求。快取只放不含登入狀態的資料，例如 User-Agent、用戶端版本。`visitorData` 照 REQ-YT-095 只放記憶體，不快取。上次的首頁結果可以用現有的目錄快取（不含 cookie），用不用由 lead 決定。 | `cargo test`：同一組假回應，進首頁、搜尋 1 次、開 1 個觀看頁，`/youtubei/v1/` 請求的路徑與數量和改版前相同。review 檢查：新增的快取檔沒有 cookie、`visitorData`、PO token 的欄位。 | Y-PROGRESSIVE-LOAD |

### 12.10 捲動和 Netflix 瀏覽頁一致（Y-SCROLL-PARITY）

來源是使用者需求，lead 整理在 `wt/lead-build/y-scroll-parity.md`（2026-12-25）。現況：Netflix 的瀏覽頁用 `src/browse_scroll.rs`（REQ-UX-068、069）。YouTube 的頁面自己記捲動位置，收到滾輪就直接加減，沒有動畫，也沒有甩動。觀看頁也是自己處理。本節只改捲動，不改版面、焦點規則與載入（REQ-YT-101～104）。

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-110 | YouTube 的捲動共用 Netflix 瀏覽頁的實作與參數，不另寫一套。範圍：首頁、訂閱頁、播放清單頁與 1 個播放清單的影片格、搜尋結果、觀看頁。觀看頁有 2 個各自捲動的區：左邊（播放器下面的說明與留言）與右邊（推薦清單），游標所在的區捲動。捲動改用 `browse_scroll.rs` 的 `ScrollAnim` 與 `Flick`。參數照 REQ-UX-068、069，不另訂數值：滾輪 1 格 120 個邏輯像素，200 ms 內停下，連續轉時目標累加、速度連續，加速度 ≤ 20000 px/s²，沒有慣性。拖曳與觸控板照 REQ-UX-069：6 個邏輯像素的門檻，放開前 100 ms 的速度低於每秒 200 個邏輯像素時不滑動，超過時 2 秒內停下，到兩端停下不回彈。YouTube 的頁面都只有直向捲動，沒有排的橫向捲動。Y-SCROLL-MOMENTUM 合併後，滾輪的慣性與兩端改照 REQ-UX-099，Netflix 與 YouTube 一起生效。`browse_scroll.rs` 只在需要新的捲動種類時，加 1 個 `Scroller` 的值與它的單位，不改參數與曲線。設 `NFVIEW_UI_LAYOUT=1` 時，log 照 REQ-UX-068 印 `[ui] scroll <種類> pos=<位置> target=<目標>`，拖曳與甩動照 REQ-UX-069 印 `[ui] drag` 與 `[ui] fling`。格狀頁與搜尋結果的種類是 `page`。觀看頁 2 區的種類名稱由 design 寫在設計文件。 | 假資料：`tests/fixtures/browse` 的 YouTube 首頁、搜尋結果、播放清單與觀看頁的留言、推薦清單，各至少 3 個畫面高。不夠時 design 補。執行 `tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`，設 `NFVIEW_UI_LAYOUT=1`，用 `NFVIEW_UI_SCRIPT` 切到 YouTube 分頁後操作。在首頁、搜尋結果、播放清單的影片格、觀看頁左邊、觀看頁右邊，各重跑下面的驗收，條件與數值和原條目相同：REQ-UX-068 (1)、(4)、(5)、(8)，REQ-UX-069 (1)、(2)、(4)、(5)、(6)、(8) 的直向、(9) 的 (2) 與 (4)、(12) 的 (a)～(e) 與 (g)。原條目寫「開啟詳細頁」的地方，換成開啟 YouTube 的播放頁（REQ-YT-066），log 是播放頁開啟的那行。觀看頁：游標在左邊時只有左邊捲動，右邊的 `pos` 不變，反過來也一樣。review 檢查：`browse_youtube.rs` 與 `browse_youtube_watch.rs` 沒有自己把滾輪量直接加到捲動位置的程式，`browse_scroll.rs` 的參數與曲線沒有改。 | Y-SCROLL-PARITY |
| REQ-YT-111 | 鍵盤與遙控器的方向鍵。焦點移動讓頁面捲動時（焦點進入畫面），照 REQ-UX-068 (c) 用動畫捲動，時間照 REQ-UX-068 的按鍵時間（暫定 200 ms）。方向鍵移動焦點的規則照現有的 YouTube 頁面，不改。觀看頁展開留言時，下鍵讓左邊往下捲的那段也用同一個動畫。方向鍵不產生甩動，log 沒有 `fling`。遙控器送的方向鍵和鍵盤相同。 | 同 REQ-YT-110 的假資料與指令。(1) 首頁按下鍵，讓焦點移到畫面外的列：頁面平滑捲動，條件照 REQ-UX-068 (3)，焦點卡片完整在畫面內。(2) 搜尋結果做 1 次，結果相同。(3) 觀看頁展開留言，按下鍵 3 次：左邊平滑捲動，`pos` 只往下變化，每次在 200 ms 內停下。(4) 3 個情況的 log 都沒有 `fling`。 | Y-SCROLL-PARITY |
| REQ-YT-112 | 捲動和 YouTube 頁面其他行為的關係：(a) 載入下一頁（REQ-YT-062、063、069）的判斷用畫面目前的位置（`pos`），不用動畫的目標。(b) 下一頁的卡片加到下面時，`pos` 與 `target` 都不變，動畫不中斷（REQ-YT-102）。(c) 上方列變黑（REQ-STY-002）用目前的位置判斷，和 Netflix 相同。(d) 拖曳超過 6 個邏輯像素後放開，不開啟卡片，不按按鈕。(e) 換頁或開播放頁時，進行中的動畫與甩動停止。回到原本的頁時，位置照現有的規則，不重播動畫。 | 同 REQ-YT-110 的假資料與指令。(1) 首頁快速撥動到下一頁的觸發位置：送出 1 個下一頁的請求。下一頁到達的前後，相鄰 2 行 `[ui] scroll page` 的 `pos` 沒有跳動，`target` 不變。(2) 從頂端往下 1 格：`pos` 大於 0 的第 1 個畫格，上方列變黑。(3) 在卡片上拖 10 px 後放開：沒有開啟播放頁，log 有 `drag`。(4) 撥動中按 `Enter` 開播放頁：之後沒有這一頁的 `[ui] scroll page` 行。 | Y-SCROLL-PARITY |

### 12.11 YouTube 視窗播放（Y-WINDOWED-PLAY）

來源是使用者需求，lead 整理在 `wt/lead-build/yt-windowed-play.md` 第 1 節（2026-12-26）。

本節由第 12.13 節（Y-POPUP-PLAY）取代：使用者要的是播放開在另一個視窗。Y-POPUP-PLAY 合併前，main 照本節。

- 只改 YouTube 的播放。Netflix 與 Disney+ 照現在的方式（REQ-PLAY-040、041，REQ-BRW-024，REQ-UX-096）。使用者用過 YouTube 的版本後，lead 再問要不要一起改。
- 範圍：從 YouTube 的首頁、訂閱頁、播放清單頁、搜尋結果、觀看頁的推薦清單開始的播放。第 1 版沒有頻道頁（第 12.9 節，pm 確認），頻道頁做出來時照本節。
- Windows 版沒有 YouTube 分頁（REQ-YT-060），本節目前只在 Linux 驗收。
- 按鈕的版面與樣式由 design 寫在 `docs/design/Y-WINDOWED-PLAY.md`。

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-120 | YouTube 的播放開在一般視窗，不直接全螢幕。開始播放時，載入畫面（REQ-UX-070）與播放畫面用一般狀態，大小與位置用 REQ-YT-122 記住的值。選片畫面是全螢幕或最大化時，開始 YouTube 的播放也改成一般狀態。播放記住的狀態是最大化時，照最大化開啟。最大化不是全螢幕，是使用者自己選的狀態（lead 確認，`wt/lead-build/reply-yt-120.md`）。播放結束、返回時，照 REQ-UX-096 回到選片畫面記住的狀態。設了 `OMNIPLAY_WINDOW_SIZE` 時照它的大小開啟，不切換成一般狀態，這是開發用的變數（pm 決定，`wt/lead-build/pm-895-choices.md`）。log 照 REQ-UX-096 印 `[ui] window restore screen=player state=normal`，後面加 `service=youtube`。 | `cargo test` 用假的 YouTube 播放（假的 opener）：(1) 選片畫面是一般狀態，開始播放：播放畫面是一般狀態，大小和 REQ-YT-122 記住的相同。(2) 選片畫面是全螢幕，開始播放：播放畫面是一般狀態。返回後，選片畫面是全螢幕。(3) 播放記住的狀態是全螢幕（Netflix 播放時切的）：YouTube 播放仍是一般狀態。之後播 Netflix 的假資料，照 REQ-UX-096 是全螢幕。(4) log 有 `state=normal service=youtube`。qa 實測（YouTube 不用租約，`tools/headless.sh`）：用 main 的 browse 從首頁、搜尋結果、觀看頁的推薦清單各播 1 部，3 次都是一般視窗。 | Y-WINDOWED-PLAY |
| REQ-YT-121 | YouTube 播放時的全螢幕與 `Esc`。切換全螢幕照 REQ-PLAY-040：控制列的全螢幕鍵、`F`、雙擊畫面。再做 1 次回到一般視窗，大小與位置和進入全螢幕前相同（REQ-PLAY-041）。`Esc` 只做 2 件事：(a) 選單或面板開著時，關閉選單。(b) 全螢幕時，回到一般視窗。一般視窗而且沒有開選單時，`Esc` 不做事，播放狀態不變。`Esc` 不結束播放，這是 REQ-BRW-024「`Esc` 離開播放」的例外，只用在 YouTube。結束播放的方式改成 3 種：(1) 播放畫面左上角的「返回」按鈕（REQ-BRW-024）。按鈕旁的按鍵文字只寫 `Q`，不寫 `Esc`。(2) `Q`。(3) `Backspace`。播放畫面現在沒有用到 `Backspace`。文字輸入框（例如字幕搜尋）有焦點時，`Backspace` 照常刪字，不結束播放（lead 確認，`wt/lead-build/reply-yt-120.md`）。3 種結束都照 REQ-BRW-024 回到開始播放前的畫面。錯誤畫面與載入畫面的 `Esc` 照舊返回選片畫面，這時播放已經停止或還沒開始（pm 決定，`wt/lead-build/pm-895-choices.md`）。播完畫面是 3 個服務共用的，照 REQ-UX-034：`Esc` 與「返回瀏覽」返回，`Q` 結束，`Backspace` 沒有動作。不在本條的例外內（pm 決定，`wt/lead-build/pm-895-choices.md`）。關閉視窗照現在的方式，結束 omniplay。 | `cargo test` 用假的 YouTube 播放：(1) 一般視窗按 `F`：全螢幕。再按 `F`：一般視窗，大小和之前相同。雙擊畫面與全螢幕鍵各做 1 次，結果相同。(2) 全螢幕按 `Esc`：一般視窗，播放沒有結束。(3) 一般視窗按 `Esc` 3 次：仍在播放畫面，播放位置繼續增加。(4) 開音軌與字幕面板，按 `Esc`：面板關閉，仍在播放。(5) 按「返回」、`Q`、`Backspace` 各 1 次：每次都回到開始播放前的 YouTube 頁。(6) 「返回」按鈕的按鍵文字是 `Q`，沒有 `Esc`。(6b) 文字輸入框有焦點時按 `Backspace`：刪掉 1 個字，仍在播放畫面。(7) Netflix 的假資料播放按 `Esc`：照 REQ-BRW-024 結束播放，沒有改變。qa 實測：用 main 的 browse 播 1 部 YouTube 影片，照 (1)～(5) 各做 1 次。 | Y-WINDOWED-PLAY |
| REQ-YT-122 | 記住 YouTube 播放視窗的大小與位置，和 UX-WINDOW-STATE（REQ-UX-096～098）用同 1 份記錄：`settings.json` 裡播放畫面的那組欄位，不另開欄位（lead 的判斷第 3 點）。YouTube 播放時改變視窗大小或位置，照 REQ-UX-097 寫入一般狀態的寬、高、x、y。YouTube 播放中切換全螢幕，不寫入播放畫面的狀態欄位，讓 Netflix 與 Disney+ 的播放照舊（lead 確認，`wt/lead-build/reply-yt-120.md`）。位置不在任何螢幕上時，照 REQ-UX-098 放到主螢幕的中央。Wayland 不能由程式指定位置，只記大小，位置交給視窗管理器。X11 與 Windows 記大小與位置（lead 確認，`wt/lead-build/reply-yt-120.md`）。Windows 版目前沒有 YouTube 分頁（REQ-YT-060），有了以後照這條。 | `cargo test`：(1) YouTube 播放時把視窗改成 900×600，停止 1 秒：`settings.json` 播放畫面的寬、高是 900、600，只寫入 1 次。下次 YouTube 播放開成 900×600。(2) YouTube 播放中切全螢幕再結束：播放畫面的狀態欄位和開始前相同。(3) REQ-UX-098 的單元測試照常通過。qa 實測（原生 Wayland 的無頭 KWin，`tools/headless.sh`）：YouTube 播放時改大小，結束後再播 1 部：大小相同，log 的 `pos=-`。 | Y-WINDOWED-PLAY |

### 12.12 首頁的分類標籤列（Y-HOME-CHIPS）

來源是使用者需求，lead 整理在 `wt/lead-build/y-home-chips.md`（2026-12-26）。協定照 qa 的觀察 `docs/qa/Y-HOME-CHIPS-OBS.md`。網頁版的首頁在原始碼的 `ytInitialData`。omniplay 的首頁用 `browse` 請求（REQ-YT-042），回應裡有沒有同樣的標籤列是 [待觀察]，swe 先確認，寫在 PR 內文。版面由 design 照版本 2 的網頁風格寫在 `docs/design/Y-HOME-CHIPS.md`。介面不用服務的商標與品牌配色。

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-130 | 標籤列的資料（qa `docs/qa/Y-HOME-CHIPS-OBS.md` 第 1 節）。位置：首頁回應的 `richGridRenderer.header.feedFilterChipBarRenderer`。每個標籤是 `contents[]` 的 `chipCloudChipRenderer`，文字是 `text`。標籤的數量每次載入不同（3 次是 21、20、18 個），照回應的數量與順序。選中的標籤有 `isSelected: true`，觀察到的只有第 1 個（「全部」），它沒有 `navigationEndpoint`。其他標籤有 `navigationEndpoint.continuationCommand.token`。點 1 個標籤：送 `POST /youtubei/v1/browse`，body 只有 `context` 與 `continuation`（這個標籤的 token），沒有 `browseId` 與 `params`。回應的動作是 `reloadContinuationItemsCommand`（`slot` 是 `RELOAD_CONTINUATION_SLOT_BODY`），它的 `continuationItems` 取代首頁的卡片。回應裡沒有新的標籤列，標籤列沿用原本的。卡片的續載 token 只取 `continuationItems` 最後 1 項 `continuationItemRenderer` 底下的那個。標籤的 `continuationCommand` 不當成卡片的續載（第 4.4 節，DEF-YT-HOME-MORE）。最後 1 項不是 `continuationItemRenderer` 時，這個標籤沒有下一頁，往下捲不送請求。回應沒有標籤列時（例如全新的未登入訪客，第 2 節），沒有標籤列，不是錯誤。回到「全部」：「全部」沒有 token，重新讀 1 次首頁（REQ-YT-042）（lead 確認，`wt/lead-build/reply-hotkeys-chips.md`）。請求只有 `browse`（REQ-YT-047）。log 印 `youtube chips n=<個數> selected=<序號>` 與 `youtube chip select index=<序號>`，不寫 token 與標籤的文字。 | `cargo test` 用假的 HTTP 回應：(1) 首頁有 18 個標籤，第 1 個 `isSelected`：讀出 18 個，文字與順序和假回應相同，選中的是第 1 個，log 有 `youtube chips n=18 selected=0`。(2) 選第 3 個：送出 1 個 `browse`，body 只有 `context` 與 `continuation`，`continuation` 是第 3 個標籤的 token。(3) 回應是 `reloadContinuationItemsCommand`，24 張卡片加 `continuationItemRenderer`：首頁的卡片換成這 24 張，下一頁的 token 是 `continuationItemRenderer` 的那個，不是任何標籤的 token。(4) 回應的最後 1 項不是 `continuationItemRenderer`：捲到最下面不送請求。(5) 首頁回應沒有 `feedFilterChipBarRenderer`：沒有標籤列，狀態不是錯誤。(6) 選回「全部」：重新讀 1 次首頁。(7) log 沒有 token 與標籤文字。 | Y-HOME-CHIPS |
| REQ-YT-131 | 標籤列的畫面（lead `wt/lead-build/y-home-chips.md`）。放在首頁卡片格的上方，只有 1 列，左右捲動。捲動用 `browse_scroll.rs` 現有的橫向捲動種類，滾輪、拖曳、觸控板都照 REQ-UX-068、069 與 REQ-UX-099，不另寫曲線。左右兩端有往前、往後的按鈕（回應有 `previousButton`、`nextButton`），樣式由 design 定。標籤的文字照服務送的原文顯示，不翻譯。選中的標籤有醒目標示。預設照回應的 `isSelected`。按下 1 個標籤：標籤列不動，選中的標示移到它，卡片格換成 REQ-YT-101 的骨架，回應到了換成卡片。按下已經選中的標籤：不送請求。連續按不同的標籤時，只顯示最後 1 個的回應。請求失敗時，卡片格照 REQ-YT-065 顯示狀態，標籤列與選中的標示保留（lead 確認，`wt/lead-build/reply-hotkeys-chips.md`）。沒有標籤列時，卡片格從原本的位置開始，不留空白。 | 執行 `tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`，HOME 與 XDG 變數用暫時的目錄，設 `NFVIEW_UI_LAYOUT=1`。假資料的首頁有 20 個標籤，不夠時 design 補。用 `NFVIEW_UI_SCRIPT` 切到 YouTube 分頁：(1) 截圖：卡片格上方有 1 列標籤，第 1 個有醒目標示。(2) 在標籤列轉橫向滾輪、拖曳各 1 次：log 有 `[ui] scroll row`，條件照 REQ-UX-068 (2) 與 REQ-UX-069 (3)。頁面的直向位置不變。(3) 按第 3 個標籤：骨架出現，之後卡片換成第 3 個標籤的假資料，標示移到第 3 個。(4) 再按第 3 個：沒有新的請求。(5) 100 ms 內按第 4 個再按第 5 個：最後顯示第 5 個的卡片。(6) 假資料沒有標籤列：截圖沒有標籤列，也沒有空白的列。review 檢查截圖：沒有服務的商標與品牌配色。 | Y-HOME-CHIPS |
| REQ-YT-132 | 標籤列的鍵盤操作與記住選擇。在首頁卡片格的第 1 列按上鍵，焦點移到選中的標籤。左右鍵在標籤間移動，焦點進入畫面時照 REQ-UX-068 (c) 捲動。`Enter` 選這個標籤。下鍵回到卡片格的第 1 列。離開首頁（到訂閱頁、播放清單頁、播放頁）再回來，選中的標籤與它的卡片照舊，不重送請求。只記在記憶體，重新開啟 omniplay 時照回應的 `isSelected`（lead 確認，`wt/lead-build/reply-hotkeys-chips.md`）。 | 同 REQ-YT-131 的指令：(1) 焦點在第 1 張卡片按上鍵：焦點在選中的標籤。右鍵 2 次再按 `Enter`：選中第 3 個，卡片換成它的。下鍵：焦點在第 1 張卡片。(2) 選第 3 個後開 1 部的播放頁，按「返回」：標籤仍是第 3 個，卡片相同，log 沒有新的 `browse` 請求。到訂閱頁再回首頁：結果相同。(3) 關閉再開啟：選中的是回應的 `isSelected`。 | Y-HOME-CHIPS |

### 12.13 YouTube 在另一個視窗播放（Y-POPUP-PLAY）

來源是使用者更正 Y-WINDOWED-PLAY 的需求，lead 整理在 `wt/lead-build/y-popup-play.md`（2026-12-26）。

- 第 12.11 節（REQ-YT-120～122）在同一個視窗把選片畫面換成播放畫面。這不是使用者要的。本節取代第 12.11 節。Y-POPUP-PLAY 合併前，main 照第 12.11 節。
- 只改 YouTube 的播放。Netflix 與 Disney+ 照現在的換頁方式（REQ-BRW-024、REQ-PLAY-040、041、REQ-UX-096）。之後 lead 再問使用者要不要一起改。
- 範圍：從 YouTube 的首頁、訂閱頁、播放清單頁、搜尋結果、觀看頁的推薦清單開始的播放。頻道頁做出來時照本節（第 12.9 節）。
- Windows 版沒有 YouTube 分頁（REQ-YT-060），本節目前只在 Linux 驗收。
- 現在的 GUI 只有 1 個視窗。開第 2 個視窗是架構上的改動，技術做法由 lead 寫在任務的技術段落。
- 播放視窗的標題列與控制由 design 照 UX-CSD-TITLEBAR（REQ-UX-100～102）的做法設計，寫在 `docs/design/Y-POPUP-PLAY.md`。
- log 的行名照 lead 決定 247 第 4 點（lead 確認，`wt/lead-build/y-popup-play-tech.md`「log 行名」）。

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-YT-140 | YouTube 的播放開在另一個新視窗（播放視窗）（使用者需求，lead `wt/lead-build/y-popup-play.md`）。選片視窗留在原地，不換成播放畫面。選片視窗的內容、捲動位置、焦點的卡片、視窗狀態（一般、最大化、全螢幕）和開始播放前相同。播放視窗開啟時，焦點移到播放視窗。載入畫面（REQ-UX-070）、錯誤畫面、播完畫面都顯示在播放視窗裡。開啟時 log 印 1 行 `[ui] player window open service=youtube`。 | `cargo test` 用假的 YouTube 播放（假的 opener）：(1) 開始播放後有 2 個視窗：選片視窗與播放視窗。(2) 選片視窗的頁面、捲動位置與焦點的卡片，和開始播放前相同。(3) 選片視窗是全螢幕時開始播放：選片視窗仍是全螢幕，播放視窗是一般狀態。(4) log 有 1 行 `player window open service=youtube`。(5) Netflix 的假資料播放：沒有開新視窗，照 REQ-BRW-024 換成播放畫面。qa 實測（YouTube 不用租約，`tools/headless.sh`）：用 main 的 browse，從首頁、搜尋結果、觀看頁的推薦清單各播 1 部。3 次都開了第 2 個視窗，選片視窗的捲動位置沒有變。 | Y-POPUP-PLAY |
| REQ-YT-141 | 播放視窗的大小與全螢幕（使用者需求，lead `wt/lead-build/y-popup-play.md`）。(a) 播放視窗開在一般狀態，不直接全螢幕。大小用上次播放視窗的大小。記錄和 UX-WINDOW-STATE（REQ-UX-096～098）共用 `settings.json` 播放畫面的那組欄位，不另開欄位（沿用 REQ-YT-122）。沒有記錄時，用 REQ-UX-097 的預設視窗狀態，但不是全螢幕。(b) 上次是最大化時，照最大化開啟。最大化不是全螢幕（沿用 REQ-YT-120）。(c) 改變播放視窗的大小或位置時，照 REQ-UX-097 寫入一般狀態的寬、高、x、y。Wayland 不能由程式指定位置，只記大小，位置交給視窗管理器。X11 與 Windows 記大小與位置。位置不在任何螢幕上時，照 REQ-UX-098 放到主螢幕的中央。(d) 全螢幕只用 3 種方式切換：控制列的全螢幕鍵、`F`、雙擊畫面（REQ-PLAY-040）。再做 1 次回到一般視窗，大小與位置和進入全螢幕前相同（REQ-PLAY-041）。(e) 播放視窗切全螢幕，不寫入播放畫面的狀態欄位（沿用 REQ-YT-122）。(f) 設了 `OMNIPLAY_WINDOW_SIZE` 時，播放視窗照它的大小開啟（沿用 REQ-YT-120 的開發用變數）。 | `cargo test`：(1) 沒有記錄時開始播放：播放視窗是一般狀態，大小是 REQ-UX-097 的預設值。(2) 播放視窗改成 900×600，停止 1 秒，關閉：`settings.json` 播放畫面的寬、高是 900、600，只寫入 1 次。下次播放視窗開成 900×600。(3) 記錄是最大化：播放視窗開成最大化。(4) 按 `F`：全螢幕。再按 `F`：一般視窗，大小和之前相同。雙擊畫面與全螢幕鍵各做 1 次，結果相同。(5) 全螢幕後關閉播放視窗：播放畫面的狀態欄位和開始前相同。(6) REQ-UX-098 的單元測試照常通過。qa 實測（原生 Wayland 的無頭 KWin，`tools/headless.sh`）：改播放視窗的大小，關閉後再播 1 部：大小相同，log 的 `pos=-`。 | Y-POPUP-PLAY |
| REQ-YT-142 | 播放視窗的 `Esc` 與關閉（使用者需求，lead `wt/lead-build/y-popup-play.md`）。(a) `Esc` 只做 2 件事：選單或面板開著時，關閉選單；全螢幕時，回到一般視窗。一般視窗而且沒有開選單時，`Esc` 不做事，播放狀態不變（沿用 REQ-YT-121）。(b) 關閉播放視窗有 4 種方式：標題列的 ×、`Alt`+`F4`、`Q`、`Backspace`（沿用 REQ-YT-121）。全螢幕時按 `Q`、`Backspace` 也直接關閉。(c) 關閉播放視窗只結束播放，不結束 browse。焦點回到選片視窗，選片視窗的狀態照 REQ-YT-140 不變。(d) 文字輸入框（例如字幕搜尋）有焦點時，`Q` 是打字，`Backspace` 是刪字，不關閉。(e) 播放視窗不畫「返回」按鈕，關閉用標題列的 ×（pm 確認）。(f) 錯誤畫面、載入畫面與播完畫面在播放視窗裡時：`Esc`、「返回瀏覽」與 `Q` 都關閉播放視窗，回到選片視窗，不結束 omniplay（pm 確認）。(g) 關閉時 log 印 1 行 `[ui] player window close via=<x\|wm\|q\|backspace\|esc\|back\|quit>`。`wm` 是系統的關閉要求：`Alt`+`F4` 和工作列的關閉分不開，所以不另記 `altf4`。`back` 是錯誤畫面或播完畫面的「返回瀏覽」。`quit` 是選片視窗結束 omniplay 時一起關閉（REQ-YT-144）。 | `cargo test` 用假的 YouTube 播放：(1) 全螢幕按 `Esc`：一般視窗，播放沒有結束。(2) 一般視窗按 `Esc` 3 次：播放視窗仍在，播放位置繼續增加。(3) 開音軌與字幕面板，按 `Esc`：面板關閉，仍在播放。(4) ×、`Alt`+`F4`、`Q`、`Backspace` 各做 1 次：每次播放視窗都關閉，選片視窗仍在，browse 沒有結束。log 的 `via=` 分別是 `x`、`wm`、`q`、`backspace`。(5) 文字輸入框有焦點時按 `Q` 與 `Backspace`：輸入框多 1 個字再刪掉 1 個字，播放視窗仍在。(6) 錯誤畫面按 `Esc`：播放視窗關閉，browse 沒有結束。qa 實測：用 main 的 browse 播 1 部，照 (1)、(2)、(4) 各做 1 次。 | Y-POPUP-PLAY |
| REQ-YT-143 | 同時只有 1 個播放視窗（sa 決定，照使用者的建議，lead `wt/lead-build/y-popup-play.md`）。播放中在選片視窗再選另一部時，換掉現有播放視窗的內容，不開第 2 個播放視窗。(a) 舊的播放先停止，再開始新的。不同時播 2 部。(b) 播放視窗的大小、位置與全螢幕狀態不變。(c) 焦點移到播放視窗，播放視窗移到最前面。(d) log 印 1 行 `[ui] player window replace service=youtube`。原因：同時 2 部會一起出聲，也多用 1 份解碼的記憶體。 | `cargo test` 用假的 YouTube 播放：(1) 播 A 時選 B：仍然只有 1 個播放視窗，影片 id 是 B。A 的播放已停止，沒有 A 的分段再交給 engine。(2) 播放視窗是全螢幕時選 B：B 也是全螢幕。(3) log 有 1 行 `player window replace`，沒有第 2 行 `player window open`。qa 實測：播放中回到選片視窗點另一部，畫面只有 2 個視窗，聲音只有 1 部。 | Y-POPUP-PLAY |
| REQ-YT-144 | 播放中照常用選片視窗（使用者需求，lead `wt/lead-build/y-popup-play.md`）。播放視窗開著時，選片視窗可以捲動、換頁、搜尋、開觀看頁，和沒有播放時相同。選片視窗有焦點時，按鍵只給選片視窗，不控制播放：空白鍵、方向鍵、`F` 照選片畫面的意思。選片視窗的 `Q` 照 REQ-UX-101 (d) 結束 omniplay，播放視窗一起關閉。關閉選片視窗（×、`Alt`+`F4`）也結束 omniplay，播放視窗一起關閉（pm 確認）。 | `cargo test` 用假的 YouTube 播放：(1) 播放中在選片視窗捲動 3 次、換到搜尋頁：選片視窗照常改變，播放位置繼續增加。(2) 選片視窗有焦點時按空白鍵：播放沒有暫停。(3) 選片視窗按 `Q`：2 個視窗都關閉，omniplay 結束，播放的 session 已關閉。qa 實測：播放中捲動選片視窗 1 次，播放沒有中斷。 | Y-POPUP-PLAY |
| REQ-YT-145 | 播放視窗裡的播放照舊（使用者需求，lead `wt/lead-build/y-popup-play.md`）。續播（REQ-YT-093）、播放清單接著播下一部（REQ-YT-092）、全螢幕接著播時保持全螢幕（REQ-YT-092，issue #897）、廣告（REQ-YT-080～084）、字幕、按鍵（REQ-PLAY-072～078）都在播放視窗裡照現在的規則。接著播下一部時，用同 1 個播放視窗。 | `cargo test` 用假的 YouTube 播放：(1) 播放清單的第 1 部播完：同 1 個播放視窗接著播第 2 部，沒有開新視窗。(2) 全螢幕播完再接下一部：仍是全螢幕。(3) 有片頭廣告的假資料：廣告在播放視窗裡播完，再播正片。(4) REQ-YT-080～084、092、093 與 REQ-PLAY-072～078 的單元測試照常通過。 | Y-POPUP-PLAY |

## 13. 整合介面（合併／拆開模式）

來源是 lead 決定 188（使用者勾選示意稿 UX-MOCKUP-MERGED，勾選紀錄 `UX-MOCKUP-MERGED-20261224-134837.json`）。示意稿與資料來源見 `docs/design/UX-MOCKUP-MERGED.md`（PR #609）。排序資料的查證見 `docs/triage/UX-MERGED-DATA.md`。

共通規則：

- 合併只改畫面，不加請求。各服務照現在的請求取得資料，合併在本程序內做（決定 188 第 1 點）。
- 交錯：各服務保留服務給的順序，再 1:1 交錯。第 1 張取首頁服務順序的第 1 個服務（REQ-MSV-002，Netflix 在前）。一邊用完後，接另一邊剩下的卡片。不用時間戳記（決定 188 第 2 點）。
- 拆開模式就是現在的畫面（決定 188 第 6 點）。REQ-MSV-001 的分區、REQ-MSV-012 的分組、REQ-UX-091 的服務切換只用在拆開模式。合併模式改用本節。
- 只有 1 個已加入的服務時，2 種模式的畫面相同。
- 來源標示只用純文字（REQ-MSV-004）。「全部｜Netflix｜Disney+」篩選的服務名稱也只用純文字（決定 188 第 5 點）。
- sa 寫行為與驗收條件。版面、尺寸與樣式由 designer 定。
- 畫面驗收用 `tools/headless.sh` 加 `browse --fake tests/fixtures/browse`，HOME 與 XDG 變數用暫時的目錄（REQ-CLI-063），操作用 `NFVIEW_UI_SCRIPT`。假資料缺少的項目（例如 Disney+ 的「繼續觀看」排、2 個服務都有結果的搜尋詞）由 lead 在派工時決定加入方式。
- 里程碑的任務名稱是 sa 的建議。pm 拆任務時可以改名，再同步本節。

### 13.1 首頁同類排對照表

決定 188 第 4 點：同類的排混成 1 排。對照表由 sa 依假資料與觀察紀錄定，對照不到的排不合併。

| 合併排的名稱 | Netflix 排的 `context` | Disney+ 排的 `context` | 依據 |
|---|---|---|---|
| 繼續觀看 | `continueWatching` | `continueWatching`（樣式名稱含 `continue_watching` 的排，`src/disney_catalog.rs`） | 示意稿第 1 項。規則見 REQ-MSV-071 |
| 熱門 | `trendingNow` | `featured` | 假資料 `home.json`「熱門話題」、`disney-home.json`「精選推薦」。示意稿第 2 項畫成「熱門」 |
| 新上架 | `newRelease` | `newMovies` | 假資料 `home.json`「新上架」、`disney-home.json`「新上架電影」。示意稿第 2 項畫成「新上架」 |

- 對照用排的 `context`，不用排名稱。排名稱是服務給的文字，隨設定檔與語言改變。
- 表中沒有的排不合併。例如 `topTen`（排名排，混合後名次沒有意義，示意稿第 2 項的限制 2）、`queue`（Disney+ 首頁沒有對應的排）、`genre`、空字串與其他值。
- 真實帳號：Netflix 首頁大多數排的 `context` 是空字串（`docs/qa/NF-OBS-1219.md` 第 44 項，`docs/catalog/api.md` 2.1.2 節）。Disney+ 排的 `context` 是排的樣式名稱。真實帳號中，哪些 Netflix 排的 `context` 是 `trendingNow` 或 `newRelease`，Disney+ 熱門與新上架排的樣式名稱是什麼：[待觀察]。觀察前，真實帳號只有「繼續觀看」一定合併。表中其他列的 Disney+ 值只確定對假資料有效。qa 的觀察紀錄出來後，sa 依紀錄補表。

### 13.2 本機播放紀錄的欄位

決定 188 第 3 點、issue #612（TD-PLAY-HISTORY，lead 的技術段落）。檔案是 omniplay 資料目錄（`userenv::state_dirs().data`）的 `play_history.json`。內容是 `{"version":1,"items":[...]}`，每個項目只有下面 4 個欄位。

| 欄位 | 型別 | 內容 |
|---|---|---|
| `service` | 字串 | 服務 id，`netflix` 或 `disney` |
| `title` | 字串 | 詳細頁的 id（`PlayReq.title`）。影集是影集的 id。用來對應「繼續觀看」的卡片 |
| `item` | 字串 | 實際播放的 id（`PlayReq.id`）。影集是那一集的 id |
| `at` | 整數 | 最後播放時間，unix 秒 |

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-070 | 設定畫面有「服務內容的顯示」切換，選項是「合併」與「拆開」（決定 188，示意稿第 0 項方案 B）。設定畫面從頁首的「設定檔」選單開啟。沒有存過選擇時用合併。使用者切換後，播放器馬上把選擇存進 `settings.json`，下次啟動沿用（決定 188 第 6 點）。切換馬上套用到目前的頁面：不用重新啟動，不送新的請求，停在目前的頁面。只有 1 個已加入的服務時，設定畫面不顯示這個切換。`settings.json` 的值不合法時用合併，log 印 1 行警告。播放器啟動與每次切換時印 1 行 log：`[ui] view mode=<merged 或 split> source=<default、settings 或 switch>`。 | (1) 暫時的 HOME 沒有 `settings.json`，啟動 `browse --fake`。log 有 `mode=merged source=default`，首頁沒有服務分區。(2) 開設定畫面，切成拆開。1 秒內首頁改成依服務分區，和本功能之前的版本相同。`settings.json` 有拆開的值。log 有 `mode=split source=switch`。切換前後，假資料的讀取次數相同（用 log 比對）。(3) 在「我的清單」頁切換：切換後仍在「我的清單」頁。(4) 重新啟動。log 有 `mode=split source=settings`。(5) 用服務設定檔移除 Disney+ 再啟動。設定畫面沒有這個切換。(6) `settings.json` 的值改成不合法的字串再啟動。log 有 1 行警告與 `mode=merged`。 | UX-MERGED-MODE |
| REQ-MSV-071 | 合併模式的首頁把 2 個服務的「繼續觀看」排合成 1 排，放在主打區之後的第 1 排（示意稿第 1 項）。排序：本機播放紀錄（REQ-MSV-076）中有的片排最前面，依 `at` 由大到小。比對用紀錄的 `service` 與 `title`。其餘的片依共通規則交錯（決定 188 第 3 點）。紀錄中有、但不在 2 個服務「繼續觀看」排中的片不加進來。每張卡片有來源標示。進度條照現有的規則。只有 1 個服務有「繼續觀看」排時，這一排只有這個服務的卡片。2 個服務都沒有時，不顯示這一排。一個服務載入較慢時，先顯示另一個服務的卡片，載入後依排序規則補進來。補進來時，焦點留在原本的那張卡片 （lead 確認，決定 188）。播放結束回到首頁時，依新的播放紀錄重排這一排。進度條的更新照 REQ-UX-089 第 7 點。播放器組好這一排時印 1 行 log：`[ui] merged row name=繼續觀看 netflix=<張數> disney=<張數> local=<依紀錄排前面的張數> cards=<總張數>`。 | (1) 沒有播放紀錄檔。合併排的順序是 N1、D1、N2、D2……，一邊用完後接另一邊剩下的卡片。log 的 `cards` 等於 `netflix` 加 `disney`，`local=0`。(2) 在 fake 目錄放播放紀錄檔：Disney+ 第 2 張的 `at` 大於 Netflix 第 3 張的 `at`。順序是 D2、N3，再接其餘卡片的交錯。log 有 `local=2`。(3) 紀錄檔另有 1 筆不在任何「繼續觀看」排的片。合併排的張數不變。(4) 設 `NFVIEW_INJECT_NET_DELAY=0:30:10000:catalog.disney` 啟動。5 秒內合併排只有 Netflix 的卡片。焦點移到第 2 張。延遲結束後 5 秒內補進 Disney+ 的卡片，焦點仍在原本的那張卡片。(5) review 檢查截圖：每張卡片有純文字的來源標示。(6) 切成拆開模式。沒有合併排，各分區的「繼續觀看」排和本功能之前的版本相同。 | UX-MERGED-HOME、TD-PLAY-HISTORY |
| REQ-MSV-072 | 合併模式的首頁把第 13.1 節表中對到的排混成 1 排（決定 188 第 4 點）。排名稱用表中的合併排名稱。卡片依共通規則交錯，每張卡片有來源標示。其他排照現在：順序和拆開模式相同，每排的標題有來源標示 （lead 確認，決定 188）。合併排放在 2 個來源排中，拆開模式順序較前面那一排的位置 （lead 確認，決定 188）。一個服務有 2 排以上同一個 `context` 時，只有第 1 排參加合併，其他排照現在 （lead 確認，決定 188）。已顯示的卡片位置不變。往右載入更多時，2 邊新取得的卡片依交錯規則接在最後 （lead 確認，決定 188）。往下捲時才載入的排對到表中的合併排時，卡片接在這個合併排的最後。一個服務載入較慢時，合併排先只有另一個服務的卡片，載入後補進來（示意稿第 2 項的限制 4）。播放器組好每個合併排時印 1 行 log：`[ui] merged row name=<合併排名稱> netflix=<張數> disney=<張數> local=0 cards=<總張數>`。 | (1) 首頁有「熱門」排：卡片是 `home.json` 的 `trendingNow` 排與 `disney-home.json` 的 `featured` 排 1:1 交錯。首頁沒有單獨的「熱門話題」與「精選推薦」排。(2) 「新上架」排同上：`newRelease` 排與 `newMovies` 排交錯。(3) 其他排（例如「動作與冒險」「我的片單」「影集」，`home-ux.json` 的 `topTen` 排）都在，標題有來源標示，相對順序和拆開模式相同。(4) 設 `NFVIEW_INJECT_NET_DELAY=0:30:10000:catalog.disney` 啟動。5 秒內「熱門」排只有 Netflix 的卡片。延遲結束後 5 秒內補進 Disney+ 的卡片，原本的卡片位置不變。(5) 在「熱門」排往右捲到最後。新卡片接在最後，已顯示的卡片位置不變。(6) 切成拆開模式。首頁和本功能之前的版本相同。 | UX-MERGED-HOME |
| REQ-MSV-073 | 合併模式的「我的清單」頁是 1 個格狀列表。內容是 Netflix 的我的片單與 Disney+ 的片單，依共通規則交錯（決定 188 第 5 點）。頁首有篩選「全部｜Netflix｜Disney+」，預設是全部。選 1 個服務時，只顯示這個服務的片，順序照服務給的順序。換篩選不送請求。篩選在同一次執行中記住，重新啟動後回到全部 （lead 確認，決定 188）。只有 1 個已加入的服務時，不顯示篩選。篩選可以用鍵盤操作（REQ-UX-051）。播放器顯示列表或換篩選時印 1 行 log：`[ui] merged list page=my filter=<all、netflix 或 disney> items=<張數>`。 | (1) 開「我的清單」頁。順序是 `page-my.json` 與 `disney-page-my.json` 的片 1:1 交錯。log 的 `items` 等於 2 個檔的片數相加。(2) 選 Disney+。只剩 `disney-page-my.json` 的片，順序相同。log 有 `filter=disney`。換篩選前後，假資料的讀取次數相同。(3) 切到「節目」頁再回到「我的清單」頁。篩選仍是 Disney+。(4) 重新啟動。篩選是全部。(5) 只用鍵盤把篩選換成 Netflix。(6) 移除 Disney+ 再啟動。沒有篩選。(7) 切成拆開模式。這一頁照 REQ-UX-091 用服務切換。 | UX-MERGED-LIST |
| REQ-MSV-074 | 合併模式的搜尋結果是 1 個結果格，2 個服務的結果依共通規則交錯（決定 188 第 5 點）。同一部片在 2 個服務都有時不合併，各有 1 張卡片（REQ-MSV-003）。篩選和 REQ-MSV-073 相同：「全部｜Netflix｜Disney+」，預設全部，換篩選不送請求，同一次執行中記住。換新的搜尋詞時，篩選保留 （lead 確認，決定 188）。一個服務的搜尋失敗時，結果格只有另一個服務的結果，失敗提示照 REQ-MSV-011。一個服務較慢時，先顯示另一個服務的結果，載入後補進來，已顯示的卡片位置不變。REQ-MSV-010 的穩定與比對條件照舊，每個服務各自檢查。播放器顯示結果或換篩選時印 1 行 log：`[ui] merged list page=search filter=<all、netflix 或 disney> items=<張數>`。 | (1) 用 2 個服務都有結果的詞搜尋。順序是 2 個服務的結果 1:1 交錯，每張卡片有來源標示。(2) 選 Netflix。只剩 Netflix 的結果，順序和服務給的相同。(3) 再搜尋另 1 個詞。篩選仍是 Netflix。(4) 設 `NFVIEW_INJECT_NET_ERR=0:60:catalog.disney` 再搜尋。3 秒內出現 Netflix 的結果，畫面有 Disney+ 搜尋失敗的提示。(5) 用 REQ-MSV-003 的片名搜尋。結果有 2 張卡片，來源標示不同。(6) 切成拆開模式。結果照 REQ-MSV-012 依服務分組。 | UX-MERGED-LIST |
| REQ-MSV-075 | 合併模式的「節目」與「電影」頁不分服務，沒有服務切換（決定 188，示意稿第 5 項方案 B）。Netflix 的排與 Disney+ 格狀頁（REQ-UX-090）的分頁一起列出。每個 Disney+ 分頁畫成 1 排，排名稱是分頁名稱 （lead 確認，決定 188）。排的順序：2 個服務的排依共通規則 1:1 交錯，Netflix 的第 1 排在最前面 （lead 確認，決定 188）。每排的標題有來源標示。這 2 頁不做同類排合併 （lead 確認，決定 188）。Disney+ 分頁的排捲進畫面時，才送這個分頁的 `set` 請求。請求和 REQ-UX-090 選分頁時送的相同，往右載入更多用 `after`。不一次送全部分頁的請求 （lead 確認，決定 188）。Netflix 的排照現在載入。播放器組好頁面時印 1 行 log：`[ui] merged page page=<shows 或 movies> netflix=<排數> disney=<排數>`。 | (1) 開「電影」頁。排的順序是 Netflix 第 1 排、Disney+ 第 1 個分頁、Netflix 第 2 排……。沒有服務切換。(2) Disney+ 分頁的排名稱和 `disney-grid-movies.json` 的分頁名稱相同。(3) 開頁時，log 只有畫面內的 Disney+ 分頁的 `set` 請求。往下捲時，每個分頁的排進入畫面才出現它的請求。(4) 在 Disney+ 分頁的排往右捲到最後。請求帶 `after`，新卡片接在最後。(5) 「節目」頁同 (1)～(4)，用 `disney-grid-shows.json`。(6) 切成拆開模式。這 2 頁照 REQ-UX-091 與 REQ-UX-090。 | UX-MERGED-PAGES |
| REQ-MSV-076 | 本機播放紀錄（決定 188 第 3 點、issue #612）。browse 播放 Netflix 或 Disney+ 的片真的開始時，播放器寫入 1 筆紀錄，欄位只有第 13.2 節的 4 個。真的開始是引擎回報開始播放或第 1 個畫面。外部播放器在工作階段開始成功時寫入。預告片、開始失敗、取消都不寫入。換下一集時，照新的集寫入。每個 `service` 加 `title` 只留 1 筆，新的覆寫舊的。最多 500 筆，超過時刪掉最舊的。紀錄不存片名、海報、進度、設定檔、登入資料，不送到任何服務。CLI 的 `omniplay play` 不寫入。紀錄和模式無關，拆開模式也寫入。寫檔用暫存檔加 `rename`，檔案權限 600，目錄 700。寫檔在背景執行，不卡畫面。寫入失敗時印 1 行 `[history] write failed`，播放照常。檔案讀不到或格式錯誤時當成空的紀錄，印 1 行 `[history] unreadable, start empty`，不刪原檔。`--fake` 與 `test-*` 用 `fake/` 目錄（REQ-CLI-063）。移除服務不刪紀錄。每次寫入印 1 行 log：`[history] record service=<服務 id> title=<id>`。REQ-PLAY-113 與 REQ-MSV-063 的目錄清單多 1 個檔：資料目錄的 `play_history.json`。 | (1) 單元測試：`record` 後 `last_played` 回傳這個時間。同一個 `service` 加 `title` 再寫 1 次，筆數不變，時間是新的。寫到第 501 筆時，最舊的 1 筆不見。(2) 單元測試：檔案不存在、內容損壞時，`load` 回空的紀錄，原檔還在。(3) 單元測試：檔案權限 600。(4) `browse --fake` 播 1 部片幾秒。`fake/play_history.json` 有 1 筆。`jq '.items[0] \| keys'` 只有 `at`、`item`、`service`、`title`。log 有 `[history] record`。(5) 播 1 部預告片。筆數不變。(6) 播 1 部影集的集。`title` 是影集的 id，`item` 是集的 id。(7) 把資料目錄改成唯讀再播。log 有 `[history] write failed`，播放照常。(8) 照 REQ-PLAY-113 的方法執行 `fd --newer`。比 REQ-MSV-063 多的檔只有 `play_history.json`。 | TD-PLAY-HISTORY |

## 14. 登入（專用瀏覽器設定檔）

來源是 lead 決定 208（使用者送出 UX-MOCKUP-LOGIN 的確認表單，勾選紀錄 `docs/design/confirmations/UX-MOCKUP-LOGIN-20261225-171304.json`）與技術段落 `wt/lead-build/login-profile.md`。畫面照示意稿 `docs/design/UX-MOCKUP-LOGIN.html` 的方式 1 與方式 5（design-378）。

共通規則：

- Netflix、Disney+、YouTube 都用專用瀏覽器設定檔登入（決定 208 第 1 點）。
- 帳號與密碼只在服務自己的登入頁輸入。omniplay 沒有帳密欄位。
- User-Agent 是瀏覽器自己的值。omniplay 不改，不加偽裝參數（REQ-XPL-025）。
- cookie、token 與網址的查詢字串不印出，不寫進 log。
- 現有的貼上方式保留，當作找不到瀏覽器時的備用，不在畫面上提示（決定 208 第 3 點）。
- 開發與測試的 agent 不讀 `~/.config/omniplay/` 的內容。測試用暫時的 `HOME` 與 XDG 變數（REQ-CLI-063）。
- 驗收照決定 191：邏輯用 PR 的 CI 與假的 `Cdp`。真實帳號只在 REQ-MSV-081、082 實測。Netflix 的實測要租約，由 qa 做。Windows 的 Edge 實測等 home 恢復，由 win-lead 做。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-MSV-080 | 共用模組 `src/login_browser.rs` 開專用瀏覽器（lead 決定 208，`wt/lead-build/login-profile.md`）。找瀏覽器的順序：Linux 是 `google-chrome-stable`、`google-chrome`、`chromium`；Windows 是標準安裝位置的 Edge（`msedge.exe`）。設定檔目錄是 `~/.config/omniplay/<服務>/browser/`，建立時權限 700。參數有 `--user-data-dir`、`--no-first-run`、`--disable-extensions`。Linux 用 `--remote-debugging-pipe`。Windows 用 `--remote-debugging-port=0`，再讀設定檔目錄的 `DevToolsActivePort`，只連 `127.0.0.1`。不連 `127.0.0.1:9222`、`9223`，只連自己開的瀏覽器。同一個設定檔同一時間只開 1 個瀏覽器：用設定檔目錄的鎖檔判斷，已開著時等它關閉，最多 30 s。CDP 方法用允許清單，新增的只有 `Network.getCookies`，`urls` 參數一定要帶這個服務的網域。log 只寫步驟名稱與 ok 值。`disney_login_browser.rs` 改用這個模組，行為不變。 | `cargo test` 用假的 `Cdp`：(1) 允許清單以外的方法回傳錯誤，沒有送出。(2) `Network.getCookies` 沒帶 `urls`，或帶了其他服務的網域：回傳錯誤。(3) 暫時 `HOME` 下建立的設定檔目錄權限是 700。(4) 啟動參數有上面 3 個參數，沒有 `--user-agent`。Linux 有 `--remote-debugging-pipe`，沒有 `--remote-debugging-port`。(5) 鎖檔存在時等待，鎖檔 30 s 內沒有消失時回傳錯誤，沒有開第 2 個瀏覽器。(6) 3 個候選都不存在時，回傳「找不到瀏覽器」。REQ-DSN-030 現有的測試都通過。review 檢查：沒有 `9222`、`9223`，沒有改 User-Agent 的參數，log 沒有 cookie 與 token。 | TD-LOGIN-BROWSER |
| REQ-MSV-081 | 第一次登入（Netflix、YouTube）：`omniplay login netflix`、`omniplay login youtube` 沒有參數時，終端機印「omniplay 會開一個專用瀏覽器視窗。請在視窗內登入。」，開瀏覽器到服務的登入頁。播放器每 2 s 用 `Network.getCookies` 檢查登入用的 cookie 名稱有沒有出現，只看名稱。哪些名稱代表已登入，照現有 cookie 檔的讀取程式。出現後，寫進現有的 cookie 檔，格式和貼上的結果相同，再關閉瀏覽器。5 分鐘內沒有登入時，關閉瀏覽器，結束碼 1，印出備用的貼上指令。找不到瀏覽器時，用現有的貼上方式（REQ-YT-025、REQ-CLI-052）。 | `cargo test` 用假的 `Cdp` 與假時鐘：(1) 第 6 s 出現登入用的 cookie：cookie 檔的內容和貼上同樣 cookie 的結果相同，出現後 5 s 內關閉瀏覽器，結束碼 0。(2) 5 分鐘都沒有出現：瀏覽器關閉，結束碼 1，stdout 有貼上指令。(3) 找不到瀏覽器：進入貼上方式，從 stdin 讀。log 沒有 cookie 的值。qa 實測（決定 191 的本機實測）：YouTube 不用租約，Netflix 要租約。各登入 1 次，登入完成後 5 s 內瀏覽器視窗關閉，之後 `omniplay` 能讀到這個服務的首頁。 | NF-LOGIN-BROWSER、Y-LOGIN-BROWSER |
| REQ-MSV-082 | Disney+：`omniplay login disney` 改用 `~/.config/omniplay/disney/browser/`，不再用暫時的設定檔，所以網頁的登入狀態會記住。換 token 照 REQ-DSN-030 的 PKCE。網頁已經登入時，PKCE 在背景完成，不開視窗，不用使用者輸入。網頁也要登入時，才開視窗（lead 確認，`wt/lead-build/login208-lead.md`）。 | `cargo test` 用假的 `Cdp`：`--user-data-dir` 是 `disney/browser/`，不是暫時目錄。登入結束後，這個目錄還在。qa 實測 1 次：第 1 次登入後再執行 1 次 `omniplay login disney`，不用輸入帳密就完成，登入資料檔有更新。 | DSN-LOGIN-PROFILE |
| REQ-MSV-083 | 記住後再開：已登入的服務，啟動 omniplay 時不開任何瀏覽器視窗，直接用現有的登入資料（Netflix、YouTube 的 cookie 檔，Disney+ 的 token）。 | `cargo test` 用暫時 `HOME` 與有效的假登入資料：啟動選片後，沒有啟動瀏覽器的程序。qa 實測：REQ-MSV-081 之後再開 omniplay，沒有瀏覽器視窗出現。 | NF-LOGIN-BROWSER、Y-LOGIN-BROWSER、DSN-LOGIN-PROFILE |
| REQ-MSV-084 | 過期時背景更新：播放或選片時這個服務的登入失效（REQ-YT-094 的訊號、REQ-DSN-031 的 refresh 失敗、Netflix 現有的訊號），播放器先用同一個設定檔在背景更新 1 次。背景更新加 `--headless=new`，不開視窗。Netflix、YouTube：載入服務的網頁，讀登入用的 cookie，有時寫進 cookie 檔，再送 1 次原本的請求。Disney+：用 PKCE 換新的 token，網頁也要登入時才開視窗。背景更新的時限是 30 s（lead 確認，`wt/lead-build/login208-lead.md`）。同一個服務每次失效只更新 1 次，失敗後不再自動重試，直到使用者重新登入。程式重新啟動後，可以再背景更新 1 次（lead 確認，`wt/lead-build/login208-lead.md`）。 | `cargo test` 用假的 `Cdp` 與假的 HTTP 回應：(1) 失效後啟動 1 次瀏覽器，參數有 `--headless=new`。(2) 背景更新成功：cookie 檔或 token 有更新，原本的請求再送 1 次，畫面沒有登入失效的提示。(3) 背景更新失敗或超過 30 s：進入 REQ-MSV-085 的狀態，之後同一個服務沒有再啟動瀏覽器。(4) 程式重新啟動後再失效 1 次：再啟動 1 次背景更新。qa 實測（選做）：用過期的測試帳號狀態做 1 次，不用使用者的帳號。 | NF-LOGIN-BROWSER、Y-LOGIN-BROWSER、DSN-LOGIN-PROFILE |
| REQ-MSV-085 | 背景更新失敗時，選片畫面照 REQ-MSV-040 顯示「登入已失效」列，文字是「<服務> 登入已失效。背景更新失敗。」與「要再登入一次，才能看訂閱與推薦。」，有「重新登入」與「稍後」按鈕（示意稿方式 1 的第 3 個畫面）。「重新登入」執行這個服務的登入流程（REQ-MSV-081、082）。「稍後」收起這一列，到下次啟動前不再出現（lead 確認，`wt/lead-build/login208-lead.md`）。重新登入畫面（REQ-MSV-041）的方法清單改成只有專用瀏覽器，不列出貼上方式（決定 208 第 3 點）。YouTube 不用這一列：背景更新失敗時改用未登入模式，提示照 REQ-YT-094（決定 209 第 3 點）。 | `cargo test` 用 REQ-MSV-084 的失敗情境：狀態是登入失效，文字和上面相同，有 2 個按鈕。按「重新登入」啟動 1 次這個服務的登入流程。按「稍後」後這一列消失，同一次執行沒有再出現。重新登入畫面的方法清單沒有貼上方式。qa 用 `browse --fake` 的登入失效假資料看畫面。 | NF-LOGIN-BROWSER、Y-LOGIN-BROWSER、DSN-LOGIN-PROFILE |
| REQ-MSV-086 | 帳號中心：選片畫面的設定裡有「帳號中心」，每個服務 1 列：Netflix、Disney+、YouTube（Windows 版沒有 YouTube，REQ-YT-060）。每列有服務名稱（純文字）、狀態、上次確認的時間、到期時間、1 個按鈕。狀態是「未登入」「已登入」「登入已失效」3 種。上次確認的時間是最後 1 次請求成功的時間，沒有時顯示「—」。到期時間只在知道時顯示，不知道時寫「到期時間不明」。按鈕照狀態：未登入是「登入」，已登入是「登出」，登入已失效是「重新登入」（示意稿方式 5）。「登入」與「重新登入」執行這個服務的登入流程。版面照示意稿方式 5，不用服務的標誌與品牌配色。 | `cargo test` 用暫時 `HOME` 與 3 種假的登入狀態：每列的狀態文字與按鈕和上面的對應相同。沒有到期時間的服務顯示「到期時間不明」。Windows 的 CI build：沒有 YouTube 那 1 列。qa 用 `browse --fake` 看 3 種狀態的畫面。 | UX-ACCOUNT-HUB |
| REQ-MSV-087 | 登出：帳號中心按「登出」，出現確認畫面：「登出 <服務>」「會刪除這個服務的登入狀態與專用設定檔目錄。刪除後要重新登入才能播放。」，按鈕是「登出並刪除設定檔」與「取消」。按下「登出並刪除設定檔」，刪除這個服務的登入資料與 `browser/` 目錄，不刪其他服務的檔。這個設定檔的瀏覽器開著時，先關閉它。只關 omniplay 自己開的瀏覽器，用設定檔目錄的鎖檔判斷。5 s 內沒有關閉時，登出失敗，不刪目錄，畫面顯示原因（lead 確認，`wt/lead-build/login208-lead.md`）。刪除後狀態是「未登入」。 | `cargo test` 用暫時 `HOME`，3 個服務都放假的登入資料與 `browser/` 目錄：登出 Netflix 後，Netflix 的登入資料與 `browser/` 不存在，Disney+ 與 YouTube 的檔不變，Netflix 的狀態是「未登入」。按「取消」：檔案都不變。Netflix 的鎖檔存在、假瀏覽器 5 s 內沒有關閉：登出失敗，`browser/` 與登入資料都還在，畫面有原因。沒有鎖檔時，不關其他瀏覽器的程序。 | UX-ACCOUNT-HUB |

## 決定紀錄

| 項目 | 決定 | 來源 |
|---|---|---|
| 來源標示 | 用服務名稱的純文字。服務名稱只可出現在來源標示與登入提示。其他訊息照 DEF-BRAND-TEXT。REQ-BRW-072 已寫明例外 | pm 決定（`handoff/KICKOFF-pm.md`） |
| 移除服務 | 只把 `enabled` 改成 `false`，不刪除登入資料。加回時不用重新登入。設定放 `~/.config/omniplay/services.json`（0.4.0 之前是 `nfview`） | pm 決定、lead（`docs/multiservice/plan.md` 第 7 節） |
| 登入失效時列出的片子 | 用最後一次成功取得的首頁，標示「登入已失效」與取得時間。期限 7 天，超過不顯示。目錄快取的位置與內容依 lead 規畫 | pm 決定、sa（期限）、lead（做法） |
| 名稱與重新登入方式 | 服務 id `netflix`、`disney`。注入變數 `NFVIEW_FAKE_AUTH_EXPIRED`、`NFVIEW_INJECT_NET_ERR` 的 `catalog.<服務 id>` 範圍、`NFVIEW_INJECT_NET_DELAY`、`NFVIEW_FAKE_LICENSE_ERR`。重新登入用終端機指令，畫面不放帳號密碼欄位，遮罩的驗收只留在 PIN | lead（`docs/multiservice/plan.md` 第 9 節） |
| 目錄快取和 REQ-BRW-071 | REQ-BRW-071 管海報的快取目錄。目錄快取在另一個目錄，由 REQ-MSV-044 規定 | sa |
| 設定檔選擇 | 選單多服務共用，一律在 GUI 完成。記住的設定檔存在服務設定檔的 `profile` 欄位，只存 id，不存 PIN。PIN 只在畫面輸入，不寫 log、不存檔、不出現在命令列或環境變數。設定檔 id 不寫進 log。記住的設定檔不存在時回到選單 | pm 決定（backlog P1 列）、coordinator 補充、lead（`docs/multiservice/plan.md` 第 8 節） |
| 設定檔的任務拆分 | P1 是資料面（REQ-PRF-014、017、030～033），用 `cargo test` 與假的 HTTP 回應驗收。P2 是畫面（REQ-PRF-010～013、015、016、018），用 `--fake` 在無頭顯示上驗收 | lead 拆分（`docs/multiservice/plan.md` 8.1 節）、pm（backlog） |
| 設定檔的假資料 | `--fake` 的假資料有 2 個以上設定檔，含 1 個有 PIN。各設定檔的首頁片名不同，用來檢查切換 | pm（backlog P1 列）、sa |
| 沒有加密的內容 | 可以用 libav 在本程序內解碼，只限 manifest 與分段都沒有加密訊號。任何加密都走 CDM 或判定不支援。金鑰要由播放器自己取得的（HLS `AES-128`、沒有 DRM `KEYFORMAT` 的 `SAMPLE-AES`、ClearKey）判定不支援。CDM 失敗不改道。SSAI 廣告照播。log 欄位 `path=cdm` 或 `path=clear` | lead 決定 54 |
| D1 拆分 | D1 拆成 D1-HLS、D1-LOGIN、D1-CATALOG、D1-PLAY、D1-PROFILE（暫定）。只支援無廣告方案，身分宣告 Linux 上的 Chrome，只給 480p 時照樣接受。Axinom 的 CBCS 測試內容算公開測試內容 | lead 決定 59、pm（backlog e892ff7） |
| D1-HLS 的測試內容 | Angel One（HLS `cenc`、clear lead、`EXT-X-DISCONTINUITY`、WebVTT）與 Axinom（HLS `cbcs`、`EXT-X-BYTERANGE`）。開發指令是 `test-hls <cenc|cbcs> [秒數]`。字幕先用 Angel One 驗收，T4 結果不是 WebVTT 時再改派 | lead 決定 60 |
| HLS `SAMPLE-AES` 的解讀 | 「判定不支援」限制的是播放器自己取得金鑰解密。金鑰由平台 DRM 處理時（Widevine `KEYFORMAT` 經 CDM，FairPlay `skd://` 經 AVContentKeySession），走決定 55 的 2 種路徑之一，不在限制內 | lead 決定 62 |
| YouTube 第 1 版 | 只支援 Premium，免費帳號顯示不支援。不顯示字幕，不執行 BotGuard。`base.js` 的 `n` 與 signature 函式只在沙箱執行，有時間與記憶體上限。REQ-CLR 的里程碑維持 YouTube 一般影片，條件是 T13 成立。Premium、BotGuard 與 T13 的部分由決定 71 取代 | lead 決定 68 |
| YouTube 免費帳號 | 決定 68 的 L1、L3 改寫：BotGuard 只在實際的瀏覽器引擎內執行，所有請求的身分和引擎一致。免費帳號的廣告照原樣播放，不跳過、不封鎖、不縮短。R-youtube-free 可行之前不派 Y-SABR、Y-JSC。不可行時 REQ-CLR 改回 Tubi | lead 決定 71 |
| YouTube 引擎與登入 | 引擎用 WebKitGTK，請求的身分是它實際的 User-Agent。使用者貼 cookie 登入，cookie 經 stdin 交給引擎。輔助程序每次播放啟動 1 次，取得 token 後結束。有 PO token 後顯示字幕。廣告（L5）等 T5、T6 後再定 | lead 決定 72 |
| 每條軌各自判斷加密 | Disney+ 的音訊分段可能沒有加密。每條軌各自判斷：影片有加密只走 `DecryptAndDecodeFrame`，加密的音軌用 CDM `Decrypt` 加 libav，不加密的音軌用 libav。選音軌不因為沒有加密而優先 | lead 決定 59 補充 3、4 |
| 從瀏覽器帶入 Disney+ 登入 | 只帶網頁版 SDK 的 refresh token，使用者自己複製貼上，換 token 成功才存檔。和瀏覽器輔助登入並存，是第 2 種方法（REQ-DSN-032、033） | lead 決定 78、182 補充 |
| Disney+ 瀏覽器登入改回 refresh token | 決定 80 撤回。輸入照決定 78，只貼 `__bam_sdk_access--disney-svod-3d9324fc_prod` 鍵的 `context.refreshToken` 欄位（決定 83，BAM 不接受 identity 的 refresh token），開頭是 `{` 時拒絕，換新走 BAM。D1-LOGIN-IDENTITY 只改 `docs/usage.md`，補複製後馬上貼上、不按登出、`invalid_grant` 時重新複製的操作要求（REQ-DSN-032、033） | lead 決定 81、83 |
| YouTube 廣告的略過按鈕 | 只在服務的回應有 `skipAdRenderer`、播放時間到達 `skipOffsetMilliseconds` 時顯示。使用者按下才略過，送 `skip` 回報。不自動略過（REQ-YT-022） | lead 決定 84 第 1 點 |
| Disney+ CDN 網址的遮罩 | log 遮罩網址路徑中的簽章參數。REQ-MSV-061 的驗收加搜尋 `rg 'hmac=|psid=|aid=|did='`，0 筆 | lead 決定 86 第 6 點（triage `docs/triage/DEF-DSN-MULTIMAP.md` 6.2 節） |
| Netflix 第 2 路試用 | 預設單路。lead 啟用後，原路是 USER-BROWSE 時另發 1 路給 qa，限 1 次 30 秒無頭試播，E123 或未釋放就停止（REQ-MSV-031、032） | lead 決定 90 |
| REQ-MSV-063 的路徑 | 改用 omniplay 名稱：`~/.config/omniplay/`、`$XDG_CACHE_HOME/omniplay/catalog/`，和 REQ-CLI-054 一致（qa `docs/qa/M6.md` 第 49 行） | lead 決定 58、75 |
| 海報快取的路徑 | `$XDG_CACHE_HOME/omniplay/posters/`，舊目錄不搬、不讀、不刪（DEF-POSTER-CACHE-PATH）。用詞表的服務設定檔與目錄快取也改成 omniplay 名稱 | lead 決定 99 |
| Disney+ 讀回進度 | 詳細頁用 `getPage` 的 `resume` 動作與 `focus`，集的進度另送 `POST userState`（網頁版也送），「繼續觀看」用 `getSet` 的 `userState`。`getSeason` 照舊，不讀 `playhead`。explore `v1.10` 支不支援 `userState` 待合併後確認（REQ-DSN-041） | qa `docs/qa/NF-OBS-DSN-1221.md`、lead 決定 146 |
| Disney+ 的預設音軌 | 換集沿用目前語言優先，再來是設定檔的 `playbackLanguage`，沒有時選 `en`，都沒有時照原本的規則。換音軌不改設定檔，不送 `updateProfileLanguagePreferences`（REQ-DSN-017） | lead 決定 178（`docs/qa/NF-OBS-BATCH2.md` 第 30 項） |
| 登入失效的標示與重新登入 | 分區進入登入失效的狀態時，最上方有「登入已失效」列與「重新登入」按鈕，有沒有快取都一樣。啟動後任何請求收到「沒有登入」也進入這個狀態，不定時送請求偵測。重新登入畫面列出現在能用的方法，Disney+ 的第 1 個方法是瀏覽器輔助登入，第 2 個是 `--from-browser`。畫面沒有輸入欄位（REQ-MSV-040～043） | lead 決定 181 與補充（使用者回報，`docs/triage/RELOGIN-181.md`） |
| Disney+ 的登入方法 | 終端機輸入密碼與 email 驗證碼都不做（reCAPTCHA Enterprise）。`omniplay login disney` 改成瀏覽器輔助登入：經 CDP 開瀏覽器，使用者在這個視窗登入，omniplay 監看這個分頁的導覽取得 `code`，再換 token。開不了瀏覽器、CDP 連不上或逾時 5 分鐘時，改成貼網址。不送 `device/authorize`（REQ-DSN-030、REQ-MSV-041） | lead 決定 182、補充、補充 2（`docs/triage/DEF-DSN-PASSWORD-LOGIN.md` 7.2 節，使用者手動實測 1 次） |
| 整合介面（合併／拆開模式） | 設定畫面切換合併或拆開，預設合併，存在 `settings.json`。合併只改畫面，不加請求，各服務保留服務的順序再 1:1 交錯。繼續觀看另用本機播放紀錄排前面（TD-PLAY-HISTORY，欄位照 issue #612）。首頁同類排照第 13.1 節的對照表合併。我的清單與搜尋加「全部｜Netflix｜Disney+」篩選。節目、電影頁在拆開模式用服務切換，合併模式混合（REQ-MSV-070～076） | lead 決定 188（使用者勾選 UX-MOCKUP-MERGED） |
| YouTube 開工 | 拆成 Y-LOGIN、Y-PLAY、Y-CATALOG、Y-ADS-PLAY、Y-SUBS、Y-UI。L5 維持 A。L4 暫定：輔助程序每次播放 1 次，片中廣告時段最多再 1 次。Y-ADS-PLAY 合併前，有廣告就停止，不播正片（REQ-YT-028）。請求限 spec 第 3 節，不送遙測。畫面等 UX-MOCKUP-YT 確認。REQ-YT 的里程碑照新的任務改寫（REQ-YT-040～047 是 Y-CATALOG）。Y-PLAY 再拆出 Y-PLAY-SABR（媒體面），REQ-YT-024、REQ-CLR-002、006 的里程碑改成 Y-PLAY-SABR（`wt/lead-build/y-play-tech.md` 第 0 節）。之後另開 Y-PLAY-WIRE（接上 engine 與統計，`wt/lead-build/yt-catalog-708-lead.md` 第 2 節）：REQ-YT-024 改成 Y-PLAY-WIRE，REQ-CLR-006 的 YouTube 實播檢查也在 Y-PLAY-WIRE | lead 決定 197 |
| YouTube 畫面 | 使用者確認 UX-MOCKUP-YT：版本 2 網頁式格狀，各區不混用。YouTube 是獨立分頁（M2），不進合併清單。播放頁顯示章節、留言（預設收合，點開才載入）、推薦、說明。留言是 `next` 的接續請求，只讀（REQ-YT-060～072） | lead 決定 199 |
| YouTube `n` 與 signature 的做法 | 只抽出函式（原 REQ-YT-002）無法再用：字串在全域字串表，用執行時算出的索引讀取。改成在 rquickjs 沙箱內執行整份 `base.js`，用 yt-dlp 的 EJS 求解程式找函式。沙箱權限不變。前處理上限 30 s、512 MiB，每次呼叫 2 s、64 MiB。前處理結果依播放器版本快取。任務 Y-JSC-EJS（REQ-YT-002～004） | lead 決定 200 |
| YouTube 廣告照 YT-OBS | L5 維持 A，不載入 `ad_status.js`、`pagead/id`。只有 `instreamVideoAdRenderer` 或 `adSlotRenderer` 才算廣告，只有預測照常播放（REQ-YT-028）。片頭廣告和正片同一條 SABR，照 `MEDIA_HEADER` 分開，輔助程序只取正片的 token（L4 改寫）。片中廣告第 1 版有實際廣告時停止。統計的時間與 cookie（REQ-YT-029）。廣告回報照 `pings`，不送 `activeView*`。按略過回到正片，同時段下一則不播（REQ-YT-080～084） | lead 決定 204 |
| YouTube 補本機線 | 只選不加密的 H.264 與 AV1（8 bit、非 HDR），同解析度選 H.264，VP9 不做。上限是顯示器高度與設定值（預設 1080）的較小值（REQ-YT-090，決定 207）。畫質選單沿用播放器選單，換畫質從目前位置重開 SABR（REQ-YT-091）。只在播放清單裡自動播下一部（REQ-YT-092）。續播只用服務回應的位置，沒有就不做（REQ-YT-093）。cookie 失效照現有的登入失效畫面（REQ-YT-094） | lead（`wt/lead-build/yt-fill-local.md` 第 2 節） |
| 登入改用專用瀏覽器設定檔 | 3 個服務都用 `~/.config/omniplay/<服務>/browser/` 開 Chrome、Chromium 或 Edge 登入。Netflix、YouTube 經 `Network.getCookies` 只讀這個服務的網域，Disney+ 照舊用 PKCE。過期時先背景更新，失敗才提示。另做帳號中心。貼上方式只當備用，畫面不提示（REQ-MSV-080～087） | lead 決定 208 |
| YouTube 的登入改成選用 | 沒有 cookie 時用未登入模式，首頁、搜尋、播放照常。登入只解鎖訂閱、播放清單、觀看紀錄、續播、年齡限制與會員影片。cookie 失效時背景更新失敗就改用未登入模式，顯示不擋畫面的提示，不開登入失效畫面。訪客識別只放記憶體（REQ-YT-065、094、095） | lead 決定 209 |
| YouTube 漸進式載入 | 先量首頁 7.3 s 的組成，只加 log（REQ-YT-100）。再改畫面：先畫骨架卡片，1 個回應畫 1 批，縮圖先放預留框，觀看頁分區載入。只改畫面，不改請求。第 1 版沒有頻道頁，改用訂閱與播放清單頁（REQ-YT-100～105） | 使用者需求，lead（`wt/lead-build/y-progressive-load.md`） |
| YouTube 捲動和 Netflix 一致 | YouTube 的格狀頁、搜尋結果與觀看頁改用 `browse_scroll.rs` 的動畫與甩動，參數照 REQ-UX-068、069，不另訂數值。方向鍵的捲動也用動畫。觀看頁左右 2 區各自捲動（REQ-YT-110～112） | 使用者需求，lead（`wt/lead-build/y-scroll-parity.md`） |
| 片中廣告第 2 版 | 使用者決定先做有廣告的影片能播。片中廣告有實際廣告時照片頭廣告的方式播，播完從廣告前的位置接著播正片。有登入與未登入都驗收。SSAP 照舊停止。片頭廣告加未登入的實測（REQ-YT-080、083） | lead（`wt/lead-build/y-ads-priority.md`） |
| 片頭廣告不只看 adPlacements | 正片之前影片 id 不是正片的分段當成片頭廣告照原樣播完。沒有 `player` 的資料時不顯示略過、不送 `pings`。Y-ADS-MIDROLL 等觀察到實際的片中廣告再做（REQ-YT-080、083） | lead 決定 218 |
| YouTube 視窗播放 | YouTube 的播放開在一般視窗，使用者自己切全螢幕。`Esc` 只關選單與退出全螢幕，不結束播放。結束用「返回」、`Q`、`Backspace`。大小與位置用 UX-WINDOW-STATE 的播放畫面那組記錄，Wayland 只記大小。Netflix 與 Disney+ 不變（REQ-YT-120～122） | 使用者需求，lead（`wt/lead-build/yt-windowed-play.md` 第 1 節） |
| YouTube 首頁的分類標籤列 | 標籤在首頁回應的 `richGridRenderer.header.feedFilterChipBarRenderer`。點標籤用它的 continuation 送 `browse`，回應的 `reloadContinuationItemsCommand` 取代卡片。卡片的續載 token 只取 `continuationItemRenderer` 的。全新的未登入訪客沒有標籤列。1 列、左右捲動，用共用的捲動參數。離開首頁再回來照舊（REQ-YT-130～132） | 使用者需求，lead（`wt/lead-build/y-home-chips.md`），qa `docs/qa/Y-HOME-CHIPS-OBS.md` |
| 清單外的廣告改成停止 | 正片之前收到的影片 id 不是正片，也不是任何 1 則廣告的 `externalVideoId` 時，停止並顯示 `ADS_MSG`，不播也不跳過。播放前不先等 SABR 回應找它。取代決定 218 的「照原樣播完」（REQ-YT-080） | lead 決定 245 第 4 點 |
| YouTube 在另一個視窗播放 | 選片視窗留在原地，播放開在另一個視窗。關閉播放視窗只結束播放。同時只有 1 個播放視窗，再選另一部時換掉內容。取代 REQ-YT-120～122 的換頁方式（REQ-YT-140～145） | 使用者更正需求，lead（`wt/lead-build/y-popup-play.md`），1 個播放視窗是 sa 決定 |
