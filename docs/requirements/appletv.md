# 需求：Apple TV（REQ-ATV）

## 來源

- 使用者要求：「https://tv.apple.com/ 開始實作 apple tv」（lead 決定 250，2026-12-26）。
- 使用者接受 Apple 條款的風險，繼續做登入與播放（決定 256，R-APPLETV 第 9 節 U1）。
- 研究：`docs/research/R-APPLETV.md`（PR #1030）。結論是有條件可行，Linux 的 Chrome（Widevine L3）拿得到正片的 license。
- 觀察：`docs/qa/APPLETV-OBS1.md`～`APPLETV-OBS4.md`。OBS4 補了 R-APPLETV 第 11 節的 T1～T4。`docs/qa/APPLETV-PROGRESS-OBS.md` 記了觀看狀態的請求（第 1 節）與 OBS5（第 2 節）。
- lead 的判斷：`wt/lead-build/lead-appletv-obs4.md`、`wt/lead-build/appletv-play1-notes.md`、`wt/lead-build/r1024.md` 第 4 節、`wt/lead-build/lead-progress-obs-decision.md`。

## 共通規則

- 硬界線和 Netflix、Disney+ 相同（決定 55、56、256 第 2 點）：
  - 不偽造身分。User-Agent 與 `sec-ch-ua-platform` 寫 Linux 的 Chrome，兩者一致。
  - 不宣稱較高的安全等級、HDCP 等級或裝置能力（REQ-XPL-025）。
  - 用未修改的 Widevine CDM。加密的影片只走 `DecryptAndDecodeFrame`，不用只解密的路徑。
  - CDM 或服務拒絕時，播放失敗，不另找做法（決定 54）。
- 只送網頁版自己會送的請求（決定 74）。只用網頁用戶端自己的 token 與公開協定，不用官方 App 的 token、端點身分或金鑰。
- 請求一律用帳號的商店區域（決定 254 補充 4，REQ-ATV-010）。
- log、文件與測試資料不寫 cookie、token、`challenge`、`license`、key 的值，也不寫網址的查詢值。
- 開發與測試的 agent 不讀 `~/.config/omniplay/appletv/` 的內容。測試用暫時的 `HOME` 與 XDG 變數（REQ-CLI-063）。
- 播放有加密的內容要有租約（決定 161）：`tools/nflease.py run --service appletv -- ...`，同一時間 1 個。播完用 `return` 歸還。測試不登出（決定 256 第 2 點）。
- 測試視窗一律用 `tools/headless.sh`。
- 介面不用 Apple 的商標、標誌、品牌配色與專用字型。服務名稱的純文字只用在來源標示與登入提示。
- 每次實測都可能改變帳號的「繼續觀看」（R-APPLETV 第 7 節）。qa 照 Netflix 的做法，先記下再播。
- 里程碑欄的任務 ID 照 `tasks/queue-local.md` 第 249～254 列。APPLETV-PROGRESS 是 lead 新開的任務，由 pm 登錄。

