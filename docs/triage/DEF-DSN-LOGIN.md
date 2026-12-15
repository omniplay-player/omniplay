# DEF-DSN-LOGIN：Disney+ 登入回 bad-credentials（triage）

issue #156。對象：`src/disney_auth.rs`（D1-LOGIN，9be20de）。

## 結論

- 請求格式和網頁版相同。`login` 的 GraphQL 字串、`operationName`、`variables.input` 的欄位（`email`、`password`）、端點都一樣（第 2 節）。所以服務確實比對了帳密，比對沒有通過。
- 不用帳號送請求，無法確定是哪一個原因。和網頁版比對後，有 3 個差異會讓服務收到的內容和網頁版不同。依可能性排列：
  1. **token 沒有跟著更新**（第 3.1 節）。網頁版的 SDK 每收到 1 個回應，就用回應的 `extensions.sdk.token` 換掉目前的 token，`check` 的回應也一樣。網頁版在 `registerDevice` 之後還會送 `exchangeDeviceGrantForAccessToken`。omniplay 一直用 `registerDevice` 回應的 token 送 `check` 與 `login`。
  2. **密碼字串不同**（第 3.2 節）。omniplay 用 `trim` 去掉密碼前後的空白。`rpassword` 會丟掉 Tab 等控制字元。網頁版照原樣送出。
  3. **少了 2 個 header**（第 3.3 節）：`X-Request-ID` 與 `X-Request-Yp-Id`。
- 建議：1 個 swe 任務同時改 3 項，並加只印名稱的診斷輸出（第 4 節）。之後由使用者再登入 1 次。還是失敗時，診斷輸出可以分辨下一步。

## 1. 查法

- 讀 `src/disney_auth.rs` 與 `rpassword` 7.5.5 的原始碼（`Cargo.lock` 的版本）。
- 下載公開的登入頁 `https://www.disneyplus.com/identity/login`（200，7114656 bytes）與頁面上的 JS。
- 下載公開的 SDK 設定檔 `client-sdk-configs.bamgrid.com/bam-sdk/v7.0/disney-svod-3d9324fc/browser/v36.0/linux/chrome/prod.json`（200）。
- 沒有送 `registerDevice`、`check`、`login` 或其他 API 請求。沒有讀 `~/.config/omniplay/disney/`。沒有讀使用者的 pane 畫面。
- 下面的位置是 `_next/static/chunks/pages/_app-137c0fb56109bf70.js` 的位元組位置（`rg -b`）。檔案在 triage 的 scratchpad，不放進 repo。

## 2. 和網頁版相同的部分

| 項目 | 網頁版（`_app` JS） | omniplay |
|---|---|---|
| `login` | 位置 1180549：`mutation login($input: LoginInput!) { login(login: $input) {...} }`，`operationName:"login"`，`variables:{input:{email:t,password:n}}` | `Q_LOGIN`（第 55 行），`login_password`（第 466 行）。回應欄位比網頁版少，不影響服務比對帳密 |
| 密碼表單 | 位置 1150242 起的模組 38935：`z({email:n,password:M})`。`M` 是輸入框的原始值，沒有 `trim` 或編碼 | 見 3.2 |
| `check` | 位置 568770：`query check($email: String!) {...}`。只有開了實驗旗標時才多送 `validateEmailOnOperations` | `Q_CHECK`（第 54 行），相同 |
| 端點 | SDK 設定檔 `services.orchestration.client.endpoints.query.href` = `https://disney.api.edge.bamgrid.com/v1/public/graphql` | `parse_endpoints`，同一個欄位 |
| 錯誤碼 | 位置 1180549：`BAD_CREDENTIALS="idp.error.identity.bad-credentials"` | `map_code`（第 525 行）只在這個碼時回報帳密錯誤 |
| SDK 版本 | `"36.0.8"`（整份 JS 只有 1 個） | `SDK_VERSION`（第 32 行），相同 |
| 人機驗證 | 登入流程沒有 CAPTCHA。`recaptchaToken` 只出現在付款流程（位置 3664909） | 不需要 |

所以服務收到的是格式正確的 `login`，回應 `bad-credentials` 表示「這個 token 與這組 email、密碼的比對沒有通過」。

## 3. 和網頁版不同的部分

### 3.1 token 的更新（可能性最高）

