# DEF-DSN-PASSWORD-LOGIN：Disney+ 密碼登入回 bad-credentials（triage）

lead 決定 181 的回覆第 2 點，方法 B。前一次的調查：`docs/triage/DEF-DSN-LOGIN.md`。

## 結論

- 網頁版的密碼登入不走 BAM 的 `login` GraphQL。登入頁改由 MyDisney 的 identity SDK 處理，帶使用者到 `login.disney.com` 登入（OIDC）。[推論，可能性高，依據見第 2 節]
- 12-15 的登入頁已經是同樣的設定。DEF-DSN-LOGIN 只比對了 `_app` 中的 BAM `login`，沒有看登入頁實際選哪一條路。所以「omniplay 和網頁版的請求相同」這個前提不成立。
- omniplay 送的 BAM `login` 是舊的路徑。網頁版只在 identity SDK 不能用時才走這條路。這組帳號用網頁版登入時，密碼是由 `login.disney.com` 比對的。BAM 的 `login` 回 `bad-credentials`，和網頁版的結果無法直接比較。
- 修正方向：密碼登入改走 `login.disney.com` 的流程。這是網頁版的公開協定，在決定 56 的範圍內。要先查清楚 `login.disney.com` 的協定步驟，見第 4 節。
- 第 2 段的結果（第 6～8 節）：`login.disney.com` 的密碼登入要 reCAPTCHA Enterprise，終端機輸入密碼不可行。建議改成瀏覽器輔助登入，並把換新改用 `login.disney.com/token`。

## 1. 查法

- 2026-12-24 下載公開的登入頁 `https://www.disneyplus.com/identity/login`（200，7118506 bytes）與頁面上的 11 個 JS（`prod-static.disney-plus.net`，都是 200）。build 是 `2db546de`。
- 不帶 cookie，不送登入請求，不用帳號。User-Agent 是 Linux 的 Chrome。
- 和 12-15 下載的登入頁（build `99e42011`）比對設定。
- 下面的位置是 JS 檔的位元組位置（`rg -b`）。檔案在 triage 的 scratchpad，不放進 repo。

## 2. 登入頁怎麼選登入路徑

### 2.1 登入頁的元件

`68548-f1a4f7000fda6eea.js`（`/identity/login` 頁面的元件，位置 7356 起）：

- 計算 `M`。`M` 是真時，呼叫 identity SDK 的 `launchIdentityFlow({prefilled_email, ...})`，帶使用者到 `login.disney.com`。
- `M` 是假時，才顯示舊的表單。舊表單用 BAM 的 `login`，和 omniplay 相同。
- `M = P(identitySDK 設定, U, u) && !Y`：
  - `P`（`54616-64c125f72e9b6092.js` 模組 96620）：`u` 是真、設定的 `featureFlows[流程]` 是真、`U` 是真，3 個都成立才是真。一般登入的流程是 `standard`。
  - `u`：`identitySDK.enabled`（`_app` 模組 60164，位置 3098703）。`sessionStorage` 有 `dss_identity_sdk_enabled` 時以它為準。
  - `U`：遠端旗標 `wpnx-web-identity-v5-sdk-login-enabled`。值在執行時向旗標服務取得，登入頁的 HTML 沒有。
  - `Y`：`blockedClients` 的 User-Agent 與地區比對。

### 2.2 登入頁的設定

登入頁 HTML 的 `feature-configuration.general.identitySDK`（12-15 與 12-24 相同）：

| 欄位 | 值 |
|---|---|
| `clientId` | `DTCI-DISNEYPLUS.WEB` |
| `enabled` | `true` |
| `environment` | `prod` |
| `rolloutPercentage` | `1000`（上限 1000，等於全部瀏覽器） |
| `featureFlows.standard` | `true` |
| `postAuthRedirectUri` | `https://login.disney.com/relay/DTCI-DISNEYPLUS.WEB/passkey` |
| `blockedClients` | 只有 1 筆，User-Agent 含 `gm_browser` 且地區是 `CA` |

- `rolloutPercentage` 的用法（`_app` 位置 3269500 起）：瀏覽器在 `localStorage` 存 1 個 0～999 的隨機數，小於 `rolloutPercentage` 時啟用。值是 1000，所以每個瀏覽器都啟用。
- `u` 是真，`standard` 是真，使用者不在 `blockedClients`。所以只要遠端旗標 `U` 是真，網頁版就走 `login.disney.com`。
- 旗標 `U` 的值無法從公開 JS 確定。設定是全部啟用，所以 `U` 是真的可能性高。
- 另一個旗標 `enableIdentityOneIdAuthentication` 是 `false`。它是更舊的 OneID 路徑，和這次無關。