## 1. 登入

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-ATV-001 | `omniplay login appletv` 照決定 208 的做法（REQ-MSV-080、081）。(a) 設定檔目錄是 `~/.config/omniplay/appletv/browser/`，建立時權限 700。(b) 開瀏覽器到 `https://tv.apple.com/` 的登入頁。使用者自己輸入帳密與雙重驗證碼，agent 不經手，也不看畫面。(c) 每 2 s 用 `Network.getCookies` 檢查，網址只給 `https://tv.apple.com/`。cookie `media-user-token` 出現時，算已登入。只看名稱。(d) 5 分鐘內沒有登入時，關閉瀏覽器，結束碼 1。(e) 已登入時，啟動 omniplay 不開瀏覽器（REQ-MSV-083）。 | `cargo test` 用假的 `Cdp` 與假時鐘：(1) `--user-data-dir` 是 `appletv/browser/`，權限 700。(2) 第 6 s 出現 `media-user-token`：寫入登入資料，關閉瀏覽器，結束碼 0。(3) 5 分鐘沒有出現：結束碼 1。(4) `getCookies` 的網址只有 `https://tv.apple.com/`。qa 實測 1 次（lead 開視窗，使用者自己登入）：登入後再開 omniplay，沒有瀏覽器視窗出現。 | APPLETV-LOGIN |
| REQ-ATV-002 | cookie 名稱的允許清單（APPLETV-OBS4 第 1.2 節，lead `appletv-play1-notes.md` 第 8 點）。`getCookies` 可能帶出整個 Apple 帳號共用的 cookie，所以只保存播放與目錄需要的名稱，其他的丟掉，不寫檔。允許清單是目錄請求實際帶的 9 個：`media-user-token`、`mut-refresh`、`pltvcid`、`pldfltcid`、`itua`、`itspod`、`vrep`、`cmrc_shld_mk_ck`、`geo`。登入資料檔放在 `handoff/CREDENTIALS.md` 寫的位置，權限 600。 | `cargo test` 用假的 `Cdp`，cookie 有允許清單的 9 個加 3 個其他名稱：登入資料檔只有 9 個名稱，權限 600。log 沒有任何 cookie 的值。 | APPLETV-LOGIN |
| REQ-ATV-003 | 2 種 token（APPLETV-OBS4 第 1.3 節）。(a) 使用者 token：主清單與 `me/account` 的 header `media-user-token`、`fpsRequest` 的 header `x-apple-music-user-token`，值都是 cookie `media-user-token` 的值。(b) `authorization`：`Bearer` 加網頁用戶端共用的 token（JWT，有效期 70 天）。網頁的 JS 檔裡有同樣的值。取得的規則（lead 確認，`wt/lead-build/lead-atv-003-030.md`）：① 照網頁版載入頁面，不帶 cookie。先 `GET https://tv.apple.com/` 的 HTML，再 `GET` 它引用的同網域 `/assets/*.js`，在 JS 裡找 JWT。② 找到的 JWT 要符合：3 段 base64url，header 有 `kid`，payload 的 `exp` 在現在之後。③ 值只放本程序的記憶體，`exp` 過了就重新取得。不寫檔，不寫進原始碼、測試資料與文件。④ 找不到時停止，訊息是「無法取得服務網頁的 token」，不改用寫死的值。⑤ log 只印 `[appletv] web token ok=<0\|1>`，不印值、長度與 `exp`。(c) 2 種 token 不在 localStorage、sessionStorage 與 meta 標記，不從那裡讀。 | `cargo test` 用假的 HTTP 伺服器：(1) 主清單與 `fpsRequest` 的請求有 `authorization` 與使用者 token 的 header，沒有 `Cookie` header。(2) 使用者 token 的值等於登入資料的 `media-user-token`。(3) 執行後，資料目錄與設定目錄沒有含 `authorization` 值的檔案。(4) log 沒有 token 的值。(5) 假的 HTTP 伺服器有 HTML 加 2 個 JS，其中 1 個有假的 JWT：取得的值等於假 JWT，HTML 與 JS 的請求沒有 `Cookie` header，log 有 `web token ok=1`。沒有 JWT 時：回傳「無法取得服務網頁的 token」，log 有 `web token ok=0`。(6) 假 JWT 的 `exp` 已過：不採用。 | APPLETV-LOGIN |
| REQ-ATV-004 | 登入失效時照 REQ-MSV-084 在背景更新 1 次。（lead 確認，`wt/lead-build/lead-atv-003-030.md`）(a) 第 1 版把 `me/account` 的 HTTP 401 當成登入失效。真實的失效訊號是 [待觀察]：swe 不用帳號看真實回應（硬界線）。qa 遇到真實的登入失效時，記下訊號，寫在 OBS。測試不登出（決定 256 第 2 點），不為了觀察故意讓登入失效。和 401 不同時開 Redo。(b) 更新失敗時，第 1 版只有 CLI：印 1 行登入失效的訊息，結束碼不是 0。登入失效的畫面在 APPLETV-CATALOG 做。(c) `fpsRequest` 的 `status=-1002` 不算登入失效（REQ-ATV-023 (e)）。 | `cargo test` 用假的 HTTP 伺服器：(1) `me/account` 回 401：背景更新 1 次，加 `--headless=new`。(2) 更新失敗：印 1 行登入失效的訊息，結束碼不是 0，不再自動重試。(3) `fpsRequest` 回 `status=-1002`：沒有背景更新。(4) APPLETV-CATALOG：更新失敗時顯示登入失效的畫面。 | APPLETV-LOGIN、APPLETV-CATALOG |