網頁版：

- 每個 orchestration 回應都經過 `processExtensions`（位置 2317926）。它依序處理 `extensions.sdk.grant`、`extensions.sdk.token`、`session`、`accountDelegationRefreshToken`。
- `processToken`（位置 2320056）：回應有 `extensions.sdk.token` 就換掉目前的 token。`accessTokenType` 是 `Device` 時存成裝置 token，否則存成登入後的 token。
- `query`（位置 2310432）也呼叫 `processExtensions`。所以 `check` 的回應如果帶新的 token，網頁版用新的 token 送 `login`。
- D0 的 T1 實測（`docs/qa/D0.md` 第 59～66 行）：網頁版在 `registerDevice` 之後送 `exchangeDeviceGrantForAccessToken`。

omniplay：

- `device_token`（第 428 行）：`registerDevice` 的回應有 token 就直接用，不送 exchange。swe-84 實測過，回應有 token（PR #152 說明）。
- `check`（第 450 行）只讀 `data.check.nextOperation`，不看 `extensions`。`login_password` 用的還是 `registerDevice` 的 token。

不確定：`check` 的回應有沒有帶新的 token。第 4 節的診斷輸出會印出「有沒有 token、`accessTokenType`、和目前的 token 是否相同」，不印值。

### 3.2 密碼的字串

| 字元 | 網頁版 | omniplay |
|---|---|---|
| 前後的空白 | 照原樣送出 | `TermPrompt::hidden`（第 613 行）用 `trim` 去掉 |
| Tab 與其他控制字元 | 照原樣送出 | `rpassword` 7.5.5 `src/lib.rs` 的 `c if !c.is_control()` 分支以外的字元都丟掉 |
| 非 ASCII（UTF-8） | 照原樣送出 | `rpassword` `src/utf8.rs` 逐字解碼，正確 |
| 貼上（bracketed paste） | 不適用 | `rpassword` 丟掉 `ESC [ ... ~` 序列，正確 |

- email 用 `read_line` 加 `trim`，和網頁版的結果相同。`check` 回 `Login`，表示 email 正確。
- 第 2 次登入只花 5 秒（issue 的背景）。程式先下載 7 MB 的登入頁，再送 3 個請求，之後才問密碼。5 秒內打完 email 與密碼不太可能，所以使用者可能用貼上。貼上的內容如果在前後多了空白，`trim` 會改變密碼。

要問使用者（lead 轉達，使用者只回答是或否，不說內容）：

1. 密碼的開頭或結尾有沒有空白？
2. 密碼有沒有 Tab 或其他不能直接看到的字元？
3. 輸入方式是打字，還是從密碼管理程式貼上？

### 3.3 header

網頁版每個 API 請求的 header 名稱（D0 T1）和 omniplay `Api::headers`（第 352 行）的差異：

| header | 網頁版 | omniplay |
|---|---|---|
| `X-Request-ID` | 每個請求 1 個新的 UUID（位置 1863165 的 `tT="X-Request-ID"`） | 沒有 |
| `X-Request-Yp-Id` | SDK 設定檔的 `commonHeaders`，值是 `{ypServiceId}`。登入頁沒有給 `ypServiceId`，用 SDK 的預設值 `624b805dafc5c73635b1a216`（位置 2017089 的模組 7958，公開常數） | 沒有。PR #152 與 review 已註明 |

另外 1 個和本缺陷無關，但會影響換 token：SDK 設定檔的 `refreshToken` 端點有固定 header `X-Disney-Identity-Operation: refreshToken`。omniplay 的 header 是程式寫死的，沒有讀設定檔的 `headers`。

`X-Disney-Identity-Client-Id` 不用加：登入頁有 `identityClientId`，但網頁版建立 orchestration 物件時沒有傳這個值（位置 2938013），D0 T1 也沒有看到這個 header。

## 4. 修正做法

Scope：`src/disney_auth.rs`（含測試）。其他檔案不改。

