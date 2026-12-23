# qa 觀察：NF-OBS-PROFSW（網頁版切換設定檔的請求）

- **日期：** 2026-12-23 23:26～23:27
- **租約：** Netflix，NF-OBS-PROFSW。23:27 歸還。
- **方式：** 用 9336 的無頭 Chrome，CDP。動作只有 `Page.navigate`、在設定檔選擇畫面點設定檔、1 次 `fetch`。沒有播放。結束時頁面轉到 about:blank。
- **記錄的範圍：** 方法、主機、路徑、查詢參數的名稱、本文的鍵名、`operationName`、狀態碼、Set-Cookie 的有無。沒有記 cookie、token、authURL、設定檔 id 的值。

## 結論

網頁版切換設定檔的請求改了路徑，方法與參數沒有改。

| 項目 | 網頁版（23:26 觀察） | omniplay（`src/catalog.rs` `switch_request`，docs/catalog/api.md 2.8.2） |
|---|---|---|
| 方法 | GET | GET |
| 主機 | `www.netflix.com` | `www.netflix.com` |
| 路徑 | `/nq/website/memberapi/release/profiles/switch` | `/api/shakti/mre/profiles/switch` |
| 查詢參數 | `switchProfileGuid`、`_`、`authURL` | `switchProfileGuid`、`_`、`authURL` |
| 本文 | 沒有 | 沒有 |
| 狀態碼 | 200 | 404（使用者的 log 與下面第 4 項） |
| 回應的 Set-Cookie | 有 2 個，是登入狀態的 2 個 cookie（只看名稱） | — |
| GraphQL | 不是 GraphQL，沒有 `operationName` 與 `persistedQuery` | — |

- 舊的路徑已經不存在。在網頁的頁面中，對 `/api/shakti/mre/profiles/switch` 送 1 次 GET，狀態碼 404。這個請求用網頁自己的登入狀態，參數格式和 omniplay 相同，`switchProfileGuid` 是目前的設定檔。
- [不確定] 只改路徑，omniplay 就能切換。header 的名稱這次沒有記。回應本文也沒有讀，不知道還有沒有 `status: success`。

## 各項

1. 開 `/browse`：直接出現首頁，7 排，沒有登入頁，也沒有選擇畫面。這個 Chrome 的登入仍然有效。
2. 選擇畫面：用 `Page.navigate` 開 `/ProfilesGate`。網址變成 `/browse`，畫面是設定檔選擇畫面。畫面有 5 個設定檔按鈕（`BUTTON`，`data-uia` 是 `profile-selector+…`，沒有 href）。
3. 點第 1 個設定檔，再開選擇畫面，點第 2 個設定檔（omniplay 用的設定檔）。最後停在第 2 個設定檔。2 次都沒有 PIN 輸入框。每次點選後：
   - 先送 1 次 `GET /nq/website/memberapi/release/profiles/switch`，狀態碼 200。
   - 約 0.2 秒後，`/browse` 文件重新載入，同時又記到 1 次同一個切換請求，狀態碼 200。[不確定] 這第 2 次是頁面重送，還是 CDP 記到 2 次。
   - 接著是首頁的請求（`CLCSInterstitialLolomo`、`MiniModalQuery`、`DetailModal` 等 GraphQL）。
   - `/browse` 文件的回應有 `profilesNewSession` 這個 cookie。
4. 舊的路徑：上面的 GET，404，回應沒有 content-type。
5. `reactContext`：`/browse` 與選擇畫面都有 `authURL` 這個鍵（`models.userInfo.data.authURL` 有值）。`userInfo.data.guid` 也有值。選擇畫面的網址是 `/browse`。

## 其他

- 首頁載入後，網頁版送出 `/msl/playapi/cadmium/licensedmanifest/1` 與 `pbo_tokens` 的請求，這是首頁的預覽影片。這次沒有點海報，也沒有開 `/watch`。結束時轉到 about:blank，租約已歸還。
- 下一步給 lead：把 `PROFILE_SWITCH_URL` 改成新的路徑。改了之後，用 1 次租約，以 `omniplay-dev` 確認切換到 #2 成功。docs/catalog/api.md 2.8.2 也要更新。PIN 的 `/api/shakti/mre/profileLock`（2.8.4）可能也搬了路徑 [不確定]，這次沒有觀察。

