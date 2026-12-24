# DEF-DSN-PASSWORD-LOGIN：Disney+ 密碼登入回 bad-credentials（triage，第 1 段）

lead 決定 181 的回覆第 2 點，方法 B。前一次的調查：`docs/triage/DEF-DSN-LOGIN.md`。

## 結論

- 網頁版的密碼登入不走 BAM 的 `login` GraphQL。登入頁改由 MyDisney 的 identity SDK 處理，帶使用者到 `login.disney.com` 登入（OIDC）。[推論，可能性高，依據見第 2 節]
- 12-15 的登入頁已經是同樣的設定。DEF-DSN-LOGIN 只比對了 `_app` 中的 BAM `login`，沒有看登入頁實際選哪一條路。所以「omniplay 和網頁版的請求相同」這個前提不成立。
- omniplay 送的 BAM `login` 是舊的路徑。網頁版只在 identity SDK 不能用時才走這條路。這組帳號用網頁版登入時，密碼是由 `login.disney.com` 比對的。BAM 的 `login` 回 `bad-credentials`，和網頁版的結果無法直接比較。
- 修正方向：密碼登入改走 `login.disney.com` 的流程。這是網頁版的公開協定，在決定 56 的範圍內。要先查清楚 `login.disney.com` 的協定步驟，見第 4 節。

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
