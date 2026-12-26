# qa：APPLETV-OBS7（`uts/v3/movies` 的請求與回應）

- 日期：2026-12-28
- 來源：#1058（APPLETV-PLAY）第 1 次播放失敗，lead `lead-obs7-ask.md`。
- 環境：lead 開的 9339（已登入，無頭，`--mute-audio`）。網址區域是 `/tw`。不播放，沒有租約。
- 片子：電影「禁谷」`umc.cmc.26o403koqo2klixc0jtqy6tmc`（#1058 第 1 次播放用的片）。
- 記錄的範圍：
  - header 與查詢參數只記名稱。
  - `ctx_agid` 只記位置、長度與字元的形式，不記值。
  - 回應只記 `playables` 的數量、id 的開頭、有沒有 `assets.hlsUrl`。
  - 沒有記 cookie、token 的值。沒有截圖。

## 1. 過程

| 次 | 做了什麼 | `uts/v3/movies` 請求 |
|---|---|---|
| A | 整頁載入 Apple TV+ 頻道頁（`/tw/channel/tvs.sbd.4000`），用滑鼠點這部電影的連結（頁內換頁） | 1 次，`GET`，200 |
| B | 整頁載入電影頁的網址（`/tw/movie/<名稱>/umc.cmc.<id>`，沒有查詢參數） | 沒有 |

- 第 1 次執行時，滑鼠點的位置不在連結上，頁面沒有換頁。第 2 次先確認點的位置在連結內（`elementFromPoint`），才換到電影頁。
- 來源：CDP 的 `Network.requestWillBeSent` 與 `Network.requestWillBeSentExtraInfo`。ExtraInfo 是實際送出的 header。

## 2. 結果（第 1 點）

### 2.1 請求

| 項目 | 結果 |
|---|---|
| 網址 | `GET https://tv.apple.com/api/uts/v3/movies/umc.cmc.<id>`，頁面的腳本用 `fetch` 送出 |
| 查詢參數的名稱 | `caller`、`ctx_agid`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v` |
| 狀態碼 | 200 |

實際送出的 header 名稱（15 個，照字母排）：

`accept`、`accept-encoding`、`accept-language`、`authorization`、`cookie`、`media-user-token`、`priority`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`、`sec-fetch-dest`、`sec-fetch-mode`、`sec-fetch-site`、`user-agent`

- 有 `authorization`。
- 有 `media-user-token`。
- 有 `cookie`。
- 頁面的腳本自己設的有 7 個：`authorization`、`media-user-token`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`、`user-agent`。其他由瀏覽器加上。
- 這是同網域的請求，沒有 `origin`。`me/account`（OBS6）是跨網域，有 `origin`，沒有 `cookie`。

### 2.2 回應

- `data.playables` 有 1 個。
- id 的開頭是 `tvs.sbd.4000`。
- 有 `assets.hlsUrl`。

### 2.3 和 #1058 的程式比較

| 項目 | 網頁版（A） | #1058 的程式（`e480e0ba`） |
|---|---|---|
| `authorization` | 有 | 沒有（`src/appletv_play.rs:451-460` 去掉） |
| `media-user-token` | 有 | 沒有（同上） |
| `cookie` | 有 | 有 |
| `ctx_agid` | 有 | 沒有 |
| 回應的 `hlsUrl` | 有 | 沒有（「這部影片沒有可以播放的內容」） |

- 程式和網頁版差 2 個 header 與 1 個參數。這次的觀察分不出是哪 1 個讓回應沒有 `hlsUrl`。要分出來，需要另送請求，這次的範圍不送。

## 3. `ctx_agid` 的來源（第 2 點）

- 值的形式：長度 8，數字 6 個、小寫字母 1 個、數字 1 個（`999999a9`）。
- 出現的位置：
  1. 頻道頁的 HTML（A 的 Document）：在文字中 `ctx_agid` 這個鍵的後面。
  2. 點連結後的電影頁網址：頁面網址帶著這個值。**[推論]** 頻道頁的電影連結帶 `?ctx_agid=<值>`。點連結後，它成為電影頁網址的參數。網頁版再把它放進 `uts/v3/movies` 的請求。
- 其他回應（腳本、`fetch`）沒有這個值。
- qa 讀連結時（#1058 的網址）去掉了查詢參數，所以 #1058 用的網址沒有 `ctx_agid`。

## 4. 電影頁整頁載入（第 3 點）

- 直接開電影頁的網址（B），網頁版沒有送 `uts/v3/movies`。
- 這時 HTML 裡有 `playables`、有 `hlsUrl`、有這部片的 id。
- HTML 有 `agid` 的字樣。它是 `ctx_agid` 還是別的鍵，這次沒有分。
- 頁面沒有 `type="application/json"` 或有 `id` 的 `script`。資料在哪個標籤裡，這次沒有找。
- B 的請求只帶 cookie，沒有 `authorization` 與 `media-user-token`，沒有 `ctx_agid`，HTML 仍有 `hlsUrl`。

## 5. 歸還

- 03:31 通知 lead「歸還 9339」。最後把分頁換到 `about:blank`。