1. **token 跟著回應更新。** `Api` 的登入流程用 1 個可變的目前 token。每個回應都檢查 `extensions.sdk.token`，有就換掉目前的 token，下一個請求用新的。`registerDevice` 之後，回應有 `grant.assertion` 時照網頁版送 `exchangeDeviceGrantForAccessToken`，也套用它的 token。
2. **密碼不改內容。** 拿掉密碼的 `trim`，只去掉行尾的 `\r`、`\n`（`rpassword` 已處理）。密碼前後有空白時，stderr 印 1 行提示「密碼前後有空白，照原樣送出」。不印密碼。email 照舊 `trim`。
3. **補 header。** 每個請求加 `X-Request-ID`（UUID v4）與 `X-Request-Yp-Id`（SDK 預設值，寫成常數，註明來源）。
4. **端點 header 讀設定檔。** `parse_endpoints` 一併讀各端點的 `headers`，固定值（例如 `X-Disney-Identity-Operation`）加到請求。`{...}` 的範本值照現有的值替換。
5. **診斷輸出。** 環境變數 `OMNIPLAY_DISNEY_DEBUG=1` 時，每個請求在 stderr 印 1 行，只有下列內容：
   - 操作名稱、HTTP 狀態碼。
   - `errors[0].extensions.code`，與 `errors[0]` 與 `errors[0].extensions` 的欄位名稱。
   - 回應有沒有 `extensions.sdk.token`。有的時候印 `accessTokenType`（`Device` 或 `Account` 這類種類名稱），與「和目前的 token 是否相同」（是或否）。
   - 回應的 `x-request-id` header 是否存在。
   - 不印 email、密碼、token、grant、API 金鑰、`session` 的內容。

## 5. 驗收條件

1. `cargo test --release --locked` 全部通過。新增假回應的測試：
   - `check` 的回應帶新的 token 時，`login` 的 `Authorization` 用新的 token。
   - `registerDevice` 回 `grant.assertion` 時，送 1 次 `exchangeDeviceGrantForAccessToken`，之後的請求用它的 token。
   - 密碼 `" pw "`（前後有空白）送出的 `variables.input.password` 是 `" pw "`。
   - 每個請求有 `X-Request-ID`（每次不同）與 `X-Request-Yp-Id`。
   - `refreshToken` 的請求有 `X-Disney-Identity-Operation: refreshToken`。
   - `OMNIPLAY_DISNEY_DEBUG=1` 時，用假的 email、密碼、token、API 金鑰搜尋 stderr，0 筆結果。
2. 現有的 D1-LOGIN 測試照常通過（`login_with` 的密碼流程、驗證碼流程、0600 權限、輸出沒有秘密值）。
3. 真實帳號：lead 開 pane，使用者執行 `OMNIPLAY_DISNEY_DEBUG=1 omniplay login disney`。
   - 成功：結束碼 0，登入資料檔權限 0600。
   - 失敗：把診斷輸出（只有名稱與狀態）貼到 issue #156，triage 再查。

## 6. 說明

- 本報告只有公開 JS 的位置、欄位名稱與公開常數。沒有 API 金鑰、token、email 或密碼。
- 如果第 3.2 節的問題，使用者回答「有前後空白」或「有 Tab」，第 4 節第 2 項就是根因。這時第 1、3 項仍建議一起做，讓請求和網頁版一致。

## 7. 第 2 次調查（ad1fee5 實測之後）

### 7.1 實測結果的判讀

lead 用 ad1fee5 實測（issue #156，2026-12-15 04:48），診斷輸出如下：

- `registerDevice`、`exchangeDeviceGrantForAccessToken`、`check` 都是 200。
- `check` 的回應有新的 token，`login` 用的是這個新 token。
- `login` 回 `idp.error.identity.bad-credentials`。
- stderr 沒有「密碼前後有空白」的提示。所以密碼前後沒有空白，`trim` 不是原因。

`login` 的請求現在和網頁版相同：token、header、欄位都一樣。剩下的差異只有密碼字串本身。

### 7.2 token 的種類（lead 問題 2）

- `check` 回應的 token 沒有 `accessTokenType` 欄位，診斷輸出印成 `token_type=-`。
- 網頁版 `processToken`（位置 2320056）：`accessTokenType` 是 `Device` 時存成裝置 token，其他情況（含沒有這個欄位）存成登入的 token。之後的 `login` 用這個 token。
- omniplay 現在的做法相同。token 的種類不是原因。

### 7.3 驗證碼路徑（lead 問題 1）