## 2. 區域

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-ATV-010 | 帳號的商店區域（APPLETV-OBS4 第 1.1 節，lead `appletv-play1-notes.md` 第 6、7 點）。已登入時，用 `GET amp-api.music.apple.com/v1/me/account` 的 `meta.subscription.storefront`（例如 `tw`）。主清單的 `cc` 是同一個區域的大寫（`TW`），目錄 API 的 `sf` 是同一個區域的商店代碼（`143470`）。網址的區域段、`cc`、`sf` 一定要是同一個區域。`sf` 從片子頁面 HTML 內嵌的 JSON 取得（lead 確認，`wt/lead-build/lead-progress-obs-decision.md`）。網頁版的 HTML 有 `"sf":"<值>"`，JS 檔與帳號的回應也有同樣的數字（APPLETV-PROGRESS-OBS 第 2.2 節）。這個值在 JSON 內的位置是 [待觀察]。swe 不用帳號看真實回應，先用假的 HTML 寫測試。qa 在 APPLETV-PLAY 的驗收記下實際的位置，和實作不同時開 Redo。不在程式裡寫死國家與 `sf` 的對照表（R-APPLETV 第 6.2 節）。 | `cargo test` 用假的回應，`storefront` 是 `tw`：(1) 主清單的 `cc` 是 `TW`。(2) 目錄請求的 `sf` 和假回應給的值相同。(3) 3 個值不是同一個區域時，不送請求，回傳錯誤。qa 實測 1 次：log 的區域和帳號相同（只記區域代碼）。 | APPLETV-LOGIN、APPLETV-PLAY |
| REQ-ATV-011 | 區域的規則（R-APPLETV 第 6.3 節）。(a) 已登入但讀不到區域：停止，顯示錯誤，不送 license 請求。不預設 US（APPLETV-LOGIN、APPLETV-PLAY）。(b) 使用者貼上其他區域的網址（APPLETV-PLAY）：只取片子的 id，改用帳號的區域。帳號的區域沒有這部片時，顯示「你的地區沒有這部影片」。(c) 沒有登入（APPLETV-CATALOG）：用貼上的網址的區域段。沒有網址時，用使用者設定的區域。都沒有時，用服務首頁給的區域。這時只能看目錄與沒有加密的預告片。(d) 登入後，丟掉沒有登入時的區域與目錄快取（APPLETV-CATALOG）。 | `cargo test` 用假的回應：(1) `me/account` 回錯誤：沒有 `fpsRequest`，畫面有錯誤訊息，log 沒有 `US`。(2) 帳號是 `tw`，貼上 `/us/` 的網址：請求的 `cc` 是 `TW`。(3) 帳號的區域沒有這部片：顯示「你的地區沒有這部影片」。(4) 沒有登入時看過的目錄，登入後不再顯示。 | APPLETV-LOGIN、APPLETV-PLAY、APPLETV-CATALOG |

