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