- 網頁版的密碼畫面有「改用驗證碼」按鈕（`mydisney_enter_password_otp_btn`）。按下後狀態機進入 `OTP_LOGIN`，再到 `enterPasscode`，`reason:"Login"`（位置 617427、622235）。
- 網頁版送的操作與欄位：
  - `requestOtp`：`{input:{email, reason}}`（位置 3211200）。
  - `authenticateWithOtp`：`{input:{email, passcode}}`（位置 3181668）。
  - `loginWithActionGrant`：`{input:{actionGrant}}`（位置 1089340）。
- omniplay 的 `request_otp`、`login_otp` 用相同的操作與欄位。現在只有 `check` 的 `nextOperation` 是 `OTP` 時才走這條路。
- `check` 的 `operations` 有沒有 `OTP`：網頁版接受的 `operations` 有 `Login`、`OTP`、`Register`、`RegisterAccount`（位置 563839）。實際的值要看真實回應，診斷輸出目前沒有印。

### 7.4 終端機輸入和網頁版不同的地方

**輸入法（可能性最高）。** 這台電腦執行 fcitx5，預設輸入法是 rime（`pgrep fcitx5`，`~/.config/fcitx5/profile` 的 `DefaultIM=rime`）。

- Chrome 的密碼欄位會關閉輸入法。輸入法收到「密碼欄位」的提示後，按鍵直接送出英數字元。
- 終端機不知道程式關掉了回顯。輸入法照常作用。
- rime 在中文模式時，字母進入組字區，數字與空白鍵用來選字。所以送給程式的可能是中文字，或是少了數字的字串。
- 程式關掉了回顯，使用者看不到送出的內容。
- 使用者在網頁版與終端機按同樣的鍵，送出的字串可能不同。

**rpassword 7.5.5 會丟掉的輸入。** 讀法是 raw mode，逐字讀取（`src/lib.rs`）：

| 輸入 | 處理 |
|---|---|
| `ESC [ ... <終止字元>`、`ESC O ...` | 整段丟掉 |
| `ESC` 加其他 1 個字元（例如 Alt 加按鍵） | 2 個字元都丟掉 |
| Tab 與其他控制字元 | 丟掉 |
| 不是 UTF-8 的位元組 | 變成 U+FFFD |

- 終端機開了 kitty 鍵盤協定或 xterm `modifyOtherKeys` 時，有修飾鍵的按鍵會變成 `ESC [` 序列送出。例如某個程式開了這些模式，結束時沒有關掉。這些按鍵會整個消失。
- 網頁版沒有這些情況。

本機只查到輸入法正在執行。使用者的 pane 當時是什麼輸入模式，triage 不讀 pane 畫面，所以沒有確認。

### 7.5 建議

**立即可做（不改程式）：** lead 請使用者再試 1 次。

1. 開新的 pane。
2. 執行 `fcitx5-remote -c`，關閉輸入法。
3. 在同一個 pane 執行 `OMNIPLAY_DISNEY_DEBUG=1 omniplay login disney`。
4. 用打字輸入密碼，不要貼上。

成功的話，根因是輸入法。

**程式修正（Scope：`src/disney_auth.rs`）：**

1. ~~讓使用者選擇登入方式~~：撤回。使用者要求只用密碼登入（lead，issue #156，2026-12-15 04:50）。
2. **診斷輸出加 `operations`。** `check` 那一行加 `operations=<名稱,...>`。值是服務定義的操作名稱，不是帳號資料。
3. **密碼提示加 1 行：**「輸入密碼前，請先關閉輸入法（切到英文）。」
4. **有按鍵會丟掉時停止，不送出。** 改寫隱藏輸入的讀取方式：遇到 `ESC` 序列或控制字元（Enter、Backspace、Ctrl-C、Ctrl-U 以外）時，停止登入。顯示「輸入中有特殊按鍵，已停止，沒有送出。關閉輸入法後，用打字重新輸入。」不印按鍵內容。這一項是否也算「從密碼算出的值」，由 lead 決定。

驗收（加在第 5 節之後）：

1. 診斷輸出的 `check` 行有 `operations=Login,OTP`，用假值搜尋 stderr 0 筆。
2. 實作第 4 項時：假輸入含 `ESC [ 9 7 ; 2 u` 時，結束碼不是 0，沒有送 `login`。
3. 真實帳號：照上面「立即可做」的步驟試 1 次。