### 2.3 和其他觀察一致

- DEF-DSN-LOGIN 8.7：網頁版登入後，首頁用 `login.disney.com` 發的 token 取代 BAM token。`--from-browser` 帶入的就是這種 token（`DTCI-DISNEYPLUS.WEB-PROD.token`）。
- D0 的 T1 觀察（`docs/qa/D0.md`）只記錄了登入頁開啟時的 `registerDevice` 與 `exchangeDeviceGrantForAccessToken`，沒有輸入資料。所以沒有觀察到密碼送到哪裡。

## 3. 對現有功能的影響

- **密碼登入**：omniplay 的 BAM `login` 是網頁版的備用路徑。服務如何用這條路徑比對已經移到 MyDisney 的帳號，JS 看不出來。這是 `bad-credentials` 最可能的原因。
- **換新 token** [推論]：`--from-browser` 帶入的是 `login.disney.com` 的 token。網頁版只用 `https://login.disney.com/token` 換新（DEF-DSN-LOGIN 8.7.4）。omniplay 用 BAM 的 `refreshToken` 換新。12-24 的登入失效（`docs/triage/RELOGIN-181.md`）可能和這個差異有關。TD-DSN-REFRESH-LOG 的 log 可以確認。

## 4. 下一步

### 4.1 第 2 段：查 `login.disney.com` 的協定（要 lead 核准範圍）

要寫成 swe 能實作的步驟，還需要下列公開資料。都不帶 cookie，不送帳號資料：

1. `https://login.disney.com/.well-known/openid-configuration`：授權與 token 端點、支援的 grant。
2. `login.disney.com` 的登入畫面與它的 JS。要查 3 件事：
   - email、密碼送到哪個端點。identity SDK 設定的是 `orchestrationURL: https://login.disney.com/orchestration-adapter/v1`。
   - 欄位名稱。
   - 有沒有人機驗證。
3. 開登入畫面要帶 `client_id`、`redirect_uri`、PKCE 的參數。只開畫面，不送 email 或密碼。

決定 181 的 B 只包含 `disneyplus.com` 登入頁。這一步還要下載 `login.disney.com` 公開頁面，所以先請 lead 核准。

### 4.2 第 2 段完成後的修正（預估）

- `omniplay login disney` 改走 `login.disney.com`：授權碼加 PKCE，在終端機輸入 email 與密碼，換到 token 後存檔。
- 換新改用 `https://login.disney.com/token`（`grant_type=refresh_token`）。`--from-browser` 的 token 也一起改用這個端點。
- 舊的 BAM `login` 保留為備用，或移除，由 lead 決定。
- 不需要使用者在網頁版做任何事。

### 4.3 可以先做的小任務

TD-DSN-REFRESH-LOG（lead 回覆第 2 點）：服務拒絕換新時，stderr 印 HTTP 狀態與錯誤碼（不印值）。和第 2 段無關，可以先派。

## 5. 限制

- 遠端旗標 `wpnx-web-identity-v5-sdk-login-enabled` 的值沒有確認。如果它是假的，網頁版走 BAM 的 `login`，DEF-DSN-LOGIN 的結論（剩下傳輸層）仍然成立。
- 本文件只有公開 JS 的位置、欄位名稱與設定值。沒有 API 金鑰、token、email 或密碼。

## 6. 第 2 段：`login.disney.com` 的協定（2026-12-24）

lead 核准範圍（`dsn-password-login-reply.md`）。

### 6.1 查法

- 下載 `https://login.disney.com/.well-known/openid-configuration`（200）。
- 開授權端點 1 次，只帶網頁版公開 JS 的參數：
  - `client_id=DTCI-DISNEYPLUS.WEB`。
  - `redirect_uri=https://login.disney.com/relay/DTCI-DISNEYPLUS.WEB/passkey`（登入頁的 `postAuthRedirectUri`，`_app` 位置 3584445 的 identity SDK 初始化用它）。
  - `response_type=code`、`scope=openid`、`response_mode=query`。
  - 自己產生的 `state` 與 PKCE（S256）。
