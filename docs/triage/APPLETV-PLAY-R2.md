# APPLETV-PLAY Redo 2（#1036）：key 不在 license 中、電影頁 `playables=0`

triage，2026-12-27。來源：pm 在 #1036 的留言、`docs/qa/APPLETV-PLAY.md` 第 2 次驗收、lead `lead-atv-key-diag.md`（DEF-ATV-KEY-DIAG）。

## 1. 範圍與限制

- 只讀程式、qa 的報告與 qa 的完整 log（main `68adaa19`，112 行）。log 用 `rg -v 'eyJ|Bearer|hmac=|psid=|aid=|did='` 過濾。
- 不播放，沒有租約，不送 Apple TV 的請求，不讀登入資料。
- 本文補充 lead 的 H1～H3，不重複 lead 已寫的部分。

## 2. 「license 只送 1 次」不成立

- `try_start`（`src/appletv_play.rs` 823 行）對每把 key 開 1 個 session，送 1 個 `start`。
- `license requested` 只在第 1 個 `start` 前印 1 次。這是 #1062 的設計，測試 `license_and_release` 也照這樣比對。
- log 有 `session opened n=1` 與 `n=2`，之後才是 `license 1599 bytes`。1599 bytes 是 2 份 license 的合計。
- 任何 1 個 `start` 的 `status` 不是 0，程式都會停止並印 `fpsRequest start: status=`。log 沒有這一行。
- 結論：2 個 `start` 都送了，也都成功。和 lead 的判斷相同。qa 報告第 5 項的「只送 1 次」是看錯 log。

## 3. key：補充的證據

### 3.1 音訊的同一條路徑可以用

- 音訊的播放清單也是第 1、2 個分段沒有加密，第 3 個分段起是 `cbcs`，用 init segment 2/11（log：`hls audio map 2/11: segments 3-1282 … keys cbcs`）。
- 音訊第 3、4 個分段已經讀進來（`hls audio segment 3: init segment 2/11`、`segment 4`）。log 沒有音訊的 key 錯誤（`src/engine.rs` 3988 行）。
- 所以音訊這條路可以用：播放清單的 `EXT-X-KEY` 要求 license，再用 init segment 的 `tenc` 找 key。只有影片的 `tenc` 找不到 key。
- 這不支持把 H1 當成全部 key 的通則。影片和音訊有差別時，H2 與第 3.3 節的 H5 比較可能。[推論]
- 限制：音訊在影片停止前只讀了 2 個加密分段，還沒有解密。log 不能證明音訊的 key 一定能解密。

### 3.2 H4：`all_usable` 可能沒有比對 key id

- `all_usable`（639 行）只比對 `pssh_key_id` 讀得到的 key id。讀不到的 key 只算數量。
- `pssh_key_id`（628 行）假設 2 件事：
  - `pssh` 是第 0 版，資料從第 32 個位元組開始。
  - 資料的第 1 個欄位是 key id，第 2 個欄位只能是 algorithm。
- 第 1 版的 `pssh` 把 key id 放在 box 的標頭，資料在後面。另外，資料只有 `content_id` 沒有 `key_id` 時，也讀不到。這 2 種情況都回 `None`。
- 回 `None` 時，`all_usable` 只檢查「可用的 key 有 2 把以上」。所以「2 把 key 都可用」沒有證明是播放清單的那 2 把。
- 分辨的 log：每把播放清單的 key 印 1 行 `[appletv] license key=<n> pssh_v=<0|1> kid=<h|none>`。`<h>` 照 lead 的雜湊規則。

### 3.3 H5：影片的 key 在 license 中，但狀態不是可用

- `key_licensed`（`src/engine.rs` 3854 行）只找狀態是 `KEY_USABLE` 的 key。key 在 license 中但狀態是別的值（例如輸出受限）時，訊息一樣是「key not in the license」。
- 影片的 key 可能有輸出保護的條件（例如 HDCP）。程式只選 `HDCP-LEVEL=NONE` 的畫質，但 license 的條件由伺服器決定。[待觀察]
- H4 成立時，`all_usable` 抓不到這個狀態。
- 分辨的 log：lead 第 2 點的 `license kids usable=` 改成列出全部的 key 與狀態：`license kids=<h>:<狀態>,…`。只列可用的 key 時，分不出 H3（沒有發）與 H5（有發，不能用）。

### 3.4 給 DEF-ATV-KEY-DIAG 的建議

