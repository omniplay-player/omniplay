# qa：APPLETV-OBS3（`/tw` 網址播 1 次 30 s）

- 日期：2026-12-27
- 來源：lead 交接單 `lead-appletv-feasible.md` 第 3 節第 1 點（決定 254 補充 3）。
- 環境：lead 開的 9339（`appletv-test` 設定檔，已登入，無頭，`--mute-audio`）。租約 `--service appletv`。
- 記錄的範圍：只記名稱、數字、有或沒有。沒有截圖。沒有記 cookie、token、請求與回應的內容。

## 1. 2 次各做了什麼

| 次 | 租約 | 做了什麼 | 結果 |
|---|---|---|---|
| 第 1 次 | 領到，做完已歸還 | 開 `https://tv.apple.com/tw`，找這部劇的連結。首頁沒有這個連結，腳本按了首頁第 1 個「播放」按鈕，播 34 s 後停止 | 播的是首頁主打的訂閱內容，不是指定的那 1 集。結果見第 2 節 |
| 第 2 次 | 領到，做完已歸還 | 等租約間隔 310 s 後，要從 `/tw` 的搜尋頁開這部劇 | 沒有做成。9339 已在第 1 次歸還後關閉，連線被拒（`ECONNREFUSED`）。沒有開頁，沒有播放 |

- 第 1 次結束後，qa 沒有通知 lead「歸還 9339」。lead 在租約歸還後關了 9339。
- 第 2 次沒有瀏覽器，所以租約期間沒有播放。

## 2. 第 1 次的結果

### 2.1 license

- `fpsRequest` 有 2 個，2 個 key 的回應都是 HTTP 200，`streaming-keys[0].status=0`。
- 回應的欄位：`license`（字串，約 1064～1068 字元）、`encrypted-license=false`、`renew-after`（10577、10641）、`is-low-value=false`。
- 請求的 `key-system` 是 18 個字元的字串。
- EME：`setServerCertificate` 1 次、`createSession` 2 次、`generateRequest`（`cenc`）2 次、`license-request` 訊息 2 次、`update` 2 次、`keystatuseschange` 4 次。離開播放器後有 `close()` 2 次、`closed` 2 次。
- 停止後約 20 s 有第 3 個 `fpsRequest`。回應 144 bytes，不是 JSON。這是不是釋放，沒有確認。

### 2.2 區域

- 播放清單的請求（`play-edge.itunes.apple.com`）：`cc=TW`，16 個請求都相同。
- `tv.apple.com/api/uts/v3` 的請求：`sf=143470`。OBS2 是 `sf=143441`（US）。

### 2.3 解析度

- 影片的實際大小：開始時 864×486，之後是 862×360。
- 主清單（`hls/subscription/playlist.m3u8`）列出 11 種解析度，最大是 3840×2160。這是清單上的值，不是實際拿到的值。
- 播放到 34.1 s，823 格，丟幀 0。

## 3. 判定

- `/tw` 的網址拿得到 license（`status=0`），符合「原因是區域」的推論。
- 這次播的內容和 OBS2 不同。同 1 集還沒有在 `/tw` 播過。要再試時，qa 先通知 lead 開 9339。