## 3. 播放

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-ATV-020 | 播放的入口。`omniplay play <tv.apple.com 網址>` 播 1 部已訂閱的正片。第 1 版只接受電影的網址（`/movie/.../umc.cmc.<id>`），片子的 id 是網址裡的 `umc.cmc.<id>`。`episode`、`show` 的網址回傳「第 1 版只支援電影的網址」。原因：集的網址要送哪個請求沒有觀察，集的播放移到 APPLETV-DETAIL（REQ-ATV-041）（lead 確認，`wt/lead-build/lead-progress-obs-decision.md`）。單獨的 `umc.cmc.<id>` 第 1 版不接受。要有 `appletv` 的租約，沒有時不播。`OMNIPLAY_PLAY_ONLY` 支援 `appletv`，由 `src/playguard.rs` 處理（lead `appletv-play1-notes.md` 第 2 點）。`playguard` 用字串 `appletv` 檢查。`ServiceId` 加 Apple TV 移到 APPLETV-CATALOG（REQ-ATV-040）（lead 確認，`wt/lead-build/lead-atv-003-030.md`）。 | `cargo test`：(1) `parse_target` 認得 `https://tv.apple.com/tw/movie/<名稱>/umc.cmc.<id>`，取出 id。`episode`、`show` 的網址回傳「第 1 版只支援電影的網址」。(2) `OMNIPLAY_PLAY_ONLY=appletv` 時，Netflix 的網址不播。qa 實測（租約 `--service appletv`，`tools/headless.sh`）：播 1 部正片 60 s，10 s 內出現畫面與聲音，結束碼 0。 | APPLETV-PLAY |
| REQ-ATV-021 | 主清單與子清單（APPLETV-OBS4 第 1.4、2.5 節）。主清單的網址用目錄 API 的 `playables[].assets.hlsUrl`。集的 `hlsUrl` 和網頁版播放時主清單的 `id` 相同（APPLETV-PROGRESS-OBS 第 2.1 節）。電影的 `hlsUrl` 是不是同 1 個，是 [待觀察]：qa 在 APPLETV-PLAY 的驗收確認（lead `lead-appletv-obs4.md` 第 5 節第 1 點）。主清單不帶 cookie，用 REQ-ATV-003 的 2 種 token。子清單帶 4 個 cookie：`cmrc_shld_mk_ck`、`geo`、`itspod`、`vrep`。清單用現有的 HLS 解析（`hls::open`），結構照 `src/disney_play.rs`。 | `cargo test` 用假的 `hlsUrl` 與假的 HLS 伺服器：(1) 主清單的請求沒有 `Cookie` header。子清單的請求只有這 4 個 cookie。(2) 459 個 `EXT-X-STREAM-INF`（含 `HDCP-LEVEL`、`ALLOWED-CPC`）的假主清單：解析沒有錯誤。 | APPLETV-PLAY |
| REQ-ATV-022 | 選軌（lead `lead-appletv-obs4.md`「選軌」，取代 R-APPLETV 的 L4 上限 864×486）。影片只選 `HDCP-LEVEL=NONE` 的 `avc1` variant，從中選最大的。觀察到的是 k3，最大 864×432。不宣稱 HDCP，所以不選 `TYPE-0`、`TYPE-1`。`hvc1`、`dvh1` 不選（L3 不能用）。音訊選 AAC 的群組（REQ-DSN-021）。log 印實際的解析度。 | `cargo test` 用 OBS4 結構的假主清單（`NONE`、`TYPE-0`、`TYPE-1` 都有，最大 3840×1920）：選到的影片是 `HDCP-LEVEL=NONE` 的 `avc1` 裡最大的，沒有選 `TYPE-0` 的 1920×960。音訊是 AAC。qa 實測：log 的解析度寬度不超過 864。 | APPLETV-PLAY |
| REQ-ATV-023 | license（APPLETV-OBS4 第 2.2、2.3、2.6 節）。(a) 服務憑證：`GET play.itunes.apple.com/.../widevineCert` 的回應內容直接是 `SignedDrmCertificate`（第 1 個位元組 `0x0a`，觀察 705 bytes），原樣交給 `set_server_certificate`。(b) PSSH：選到的 key 的 `data:` 網址內容（base64）就是完整的 `pssh` box，不用自己組成。(c) 每個 key 開 1 個 CDM session，各自送 1 個 `POST play-edge.itunes.apple.com/.../fpsRequest`（TD-CDM-MULTISESSION 的多個 session）。內文是 `streaming-request`：`version` 與 `streaming-keys[]` 的 `id`、`lease-action`（開始時是 `start`）、`challenge`、`uri`（該 key 的 `data:` 網址）、`key-system`、`adamId`、`svcId`、`isExternal`。`adamId`、`svcId`、`isExternal` 用 `assets.fpsKeyServerQueryParameters`。(d) 回應的 `streaming-response.streaming-keys[]` 每個 `status` 都是 0，才把 `license` 交給 CDM。(e) 任何 1 個 `status` 不是 0，停止播放。HTTP 狀態碼是 200 也一樣。錯誤訊息寫「服務沒有發出播放授權」與代碼，不寫成區域錯誤，也不當成同時播放的上限（R-APPLETV 第 3.5 節）。不改用其他路徑。 | `cargo test` 用假的 HTTP 伺服器：(1) `set_server_certificate` 收到的位元組和假的 `widevineCert` 回應相同。(2) `generateRequest` 的 PSSH 和假 `data:` 網址的 base64 內容相同。(3) 影片與音訊 2 個 key：送出 2 個 `fpsRequest`，`lease-action` 都是 `start`，`uri` 各是自己的 `data:` 網址。(4) 2 個 `status` 都是 0：2 個 session 都裝了 license。(5) 音訊的 `status` 是 -1002，HTTP 200：播放停止，訊息有「服務沒有發出播放授權」與 -1002，沒有「地區」。 | APPLETV-PLAY |
| REQ-ATV-024 | 解密與解碼。影片的加密是 `cbcs`（`SAMPLE-AES` 加 Widevine 的 `KEYFORMAT`），只走 `DecryptAndDecodeFrame`。音訊有加密時，用 CDM 的 `Decrypt` 再用 libav 解碼。清單或初始化分段只要有 1 個加密訊號，整部片走 CDM。沒有任何加密訊號的預告片，可以用 libav 解碼（決定 54、59 補充 3 與補充 4）。解碼後的畫面與音訊只留在本程序的記憶體。 | qa 實測（同 REQ-ATV-020）：log 有 `[video] path=cdm scheme=cbcs`，沒有 `DecryptAndDecodeFrame status` 的錯誤。播 60 s，跳轉 2 次，結束碼 0。review 檢查：沒有呼叫只解密影片的 API。 | APPLETV-PLAY |
| REQ-ATV-025 | 停止與釋放（lead `lead-appletv-obs4.md` L2，取代 `r1024.md` 第 4 節的 L2）。(a) 停止時照網頁版送 `lease-action=stop` 的 `fpsRequest`。網頁版只對音訊的 key 送，omniplay 也照這樣，不自己多送。(b) 回應都是 `status=0`：log 印 `[appletv] license released`。失敗或沒有送：印 `[appletv] sessions closed n=<N>`。(c) 之後呼叫 `Cdm::close_all()`。`Drop` 不送關閉（TD-CDM-MULTISESSION 的 lead 判斷）。(d) 只送音訊的 `stop` 時，伺服器有沒有一起釋放影片的 key，是 [待觀察]。驗收時連播 2 次確認。 | `cargo test` 用假的 HTTP 伺服器：(1) 停止：送出 1 個 `lease-action=stop`，`uri` 是音訊的 key。回 `status=0`：log 有 `license released`，2 個 session 都關閉。(2) 回 `status=-1002`：log 有 `sessions closed n=2`，沒有 `license released`。qa 實測：同 1 部連播 2 次，各 30 s，中間歸還再領租約。第 2 次的 `status` 都是 0，記在驗收紀錄。 | APPLETV-PLAY |
| REQ-ATV-026 | 第 1 版不續約（lead `lead-appletv-obs4.md` 第 5 節第 2 點）。回應的 `renew-after`（觀察 10679、10680）的單位與 `x-apple-renewal` 的用途是 [待觀察]，不用它們排續約。播放超過 license 的期限時，照現有的 license 到期處理。請求的 `x-apple-renewal` header 照網頁版送（觀察開始與停止都是 `true`）。 | `cargo test`：播放中沒有第 2 個 `lease-action=start` 的請求。review 檢查：沒有用 `renew-after` 排計時器。 | APPLETV-PLAY |
| REQ-ATV-027 | log 與租約（R-APPLETV 第 5 節）。(a) 2 個 key 都拿到 license 後，印 1 行 `[appletv] license <N> bytes`，`<N>` 是總位元組數。(b) 確認超過同時播放上限時，印 `[appletv] quota:` 加代碼。超過上限的代碼是 [待觀察]，不故意開多路播放去找。不認得的 `status` 印一般的錯誤，不印 `quota:`。(c) `tools/nflease.py` 用這些 log 判斷狀態。 | `cargo test`：(1) 2 個 key 都成功：log 只有 1 行 `license`，數字是 2 個 license 的位元組數相加。(2) 不認得的 `status`：log 沒有 `quota:`。 | APPLETV-PLAY |
| REQ-ATV-028 | hook 的租約檢查（R-APPLETV 第 12.3 節，決定 250 第 5 點）。`tools/hooks/display_guard.py` 的 `SERVICES` 加 `appletv`，`SERVICE_DOMAIN` 加 `"appletv": "tv.apple.com"`（不用 `apple.com`，範圍太大），`LEASE_MSG` 加 `appletv`。這是 APPLETV-PLAY 合併的必要條件：現在的 hook 把 `https://tv.apple.com/...` 判成不需要租約。 | `tools/hooks/test_display_guard.py` 至少 5 種情況：(1) `https://tv.apple.com/...` 沒有租約：擋下。(2) 有 `appletv` 租約：放行。(3) 只有 `netflix` 或 `disney` 租約：擋下。(4) 沒有 `https://` 的 `tv.apple.com/...`：要 `appletv` 租約。(5) `https://tv.apple.com.example.com/...`：照現有的規則要求租約。 | APPLETV-PLAY |
| REQ-ATV-029 | 播放控制和 Netflix 相同：播放與暫停、跳轉、音量與靜音、全螢幕、音軌、快捷鍵（REQ-PLAY-010、020、030、040、070）。第 1 版不做字幕（lead `lead-appletv-obs4.md` 第 5 節第 4 點）。主清單有字幕軌（觀察 285 個，40 種語言），子清單的格式是 [待觀察]，字幕另開任務時再看。設定檔的切換第 1 版不做。 | qa 用 1 部正片照 REQ-PLAY-010、020、030、040、070 的驗收各做 1 次。跳轉的「fragment 開頭」改成 HLS 分段的開頭。 | APPLETV-PLAY |
| REQ-ATV-030 | 觀看狀態的回報（lead 確認，`wt/lead-build/lead-atv-003-030.md`）。照網頁版送請求，讓帳號的「繼續觀看」和網頁版一致。時機（APPLETV-PROGRESS-OBS 第 1.1 節）：(a) 開始播放後送 1 次 `GET tv.apple.com/api/uts/v3/contents/umc.cmc.<id>/player-tabs`。(b) 停止時先送 `GET .../uts/v3/contents/play-metadata/vod`，再送 1 次 `POST tv.apple.com/api/np/play/json`（網頁版的回應是 204）。(c) 播放中、暫停、恢復、跳轉時不送，也不定時送。`play-metadata/vod` 的查詢參數是 `brandId`、`caller`、`externalId`、`hlsAssetDuration`、`locale`、`pfm`、`playablePassThrough`、`sf`、`utscf`、`v`。回應有 `data.canonicalId`、`data.nowPlayingPassThrough`、`data.type`（第 1.2 節）。`np/play/json` 的內文是 JSON（第 1.3 節）。header 是 `authorization`、`media-user-token`、`content-type`、`referer`、`user-agent`、`sec-ch-ua*`，不帶 `x-apple-music-user-token`。欄位：`context.user.id`、`context.user.keyspace`、`context.userAgent`、`context.appleStoreFront`（數字，等於 REQ-ATV-010 的 `sf`）、`context.source`、`context.cadence`、`context.bundleId`、`context.millisecondsSinceEvent`。`event.vodEvent` 有 `playHeadInMilliseconds`（播放器在媒體裡的位置）、`mediaLengthInMilliseconds`（媒體長度）與 `mainContentInfo`。`mainContentInfo` 有 `isDone`、`playHeadInMilliseconds`（正片的位置）、`lengthInMilliseconds`（正片長度）、`passThrough`。「繼續觀看」記的是 `mainContentInfo.playHeadInMilliseconds`，不是播放器的位置（第 1.4 節）。[待觀察]，由 APPLETV-PROGRESS-OBS2 觀察（lead 確認，`wt/lead-build/lead-progress-obs-decision.md`）：① 播放器的位置怎麼換算成正片的位置。媒體比正片長 192 s。② 字串欄位 `context.user.id`、`keyspace`、`source`、`cadence`、`bundleId`、`isDone` 與 `mainContentInfo.passThrough` 各自的來源。`passThrough` 和 `nowPlayingPassThrough` 是否相同。OBS2 之前不寫技術段落。規則：① 只送網頁版播放時送的請求、欄位與時機。swe 不用帳號看真實回應。② 回報失敗不停止播放，log 印 `[appletv] progress failed status=<HTTP 狀態碼>`。③ APPLETV-PLAY 合併後、APPLETV-PROGRESS 合併前，播放不送 `np/play/json`，也不送 `player-tabs`（lead 確認，`wt/lead-build/lead-atv-030-review.md`）。這段期間帳號的「繼續觀看」不會更新，qa 的驗收紀錄寫明。 | `cargo test` 用假的伺服器：(1) 開始播放後只送 1 次 `player-tabs`。(2) 暫停、恢復、跳轉時沒有 `np/play/json`。(3) 停止時 `play-metadata/vod` 在前，`np/play/json` 在後，各 1 次。(4) `np/play/json` 沒有 `x-apple-music-user-token`，`appleStoreFront` 等於假回應的 `sf`。(5) `np/play/json` 回 500：停止的流程照常完成，license 的 `stop`（REQ-ATV-025）照送，結束碼 0，log 有 `[appletv] progress failed status=500`。(6) `play-metadata/vod` 失敗時不送 `np/play/json`，因為內文需要它的回應。log 有 `[appletv] progress failed status=<狀態碼>`，停止的流程照常完成。(7) 停止時的 2 個觀看狀態請求合計時限 5 s。假伺服器不回應時，程式在時限後結束，結束碼 0，log 有 `[appletv] progress failed status=timeout`。理由：網路卡住時視窗不能關不掉（lead 確認，`wt/lead-build/lead-atv-030-review.md`）。qa 實測：播 1 部 60 s 後停止。網頁版的「繼續觀看」（`uts.col.ChannelUpNext`）有這部，`contentPlayCursorInSeconds` 等於 omniplay 送出的 `mainContentInfo.playHeadInMilliseconds` 除以 1000，相差 1 s 以內（lead 確認，`wt/lead-build/lead-progress-obs-decision.md`）。不和播放器的位置比。記在驗收紀錄。 | APPLETV-PROGRESS |