### 7.6 協定的再比對（lead，2026-12-15 04:50 的要求）

只看密碼登入。比對 `check` 之後的 token、`login` 的內容與 header：

| 項目 | 網頁版 | omniplay（ad1fee5） | 結果 |
|---|---|---|---|
| `login` 用的 token | `check` 回應的 token（7.2） | 相同 | 相同 |
| `login` 的欄位 | `{input:{email,password}}` | 相同 | 相同 |
| `X-BAMSDK-Platform` | `"javascript/" + deviceProfile + "/" + applicationRuntime`（位置 2968623），即 `javascript/linux/chrome` | `PLATFORM`（第 38 行），相同 | 相同 |
| `X-BAMSDK-Version` | `36.0.8` | 相同 | 相同 |
| `X-Request-ID`、`X-Request-Yp-Id` | 有 | 有（ad1fee5） | 相同 |
| cookie | orchestration 的請求沒有 `credentials:"include"`，不送 cookie。只有付款、廣告、播放權利的請求才送（位置 1953004、2180256、2183259） | 不送 | 相同 |
| 位置 header | 使用者允許分享位置時才加 | 不送 | 和沒有分享位置的網頁版相同 |
| 傳輸層 | Chrome 的 TLS 與 HTTP/2 | `ureq`（rustls，HTTP/1.1） | **不同** |

結論：

- 應用層（GraphQL、header、token）已經沒有差異。
- 剩下的協定差異只有傳輸層。有些服務會依 TLS 指紋評估風險，再用一般的「帳密錯誤」回應可疑的登入。公開 JS 看不到伺服器端的判斷，所以這一點無法證實，也無法排除。
- 讓 TLS 指紋看起來像 Chrome，涉及「不偽造身分」的界線（AGENTS.md，lead 決定 56）。要不要做由 lead 決定，triage 不建議當成下一步。

建議的順序：

1. 不改程式：關閉輸入法後再試 1 次（7.5「立即可做」）。這只用密碼，符合使用者的要求。
2. 還是失敗：做 7.5 的程式修正第 2～4 項。第 4 項可以確認按鍵有沒有丟掉。
3. 第 2 步確認輸入正確，但仍然失敗：剩下傳輸層。交 lead 決定。

## 8. 從瀏覽器帶入登入（lead 決定 78）

只讀公開 JS（`_app-137c0fb56109bf70.js`）與 SDK 設定檔。沒有用帳號，沒有讀使用者瀏覽器的資料。位置是位元組位置。

### 8.1 token 存在哪裡

- 儲存位置：`localStorage`，來源 `https://www.disneyplus.com`。不是 IndexedDB。
  - SDK 的 `Storage`（位置 1915126）在有 `localStorage` 時用它，否則只放記憶體。
  - 值是 `JSON.stringify` 的結果（位置 1914411），沒有壓縮或加密。`useStorageCompression` 在這個類別沒有作用，登入頁也沒有設定它。
- 鍵名規則：`__bam_sdk_access--<clientId>_<environment>`。
  - 字首 `__bam_sdk_access--`（位置 2461604）。
  - 字尾 `<clientId>_<environment>`（位置 2935378）。
  - 2 個值都在登入頁的 `"sdk":{...}`。現在是 `disney-svod-3d9324fc` 與 `prod`，所以鍵名是 `__bam_sdk_access--disney-svod-3d9324fc_prod`。
  - 網頁版自己的記錄程式也用同一個規則讀這個鍵（位置 530332）。
- 值的格式如下。來源：`SDK.Token.Access`（位置 2593808）、`AccessContext`（位置 2512736），寫入的程式在位置 1870592 與 2610438。

```
{
  "context": {
    "token": "<access token>",
    "tokenType": "...",
    "refreshToken": "<refresh token>",
    "expiresIn": <秒>,
    "accessTokenType": "Account 或 Device",
    "region": "...",
    "issuedAt": <毫秒>,
    "tokenData": { "refresh_token": "<refresh token>" }
  },
  "contextState": { "modes": [] }
}
```