- 授權端點回 302，轉到 `login.disney.com` 的登入畫面（`/<語言>/<地區>/DTCI-DISNEYPLUS.WEB/interaction`）。下載這個畫面（200）、它的 42 個 JS 與 `siteconfig.js`。
- 不帶 cookie。回應沒有 `set-cookie`。沒有送 email、密碼，沒有送表單或驗證碼請求。User-Agent 是 Linux 的 Chrome。
- 轉址網址中的交易 token 沒有記錄。下面的位置是 JS 檔的位元組位置。

### 6.2 OIDC 設定

| 欄位 | 值 |
|---|---|
| `authorization_endpoint` | `https://login.disney.com/authorize` |
| `token_endpoint` | `https://login.disney.com/token` |
| `device_authorization_endpoint` | `https://login.disney.com/device/authorize` |
| `grant_types_supported` | `authorization_code`、`refresh_token`、device code、token exchange |
| `response_types_supported` | `code` |

- 授權端點接受網頁版的 `redirect_uri`。
- 網頁版是公開用戶端：`exchangeCode` 只送 `grant_type`、`code`、`redirect_uri`、`client_id`、`code_verifier`，沒有 client secret。

### 6.3 登入畫面怎麼送密碼

- GraphQL 端點：`https://login.disney.com/api/graph`（`4758-4cb7243444146cb3.js` 位置 4152 的 `ORCHESTRATION_API_URL` 預設值）。
- 密碼用 `mutation login($input: LoginInput!)`，變數 `{input:{loginValue, password}}`（`7695-e54b949ff4286699.js` 位置 12319，送出在 `3600-6e56a8a564a114f2.js` 位置 24022）。回應有 `oneIDToken` 與 `tokens.idToken`。
- 送出前先取得 reCAPTCHA 的 header（`getRecaptchaHeaders`，`page-6c8db4721d48f776.js` 位置 26221，header 名稱 `g-recaptcha-token`）。
- reCAPTCHA 啟用而且拿不到 token 時，畫面不送密碼。它改走 email 驗證碼，log 寫 `RECAPTCHA_CHECK_FAILED`、`falling back to OTP`。
- `siteconfig.js` 的設定：`reCaptchaEnabled: true`，`disableGoogleRecaptcha: false`，用 reCAPTCHA Enterprise。
- email 驗證碼（`requestUnauthenticatedOtp`）也附上 reCAPTCHA 的 header。拿不到 token 時仍然送出。另外有工作量證明（`enableOtpPowChallenge: true`）：服務回 challenge，用戶端算出答案再送 1 次（`3867-7a049fc018da05f4.js` 位置 7300 起）。
- 沒有找到其他機器人檢查：沒有 Akamai、PerimeterX、DataDome、Kasada 這類腳本。Arkose 的旗標是 `false`。

### 6.4 換新 token 的請求

identity SDK（`_app` 位置 3444306）：

- `POST https://login.disney.com/token`，`content-type: application/x-www-form-urlencoded`，`accept: application/json`。
- 內容：`grant_type=refresh_token`、`client_id=DTCI-DISNEYPLUS.WEB`、`refresh_token`。
- header：`authorization: Bearer <目前的 access token>`、`X-Disney-Identity-Operation: refreshToken`。瀏覽器有註冊過的裝置時，另加 `X-Disney-Identity-Device-Token` 與 `Device-ID`。
- 回應欄位見 DEF-DSN-LOGIN 8.7.2，例如 `access_token`、`refresh_token`、`expires_in`、`refresh_expires_in`、`access_token_type`。

omniplay 現在的做法（`src/disney_auth.rs` 622-645）：`--from-browser` 送 BAM `refreshToken`，取得 BAM token。之後都用 BAM 換新。網頁版已經不用 BAM 換新。

## 7. lead 的 3 個問題

### 7.1 登入畫面有沒有機器人檢查

有。密碼登入要 reCAPTCHA Enterprise 的 token（6.3）。

- token 只能由 Google 的 JS 在瀏覽器裡產生。終端機程式自己產生，等於繞過機器人檢查，違反硬界線。
- 結論：**終端機輸入密碼的登入不可行。** BAM 的舊 `login` 也不行，它回 `bad-credentials`（第 3 節）。
- 替代方法，依建議順序：
  1. **繼續用 `--from-browser`，換新改用 `login.disney.com/token`。** 這可以解決 12-24 的登入失效。不需要新的登入方式。
  2. **瀏覽器輔助登入。** omniplay 產生授權網址，使用者在自己的瀏覽器登入，再把登入後的網址貼回終端機。詳見 7.2。這比從 DevTools 複製 token 簡單。
  3. **裝置碼登入（device code）。** 服務有 `device/authorize`。終端機顯示代碼，使用者在手機或電腦輸入。要確認網頁版的 `client_id` 能不能用這個 grant，需要送 1 次 `POST /device/authorize`。這會建立 1 筆待確認的裝置碼，所以先請 lead 決定。不可以改用電視 App 的 `client_id`（冒用其他用戶端）。