1. `license kids=` 列出全部 key 與狀態（第 3.3 節）。這在 `src/engine.rs`，在 lead 的 Scope 內。
2. 播放清單的 key 也印雜湊（第 3.2 節）。這要改 `src/appletv_play.rs`，不在 lead 的 Scope 內。2 個做法：
   - 方案 A：在 `src/engine.rs` 的 `init fragment=` 那一行，加上 `Source.pssh`（影片播放清單的 PSSH）的 key id 雜湊與版本。不用改 `appletv_play.rs`，可以和 #1043 並行。
   - 方案 B：等 #1043 合併後，在 `appletv_play.rs` 印。
   - 建議方案 A。這樣 qa 只要播 1 次，就能比對 3 組 key id：播放清單的、`tenc` 的、license 的。
3. 有了這 3 組，可以這樣分辨：

| log 的結果 | 判斷 |
|---|---|
| `tenc` 的 key id 在 `moov_kids`，不在播放清單的 key 中 | H1 |
| 11 個 init segment 的 `tenc` key id 不同，播放清單只有其中 1 把 | H2 |
| 播放清單的 key 在 license 中可用，`tenc` 的 key id 不在 license 中 | H3 |
| 播放清單的 key 是 `kid=none` | H4（要再對照其他列） |
| `tenc` 的 key id 在 license 中，但狀態不是可用 | H5 |

## 4. 電影頁 `playables=0`

### 4.1 log 的證據

- `page parameters: caller,locale,pfm,sf,utscf,utsk,v`：程式從同一份 HTML 讀到了 7 個參數。所以 HTML 有拿到，`<script>` 裡的 JSON 也解析得出來。
- `page playables=0 of this movie=0`：`found` 是全部有 `assets.hlsUrl` 的 `playables` 的數量（`page_assets`，243～258 行），不只這部片。所以問題不在「是不是這部片」的篩選，HTML 裡完全沒有找到。
- qa APPLETV-OBS7 第 4 節：網頁版整頁載入同一個網址時，HTML 有 `playables`、`hlsUrl` 與這部片的 id。

### 4.2 候選

1. 伺服器給程式的 HTML 和給瀏覽器的不同。程式的頁面請求和瀏覽器有這幾個差別：
   - `accept` 是 `*/*`。瀏覽器的頁面請求是 `text/html` 開頭。
   - 沒有 `accept-language`、`sec-fetch-dest: document`、`sec-fetch-mode: navigate`。
   - cookie 只送 `COOKIE_NAMES` 的 9 個（`src/appletv_login.rs` 28 行）。瀏覽器送這個網域的全部 cookie。
2. 資料在 HTML 中，但 `script_json` 讀不到：
   - `script_json` 在每個 `<script>` 裡找 `{` 或 `[`，從那裡解析 JSON。
   - JSON 放在 JS 字串裡（例如 `JSON.parse("…")`，或跳脫過的 `\"playables\"`）時，解析不到。`collect_objects` 也不會往字串裡面找。
   - OBS7 第 4 節沒有找資料在哪個標籤裡。
- 2 個候選要靠 log 分辨（第 4.3 節）。

### 4.3 分辨的 log（`src/appletv_play.rs`，`page_assets`）

- `[appletv] page html bytes=<n> scripts=<n> text_playables=<n> text_hlsUrl=<n> escaped_playables=<n>`。
  - `text_playables`：HTML 中 `"playables"` 字樣的數量。
  - `escaped_playables`：`\"playables\"` 字樣的數量。
- 只記數量，不記內容與網址。
- 這樣分辨：
  - `text_playables` 與 `escaped_playables` 都是 0：候選 1，伺服器沒有給。
  - `escaped_playables` 大於 0：候選 2，資料在字串裡。
  - `text_playables` 大於 0 但 `found=0`：`playables` 的形式不同（例如 `hlsUrl` 不在 `assets` 底下）。
- 這一行改 `appletv_play.rs`，照 lead 第 3 點，放在第 2 步，等 #1043 合併後做。`from=api` 現在拿得到 `hlsUrl`，不擋播放。

## 5. 不是原因的部分

- `hls video segment 3 … tfdt 240.000s, shift -231.992s`：EXT-X-DISCONTINUITY 後的時間平移，程式照設計處理。音訊也有平移（`shift -1.896s`）。和 key 無關。
- 主清單寫 `862x466`，第 1 個分段的 init segment 是 `864x486`：是沒有加密的前導分段，和 key 無關。

## 6. 交給 lead 決定的事

1. 第 3.4 節第 1 點：`license kids=` 列出全部 key 與狀態，不只可用的 key。
2. 第 3.4 節第 2 點：用方案 A，在 `src/engine.rs` 印 `Source.pssh` 的 key id 雜湊與版本。
3. 第 4.3 節的頁面 log 放在第 2 步。