- refresh token 的欄位：`context.refreshToken`。有些寫入路徑還會多寫 `context.tokenData.refresh_token`，值相同。讀取時先取 `context.refreshToken`，沒有再取 `context.tokenData.refresh_token`。
- `context.accessTokenType` 是 `Device` 時，瀏覽器還沒有登入，這時的 refresh token 是匿名裝置的。
- 同一個來源還有其他鍵，都不需要：
  - `__bam_sdk_device_grant--...`：裝置的 grant。
  - `__bam_sdk_session_info--...`、`__bam_sdk_feature_flags--...`。
- account delegation refresh token（ADRT）只放在記憶體（位置 2598613 的 `Saving account delegation refresh token to memory Storage`）。DevTools 的 Application 分頁看不到。

### 8.2 有效期限與換新規則

公開 JS 能確定的部分：

- SDK 設定檔 `services.token.extras.refreshThreshold = 0.9`。網頁版在 access token 用掉 90% 的期限時換新（`getRefreshAt`，位置 2512736）。
- 每次換新的回應都有新的 refresh token。網頁版用新值覆寫 `localStorage`（`processToken` 在位置 2320056，`saveToken` 在位置 2610438）。
- `autoRefreshRetryPolicy`：最多重試 20 次，間隔 2 秒起，每次乘 1.5，最長 120 秒。

公開 JS 不能確定的部分（伺服器端的規則）：

- refresh token 本身的期限。回應沒有期限欄位，D1-LOGIN 時已經是這樣（research.md 1.2 節）。
- 換新後，舊的 refresh token 是否失效。

影響：

- 帶入後，omniplay 與瀏覽器用同一個裝置的登入狀態。
- 如果服務規定 refresh token 只能用 1 次，就會互相登出：任一方換新後，另一方手上的舊值失效。網頁版大約每 `expiresIn × 0.9` 秒換新 1 次。
- 避開的方法：在 Chrome 的無痕視窗登入，複製值，再直接關閉視窗，不按登出。無痕視窗關閉後，`localStorage` 會刪除，瀏覽器不會再換新。不按登出是因為登出可能讓整個登入狀態失效，omniplay 帶入的值也會跟著失效。這一點無法從 JS 確認。

### 8.3 網頁版的 `refreshToken` 和 omniplay 的差異

| 項目 | 網頁版 | omniplay（`Api::refresh`，第 577 行） |
|---|---|---|
| 端點 | 設定檔 `refreshToken.href`（`/graph/v1/device/graphql`） | 相同 |
| `Authorization` | `Bearer {apiKey}` | 相同 |
| 固定 header | `X-Disney-Identity-Operation: refreshToken`，與 `X-BAMSDK-Platform-Id` | 相同（ad1fee5 起讀設定檔） |
| GraphQL | `mutation refreshToken($input:RefreshTokenInput!){refreshToken(refreshToken:$input){activeSession{sessionId}}}` | `Q_REFRESH`，相同 |
| 變數 | `{input:{refreshToken}}` | 相同 |
| `X-BAMTech-Generate-ADRT` | 目前的 token 不是 `Device` 時，值是 `"true"`（位置 2315899）。用途是要服務多發 1 個 ADRT | 沒有 |
| cookie | 不送 | 不送 |
| 新 token 的位置 | `extensions.sdk.token` | 相同 |

- 會影響帶入的差異只有 `X-BAMTech-Generate-ADRT`。它只決定回應有沒有 ADRT，從 JS 看不出它會影響換新本身。
- 這個值在 JS 中透過 `requestTokenReplacements` 傳入。它是不是真的變成 header，從 JS 看不出來。不建議加。
- 建議加 1 個檢查：換新成功後，回應 token 的 `accessTokenType` 要是 `Account`。是 `Device` 時，判定「瀏覽器還沒有登入」，不存檔，結束碼不是 0。

### 8.4 給 `docs/usage.md` 的步驟（草稿）

建議用 Console 的 `copy()`。值直接進剪貼簿，不會顯示在畫面上。

1. 在 Chrome 開 1 個無痕視窗（Ctrl+Shift+N）。
2. 開 `https://www.disneyplus.com`，登入，進到選擇設定檔或首頁的畫面。
3. 按 F12，開 DevTools。
4. 切到 Console 分頁。
5. 輸入下面這行，按 Enter：

   ```
   copy(JSON.parse(localStorage.getItem("__bam_sdk_access--disney-svod-3d9324fc_prod")).context.refreshToken)
   ```

   - 畫面顯示 `undefined` 是正常的。值已經在剪貼簿。
   - 顯示錯誤 `Cannot read properties of null`：這個鍵不存在。照「另一個方法」的第 3 步查鍵名，把指令中的鍵名換掉。
