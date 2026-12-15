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