- email 驗證碼不建議：仍然附 reCAPTCHA，服務是否要求這個 header 不明。試 1 次就會寄出驗證信。

### 7.2 終端機怎麼取得授權碼

- 網頁版的 `redirect_uri` 是 `login.disney.com/relay/...`，再由服務端轉到 `disneyplus.com`。終端機程式收不到這個轉址。
- 不能改用 `localhost` 或其他 `redirect_uri`：那是沒有註冊的網址，用了等於冒用。本次也沒有試。
- 可行的做法（7.1 的第 2 項）：
  1. omniplay 產生 PKCE 與 `state`，印出授權網址。參數同 6.1。
  2. 使用者在自己的瀏覽器開這個網址，正常登入。reCAPTCHA 由瀏覽器處理。
  3. 登入完成後，瀏覽器轉到 `disneyplus.com/...`。網址上有 `code` 與 `state`。
  4. 使用者複製網址列的網址，貼到終端機。輸入不顯示。
  5. omniplay 比對 `state`，用 `code` 與自己的 `code_verifier` 向 `login.disney.com/token` 換 token（`grant_type=authorization_code`）。
- 不確定的 2 點 [推論]：
  - 中繼頁轉到 `disneyplus.com` 時，網址上是否保留 `code`。中繼頁由服務端處理，JS 看不到。
  - `disneyplus.com` 的頁面找不到自己的 `state`，推測不會用掉這個 `code`。code 只能用 1 次，所以要實測。
  - 確認方法：使用者用這個流程登入 1 次。

### 7.3 換新改用 `login.disney.com/token` 的步驟

可以和登入方式分開做。

1. `--from-browser` 不再用 BAM 的 `refreshToken` 換 BAM token。改成：
   - 用貼上的 refresh token，照 6.4 送 1 次 `login.disney.com/token`。
   - 回應的 `access_token_type` 要是 `Account`。
   - 存檔時記下 token 的來源 `identity`，以及 `refresh_expires_in` 換算的到期時間。
2. 來源是 `identity` 的登入，access token 直接放進 BAM 請求的 `Authorization`。網頁版也是這樣做（DEF-DSN-LOGIN 8.7.4）。
3. access token 快到期時（剩 60 秒以內，網頁版的做法），照 6.4 換新。換新後，新的 refresh token 覆寫舊的。
4. 服務拒絕換新（4xx）時，判成登入失效。5xx、429、網路錯誤保留登入資料。和現在的規則相同。
5. 舊的登入資料檔（沒有來源欄位）照舊走 BAM，直到使用者重新登入。
6. log：`[disney] refresh source=identity status=<狀態>`。不印值。

驗證：

- 單元測試用假的回應：請求的網址、form 欄位、2 個 header，換新後新值覆寫舊值，401 判成登入失效。
- qa 實測：用 `--from-browser` 重新登入，確認首頁與播放可以用。再用測試用的環境變數把 access token 的到期時間提前，確認換新成功、播放可以用。

風險：BAM 的播放 API 是否接受 `login.disney.com` 的 access token，只有網頁版的 JS 作依據。第 1 次 qa 實測就能確認。

## 8. 建議的任務拆法

| 任務 | 內容 | 前提 |
|---|---|---|
| TD-DSN-REFRESH-LOG | 換新被拒時印狀態與錯誤碼 | 已派 |
| DEF-DSN-IDENTITY-REFRESH（新） | 7.3：`--from-browser` 的 token 改用 `login.disney.com/token` 換新 | 無，可以先派 |
| DEF-DSN-PASSWORD-LOGIN | 改成 7.2 的瀏覽器輔助登入。終端機輸入密碼的流程停用，提示改用新方法 | 使用者實測 1 次 7.2 的流程（中繼頁是否保留 `code`）。可以先用手動網址測，不需要程式 |
| 裝置碼登入 | 7.1 第 3 項 | lead 決定是否送 1 次 `POST /device/authorize` 確認 |

`docs/usage.md` 的「密碼登入修好前」要改寫。密碼登入因為 reCAPTCHA 不會修好。這一點由 pm 決定寫進哪個任務。