6. 在終端機執行 `omniplay login disney --from-browser`，在提示後貼上，按 Enter。
7. 看到 `OK: logged in` 後，直接關閉無痕視窗。不要按登出。

另一個方法（Application 分頁）：

1. 照上面第 1～3 步。
2. 切到 Application 分頁。
3. 在左邊展開 Storage > Local storage，點 `https://www.disneyplus.com`。找開頭是 `__bam_sdk_access--` 的鍵。
4. 點這個鍵。下方會顯示 JSON 的樹狀結構。
5. 展開 `context`，在 `refreshToken` 的值上按右鍵，選 Copy value。

注意：

- 只複製 `refreshToken`。不要複製 `token`（access token）或整個值。
- 截圖或回報問題時，不要包含這些值。
- Console 第 1 次貼上指令時，Chrome 可能要你先輸入 `allow pasting`。這是 Chrome 的保護機制，照畫面的說明做。

### 8.5 給實作的建議（D1-LOGIN-BROWSER）

1. 輸入的值去掉前後的空白與引號（`"`）。從 Application 分頁複製時，可能帶引號。
2. 輸入的值以 `{` 開頭時，不接受，提示「只貼 refreshToken 的值」。REQ-DSN-032 只接受 refresh token。
3. 換新用現有的 `Api::refresh`。成功後檢查 `accessTokenType` 是 `Account`（8.3）。
4. 隱藏輸入用 DEF-DSN-LOGIN2 的讀取函式。token 只有 ASCII，那個函式的規則適用。
5. 鍵名的規則（`__bam_sdk_access--<clientId>_<environment>`）寫在 `docs/usage.md`。client id 改變時，使用者照 Application 分頁的方法也找得到。

### 8.6 另一個做法（不在決定 78 範圍內，供參考）

- SDK 有 `exchangeAccountDelegationRefreshToken`（位置 1908853），輸入是 `{accountDelegationRefreshToken, deviceRefreshToken}`。
- 用瀏覽器的 ADRT 加 omniplay 自己裝置的 refresh token，可以取得 omniplay 自己的登入狀態。瀏覽器的登入狀態不受影響，不會互相登出。
- 缺點：ADRT 只在記憶體。使用者要從 Network 分頁的 `refreshToken` 回應中找 `extensions.sdk.accountDelegationRefreshToken.token`，步驟比較難。
- 8.2 的互相登出如果在實測中發生，再考慮這個做法。

### 8.7 找不到 `refreshToken` 的原因（issue #166，2026-12-15）

使用者照 8.4 的步驟找不到 `refreshToken`。這一節只依公開 JS 判斷。來源：

- 登入頁 `/identity/login`：commerce 的 Next.js 程式，build `99e42011`，`_app-137c0fb56109bf70.js`。和 8.1 查的版本相同。
- 登入後的首頁 `/home`：另一個程式（`bap`，`ac4ae4da_bap`）。檔案是 `clientEntry-DqQ-OCm_.js`、`js-client-sdk-WPf8JOpi.js`、`identity-7y327hxR.js`。

#### 8.7.1 登入後換了一套 token

1. 登入頁的 SDK 照 8.1 把 token 寫進 `__bam_sdk_access--disney-svod-3d9324fc_prod`。
2. 登入後瀏覽器到 `/home`。首頁先初始化 identity web SDK（client id `DTCI-DISNEYPLUS.WEB`），再把它設成 BAM SDK 的外部 token 來源（`setExternalProvider`）。
3. identity SDK 判定舊的 BAM token 是「legacy」（access token 是 5 段的 JWE，或沒有 `iss`）。它用舊的 refresh token 換新（`performLegacyRefreshToken`）。
4. 換新的請求：`POST https://login.disney.com/token`，form 內容 `grant_type=refresh_token`、`client_id=DTCI-DISNEYPLUS.WEB`、`refresh_token`。header 有 `Authorization: Bearer <目前的 access token>`、`X-Disney-Identity-Operation: refreshToken`。有裝置資料時另加 `X-Disney-Identity-Device-Token` 與 `Device-ID`。
5. 新的 token 存進新的位置（8.7.2）。之後的換新都走第 4 步的請求，不走 BAM 的 `refreshToken` GraphQL。
6. 換新失敗時，identity SDK 清掉登入狀態並登出（`legacy_migration_failed_logout`）。

