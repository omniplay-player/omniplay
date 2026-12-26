# qa：APPLETV-OBS6（`me/account` 的 header 與 `meta`）

- 日期：2026-12-28
- 來源：lead 對 PR #1042（APPLETV-LOGIN）的回覆第 2 項。
- 環境：lead 開的 9339（已登入，無頭，`--mute-audio`）。網址區域是 `/tw`。不播放，沒有租約。
- 記錄的範圍：
  - header 只記名稱。
  - 查詢參數只記名稱，`meta` 例外記值（lead 同意）。
  - 另記狀態碼、方法、主機與路徑。
  - 沒有記 cookie、token、header 的值。沒有截圖。

## 1. 過程

| 次 | 做了什麼 | `me/account` 請求 |
|---|---|---|
| 1 | 頁面原本不在 tv.apple.com。用 `Page.navigate` 開 `https://tv.apple.com/tw`（整頁載入） | `OPTIONS` 1 次（預檢）、`GET` 1 次 |
| 2 | 在首頁用 `Page.reload` 重新整理 1 次 | `GET` 1 次，沒有預檢（預檢有快取） |

- 來源：CDP 的 `Network.requestWillBeSent` 與 `Network.requestWillBeSentExtraInfo`。ExtraInfo 是實際送出的 header。
- 2 次的 `GET` 的 header 名稱、參數與狀態碼相同。

## 2. 結果

### 2.1 請求

| 項目 | 值 |
|---|---|
| 方法、主機、路徑 | `GET https://amp-api.music.apple.com/v1/me/account` |
| 查詢參數的名稱 | 只有 `meta` |
| `meta` 的值 | `subscription` |
| 狀態碼 | 200，`application/json`，HTTP/3 |
| 發出者 | 頁面的腳本（`fetch`），跨網域（`sec-fetch-site` 有送） |

### 2.2 實際送出的 header 名稱（ExtraInfo，15 個，照字母排）

`accept`、`accept-encoding`、`accept-language`、`authorization`、`media-user-token`、`origin`、`priority`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`、`sec-fetch-dest`、`sec-fetch-mode`、`sec-fetch-site`、`user-agent`

- 有 `Origin`。
- 有 `referer`。
- `sec-ch-ua*` 有 3 個：`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`。
- 沒有 `cookie`。這個請求不帶 cookie，登入狀態只在 `authorization` 與 `media-user-token`。

### 2.3 頁面的腳本自己設的 header

`requestWillBeSent` 的 header 有 7 個：`authorization`、`media-user-token`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`、`user-agent`。其他 8 個由瀏覽器加上（`accept*`、`origin`、`priority`、`sec-fetch-*`）。

### 2.4 預檢（第 1 次才有）

- `OPTIONS` 同一個網址，狀態碼 204。
- header 名稱：`accept`、`accept-encoding`、`accept-language`、`access-control-request-headers`、`access-control-request-method`、`origin`、`priority`、`referer`、`sec-fetch-dest`、`sec-fetch-mode`、`sec-fetch-site`、`user-agent`。
- 預檢是瀏覽器的跨網域檢查。程式直接送 `GET` 時不需要。

## 3. 歸還

- 02:02 通知 lead「歸還 9339」。