## 4. 目錄

API 都在 `tv.apple.com/api/uts/v3/` 下。共同的查詢參數是 `caller`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v`（APPLETV-OBS4 第 4 節）。這些值從片子頁面 HTML 內嵌的 JSON 取得（lead 確認，`wt/lead-build/lead-progress-obs-decision.md`，APPLETV-PROGRESS-OBS 第 2.3 節）。JSON 內的位置是 [待觀察]。

`utsk` 有 2 個值，`player-tabs` 與 `play-metadata/vod` 不帶 `utsk`。網頁版整頁載入時沒有目錄 API 的請求，在頁面內操作時才有。omniplay 用網頁版在頁面內操作時送的同一種請求（決定 74）。

回應的完整結構只觀察到一部分。swe 不用帳號看真實回應，照觀察到的欄位用假的回應寫測試。qa 驗收時用真實的回應確認，缺的欄位記在驗收紀錄。

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-ATV-040 | 首頁。`ServiceId` 加 Apple TV，選片畫面用的 `match` 都加上它（從 REQ-ATV-020 移來（lead 確認，`wt/lead-build/lead-atv-003-030.md`））。首頁的請求：`GET .../canvases/channels/tvs.sbd.4000`（OBS1）。回應的每個 shelf 是 1 排，照服務給的順序。卡片有海報與片名。回應的欄位路徑是 [待觀察]。海報照現有的海報快取下載（lead 決定 99），主機只用回應指定的，不帶 cookie。 | `cargo test` 用假的回應：排的數量、順序與卡片的片名和假回應相同。qa 實測（已登入，不播放）：首頁至少有 3 排，每排至少 1 張卡片。 | APPLETV-CATALOG |
| REQ-ATV-041 | 詳細頁：劇用 `.../shows/umc.cmc.<id>` 與 `.../shows/umc.cmc.<id>/episodes`（帶 `includeSeasonSummary`），電影用 `.../movies/umc.cmc.<id>`（另帶 `ctx_agid`）。按播放時，用這部的 `playables[].assets.hlsUrl` 照 REQ-ATV-021 開始播放。集的播放從 `shows/<id>/episodes` 的 `data.playables.<playable id>.assets.hlsUrl` 開始（lead 確認，`wt/lead-build/lead-progress-obs-decision.md`）。`<playable id>` 的形式是 `tvs.sbd.4000:<代碼>:<短 id>`。網頁版按集時不送目錄請求，用先前載入的資料（APPLETV-PROGRESS-OBS 第 2.1 節）。整頁載入劇的頁面時，HTML 有沒有集的 `hlsUrl` 是 [待觀察]。季與集的版面照現有的詳細頁（REQ-UX 第 3 節）。 | `cargo test` 用假的回應：(1) 劇的季數、集數與集名和假回應相同。(2) 電影的詳細頁有片名與播放鍵。(3) 按播放：主清單的網址是假回應的 `hlsUrl`。(4) 按集：主清單的網址是假 `episodes` 回應中這集 `data.playables.<playable id>.assets.hlsUrl`。 | APPLETV-DETAIL |
| REQ-ATV-042 | 搜尋：輸入時用 `.../search/hints`（帶 `searchTerm`），送出時用 `.../search`（帶 `searchTerm`、`topResultsOnly`）。結果在 `data.canvas.shelves[]`（`displayType=cardLockup`），每個項目有 `id`、`title`、`type`、`playbackModes`、`releaseDate`。按下項目開詳細頁。 | `cargo test` 用假的回應：(1) 搜尋的請求帶 `searchTerm`，沒有多送別的參數。(2) 結果的片名與類型和假回應相同。(3) 按下 1 個 `Show`：開劇的詳細頁。 | APPLETV-SEARCH |
| REQ-ATV-043 | 繼續觀看：`GET .../shelves/uts.col.ChannelUpNext.tvs.sbd.4000`。回應是 `data.shelf`（`displayType=upNextLockup`），每個項目有 `playable`。進度是 `playable.playEvent.contentPlayCursorInSeconds` 除以 `contentMediaLengthInSeconds`，畫在卡片的進度條。`isDone` 是 true 時不畫進度。按下從 `contentPlayCursorInSeconds` 開始播放。片尾前 5 s 以內從 0 開始（和 REQ-YT-160 (d) 相同）。第 1 版只在 Apple TV 自己的頁面顯示，不進合併的「繼續觀看」（pm 確認）。 | `cargo test` 用假的回應：(1) 游標 600 s、長度 2400 s：進度條是 25%，按下從 600 s 開始，誤差 1 s 以內。(2) `isDone` 是 true：沒有進度條。(3) 游標 2397 s、長度 2400 s：從 0 開始。 | APPLETV-CONTINUE |

## 5. 廣告

| REQ-ID | 需求 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-ATV-050 | 沒有找到 Apple TV 訂閱的廣告方案（R-APPLETV 第 8 節）。之後看到廣告時，照決定 71 原樣播放，不跳過、不封鎖、不縮短。直播不在第 1 版的範圍。 | review 檢查：播放的程式沒有略過或移除分段的邏輯。 | APPLETV-PLAY |

## 決定紀錄

| 主題 | 內容 | 決定者 |
|---|---|---|
| Apple TV 的範圍 | 登入、區域、播放（只選 `HDCP-LEVEL=NONE` 的 `avc1`，約 SD）、停止照網頁版送 `stop`、第 1 版不續約不做字幕與設定檔、目錄的首頁、詳細頁、搜尋、繼續觀看（REQ-ATV-001～050） | 使用者（決定 250、256），lead（`lead-appletv-obs4.md`、`appletv-play1-notes.md`），研究 R-APPLETV，qa 觀察 APPLETV-OBS1～OBS4 |
| Apple TV 的觀看狀態與第 1 版入口 | REQ-ATV-020 第 1 版只接受電影的網址，集的播放移到 APPLETV-DETAIL（REQ-ATV-041）。`sf` 與目錄的共同參數從片子頁面 HTML 內嵌的 JSON 取得（REQ-ATV-010）。REQ-ATV-030 補時機與欄位，驗收改比 `mainContentInfo.playHeadInMilliseconds`，換算與字串欄位的來源等 APPLETV-PROGRESS-OBS2 | lead（`lead-progress-obs-decision.md`），qa 觀察 APPLETV-PROGRESS-OBS |