JS 沒有明確刪除 `__bam_sdk_access--` 鍵的程式。這個鍵可能留著舊值。舊的 refresh token 在第 3 步已經用過，換新後可能失效。

#### 8.7.2 新的存放位置

| 位置 | 鍵名 | 內容 |
|---|---|---|
| localStorage | `DTCI-DISNEYPLUS.WEB-PROD.token` | JSON，欄位是 snake_case：`access_token`、`refresh_token`、`expires_in`、`refresh_expires_in`、`access_token_type`、`region`、`scope`、`token_type`、`id_token` |
| cookie（網域 `.disneyplus.com`，Secure，SameSite=Lax，JS 可讀） | `DTCI-DISNEYPLUS.WEB-PROD.token` | 和上一列相同的 JSON |
| localStorage（oidc-client-ts 的 user store） | `oidc.user:https://login.disney.com:DTCI-DISNEYPLUS.WEB` | JSON，含 `access_token`、`refresh_token` |

- 鍵名規則：`<identity client id>-<環境>.token`。環境 `prod` 對應 `PROD`。
- 同一個字首還有 `.at`（access token）、`.rt`（recovery token）、`.lrt`（上次換新時間）等鍵。
- identity SDK 與 BAM SDK 不把 token 存進 sessionStorage 或 IndexedDB。oidc-client-ts 預設用 sessionStorage，首頁改設成 localStorage。
- `access_token_type` 的值仍是 `Account` 或 `Device`。
- `refresh_expires_in` 是 refresh token 的有效秒數。8.2 不知道的有效期限，可以從這個欄位得到。

#### 8.7.3 lead 的方法 A 能不能找到

能。方法 A 搜尋 localStorage 每個 JSON 值的 `refreshToken` 與 `refresh_token`。`DTCI-DISNEYPLUS.WEB-PROD.token` 的最上層有 `refresh_token`，`oidc.user:...` 也有。

風險：localStorage 的鍵順序不固定。`__bam_sdk_access--` 如果還在，方法 A 可能先複製到這個舊值。建議改用指定鍵名的指令：

```
copy(JSON.parse(localStorage.getItem("DTCI-DISNEYPLUS.WEB-PROD.token")).refresh_token)
```

#### 8.7.4 對 D1-LOGIN-BROWSER 的影響

1. 新的 refresh token 由 `login.disney.com` 發出。網頁版只把它送到 `https://login.disney.com/token`。
2. omniplay 的 `Api::refresh` 送 BAM 的 `refreshToken` GraphQL。BAM 是否接受新的 refresh token，JS 看不出來。網頁版的 BAM SDK 把換新交給 identity SDK，不自己送。
3. 網頁版把新的 access token 直接放進 BAM 請求的 `Authorization`。所以登入後的 BAM API（含播放）接受新的 access token。
4. 網頁版的換新要同時送 refresh token 與目前的 access token。access token 過期後 `/token` 是否還接受，JS 看不出來。網頁版在 access token 到期前 60 秒內換新。

建議順序（交 lead 決定）：

1. 用 8.7.3 的指令取得新的 refresh token，實測現有的 `--from-browser` 1 次。成功就只改文件（`docs/usage.md` 2.1 的鍵名與欄位名）。
2. 回 BAM 的錯誤碼時，`--from-browser` 改走第 8.7.1 第 4 步的請求：
   - 輸入改成整個 `DTCI-DISNEYPLUS.WEB-PROD.token` 的 JSON 值（要 access token 與 refresh token）。這和決定 78 的「只帶入 refresh token」、`{` 開頭拒絕的規則衝突，要 lead 改決定。
   - 存檔的格式要記下 token 的來源。之後的換新也走 `login.disney.com/token`。
   - 新的請求對象是 `login.disney.com`，屬於網頁用戶端的公開協定（決定 56 的範圍內）。User-Agent 照舊。
3. 用新做法前，先實測 1 次 `/token` 是否要求 `X-Disney-Identity-Device-Token`。這要真實帳號，由 lead 安排。