## NF-OBS-PROFSW2：新切換端點的回應（2026-12-24 00:15）

租約 NF-OBS-PROFSW2，00:15 歸還。9336 開 `/ProfilesGate`，切到第 1 個設定檔，再切回第 2 個。2 次都沒有 PIN，沒有播放，最後轉到 about:blank。

### 1. 回應

| 項目 | 結果 |
|---|---|
| 請求 | `GET /nq/website/memberapi/release/profiles/switch`，參數 `switchProfileGuid`、`_`、`authURL`。每次點選記到 2 次，都是 200 |
| Content-Type | `application/json` |
| 本文 | `{"isKids": false, "showOnRamp": false}`。只有這 2 個布林欄位，**沒有 `status`** |
| Set-Cookie | 2 個 cookie：登入狀態的 `NetflixId` 與 `SecureNetflixId`。屬性有 `Domain`、`Expires`、`Path`、`HttpOnly`、`Secure`、`SameSite` |
| 請求的 header 名稱 | 有 `x-netflix.request.client.user.guid`、`x-netflix.nq.stack`、`X-Netflix.esn`、`X-Netflix.esnPrefix`、`X-Netflix.clientType`、`X-Netflix.uiVersion`、`x-netflix.client.request.name`、`x-netflix.request.id`、`x-netflix.request.attempt`、`x-netflix.request.client.context` 等 |

本文只讀到第 1 次請求的。其他 3 次在頁面重新載入後讀不到。

### 2. 切換前後的 cookie（只比名稱與值有沒有變）

切回第 2 個設定檔時，比較切換前的最後 1 個請求（GraphQL）與切換後的第 1 個請求（`/browse` 文件）：

- 值改變：`NetflixId`、`SecureNetflixId`、`OptanonConsent`。
- 新增：`profilesNewSession`（`/browse` 文件的回應設的）。
- 其他 6 個 cookie 的值相同。
- 切到第 1 個設定檔的那次比較沒有取到切換前的請求，沒有結果。

### 3. 網頁收到回應後做的事

- 點選後約 0.2 秒，頁面重新載入 `/browse`，網址是 `/browse`。
- [推論] 網頁不看本文判定成功。切換靠 Set-Cookie 換掉的 `NetflixId` 與 `SecureNetflixId`，下一個 `/browse` 就是新的設定檔。

### 4. 和 omniplay 比較（讀 `ccebc4ae` 的程式）

- `switch_request` 在 200 之後要求本文有 `status: "success"`，否則回 `the service refused the profile`。新的本文沒有 `status`，所以一定失敗。這就是 DEF-NF-PROFSW-PATH 重做時的錯誤。
- omniplay 不保存 Set-Cookie。`src/` 沒有讀 `Set-Cookie` 的程式。`Cookie` header 每次都用啟動時讀到的 `self.cookies`。
- `switch_profile` 在切換請求之後重讀 `/browse`，確認 `profile_guid` 是新的設定檔，否則回 `the session kept another profile`。

[推論] omniplay 要改 2 件事才會成功：

1. 判定：HTTP 200，而且本文是 JSON 物件，就算成功。可以把有 `isKids` 這個鍵當作條件。舊的 `status: "success"` 可以保留為另一種成功。
2. cookie：讀切換回應的 Set-Cookie，用新的 `NetflixId`、`SecureNetflixId` 換掉記憶體中的值，之後的請求（重讀 `/browse` 等）都用新的值。要不要寫回登入資料的檔案由 lead 決定。不寫回時，下次啟動又是舊的 session，要再切換 1 次。

只做第 1 件時，重讀 `/browse` 可能仍然是舊的設定檔，會變成 `the session kept another profile`。
