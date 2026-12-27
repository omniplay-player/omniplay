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

### 3.1 音訊的同一條路徑可以用（已撤回，見第 7 節）

- 第 7 節的時間證據顯示，停止的可能是音訊。這一節的推論不成立，保留原文當紀錄。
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

## 7. DEF-ATV-KEY-DIAG 結果的另一個讀法（2026-12-27 補充）

依據：`docs/qa/DEF-ATV-KEY-DIAG.md`、lead `lead-atv-obs8.md`、main `522088f8` 的程式。

### 7.1 `init fragment=3` 那一行可能是音訊

- 影片（`src/engine.rs` 3596 行）與音訊（4046 行）用同一個 `init_line` 印這一行，格式相同，沒有寫是哪一軌。
- 「key not in the license」也一樣。影片（3604 行）與音訊（4060 行）都呼叫 `key_licensed`，訊息相同。
- 2 軌的 `src_pssh_kid` 都是 `sh.src_pssh`，也就是影片播放清單的 PSSH。音訊那一行的 `src_pssh_kid` 也會是 `faf3a7ee`。
- 所以這 3 行 log 本身分不出是哪一軌。

### 7.2 時間的證據：影片還沒讀到第 3 個分段

| 項目 | 影片 | 音訊 |
|---|---|---|
| 第 3 個分段（第 1 個加密分段）的開始 | 8.008 s（`hls video segment 3 start 8.008s`） | 8.056 s（`hls audio segment 3 start 8.056s`） |
| 解碼後的佇列上限 | 8 幀（`queues max: frames=8/8`），約 0.33 s | 1 s（`pcm=1.000s/1s`） |
| 停止時已播到 | 7.13 s（`frames: … span=7.13s`） | 同一個時鐘 |
| 停止時解碼最多到 | 約 7.13 + 0.33 = 7.46 s | 約 7.13 + 1.00 = 8.13 s |
| 有沒有讀到第 3 個分段的 init segment | 沒有（7.46 小於 8.008） | 有（8.13 大於 8.056） |

- 影片的解碼執行緒要先送完第 2 個分段（到 8.008 s）的幀，才會讀到第 3 個分段的 init segment。停止時，佇列最多只到 7.46 s。
- 音訊的 PCM 佇列有 1 s，停止時已經解碼到 8.13 s，已讀到第 3 個分段的 init segment。
- 只有 1 行 `fragment=3`：另 1 軌還沒讀到它的 init segment。
- 結論：停止的是音訊的 init segment。[推論] 第 1 次驗收（`68adaa19`）也一樣，`span=7.14s`。
- 第 3.1 節的推論（音訊可以用）因此撤回。

### 7.3 照「是音訊」重讀 log

- license 的 2 把 key：`faf3a7ee` 是影片播放清單的 PSSH。`25861513` 是第 2 個 session，`Tracks::new` 把第 1 個音訊播放清單的 key 放在第 2 個。所以 `25861513` 大概是音訊播放清單的 key。[推論]
- 音訊的 init segment：moov 的 Widevine `pssh` 是 `25861513`，和音訊播放清單的 key 相同。`tenc` 是 `374708ff`。
- 所以音訊的播放清單、moov 的 `pssh`、license 這 3 處都是 `25861513`，只有 `tenc` 的預設 key id 不同。
- 這時「選到沒有 Widevine key 的影片畫質」（H2）不能解釋這個錯誤：程式還沒有檢查影片的 key。

### 7.4 候選 H6：key id 不在 `tenc`，在分段的 `seig`

- CENC 允許分段用 `sgpd`（`seig`）與 `sbgp` 指定別的 key id，蓋過 `tenc` 的預設值。
- `src/mp4.rs` 沒有讀 `seig`、`sgpd`、`sbgp`（`rg` 沒有結果）。音訊解密時，每個樣本都用 `tenc` 的 key id（`src/engine.rs` 4031 行，`key_id: &tc.kid`）。`key_licensed` 也只看 `tenc`。
- `tenc` 寫 1 把預設值，分段的 `seig` 才寫實際的 key（`25861513`）時，就會出現這次的 log。[待觀察]
- 也可能是音訊的 `stsd` 有 2 個 sample entry，程式讀錯了那一個 `tenc`。[待觀察]

### 7.5 分辨的方法

1. log 加軌別（不用租約就能先合併）：
   - `init fragment=` 那一行加 `track=video|audio`。
   - `src_pssh_kid` 照軌別印：音訊印音訊播放清單的 PSSH。現在 2 軌都印影片的。
   - 新增 1 行：第 1 個加密分段的 `moof` 有沒有 `sgpd`（`seig`）與 `sbgp`，`seig` 的 key id 雜湊。
   - 音訊 `stsd` 的 sample entry 數量與種類（`mp4a`、`enca`）。
2. APPLETV-OBS8 補 2 項：
   - 網頁版選的音訊播放清單：語言、`GROUP-ID`、`CODECS`，和 omniplay 選的比較。
   - 第 3 項的音訊部分（lead 已列）要記全部的 Widevine key id 雜湊，和 `25861513`、`374708ff` 比對。
3. 第 1 點不用播放就能寫測試：假的 moov 有 `tenc` 預設值，`moof` 有 `seig` 的另 1 把 key id。

### 7.6 給 lead 的建議

- 第 2 步的修正先等第 7.5 節第 1 點的 log。log 確認是音訊時，修正在 `src/mp4.rs` 與 `src/engine.rs`（讀 `seig`，用每個樣本的 key id），不在選畫質。
- OBS8 照常做，加第 7.5 節第 2 點的 2 項。影片的 key 也可能有問題，只是這次還沒檢查到。

## 8. 第 2 步（DEF-ATV-PLAYLIST-KID）的檢查（2026-12-27 補充）

依據：lead `lead-1036-step2.md`、`docs/qa/DEF-ATV-KEY-DIAG2.md`、`docs/qa/APPLETV-OBS8.md`、main `1ad9bf36` 的 `src/engine.rs`。

### 8.1 結論

- 沒有找到反證。lead 的判斷和 log 相符。
- 另有 1 個支持的證據（第 8.2 節），與 3 個實作時要注意的地方（第 8.3～8.5 節）。

### 8.2 支持的證據：2 軌的 `tenc` 相同，實際的 key 不同

- OBS8 第 3 節：網頁版載入的 init segment 中，2 個有 `tenc`，2 個的預設 key id 都是 `374708ff`。
- 網頁版的 license 只有 2 把：影片的 `faf3a7ee`、音訊的 `25861513`。
- 2 軌的 `tenc` 相同，實際的 key 不同。所以 `tenc` 的預設 key id 不是實際的 key，只是共用的值。[推論]
- 這也表示規則要照軌別：每一軌用自己播放清單的 `EXT-X-KEY`，不能從 license 任選 1 把。lead 的做法第 2 點已經照這一軌的 `Segment::keys` 決定，符合這一點。
- Chrome 的 CDM 用媒體裡的 key id 解密。網頁版能播，表示它的播放器在交給 CDM 前換掉了 key id。這和 lead 提到的 hls.js 做法相符。[推論]

### 8.3 第 1 個 init segment 也要套用

- `key_licensed` 只在同一軌換 init segment 時檢查。位置是 main `1ad9bf36` 的 `src/engine.rs`：
  - 影片：3651 行，條件是 `self.info.is_some() && t == self.track`。
  - 音訊：4127 行，條件是 `self.logged == Some(track) && moov != self.moov`。
- 送給 CDM 的 key id 在別處決定：影片在 `cdm_sample`（4023 行），用 `vi.crypto` 的 `kid`。音訊在 4102 行，用 `tc.kid`。
- 這部片的第 1 個 init segment 沒有加密，所以這次不會碰到。從加密分段開始的片子，第 1 個 init segment 也要用同一條規則。
- 建議：在讀 moov 的地方決定 1 次「實際的 key id」，跟著那份 moov 存起來。`key_licensed`、`cdm_sample` 與音訊的 `Sample` 都用它。這樣只有 1 個地方做判斷。
- 測試加 1 項：第 1 個 init segment 就是加密的，`tenc` 不在 license，播放清單的 key 在：用播放清單的 key id。

### 8.4 `Segment::keys` 要送到 CDM 的執行緒

- CDM 的執行緒收到的是 `Msg::Init(g, moov, track, seq)`。訊息裡沒有那個分段的 `EXT-X-KEY`。
- 實作時要把那組 key（或它的 Widevine key id）和 init segment 一起送過去。分段的 key 在下載端才知道。
- 審查時要確認：用的是這個分段的 key，不是播放清單第 1 組的 key。11 個 init segment 的 key 雖然現在都相同（DIAG：每軌只有 1 把 Widevine key），程式不要假設這一點。

### 8.5 音訊用錯 key 時可能不會停止

- lead 的界線寫「解密失敗時停止」。影片用 `DecryptAndDecodeFrame`，用錯 key 時會解碼失敗，`decode_errors` 會增加。
- 音訊用 `Decrypt` 再交給 libav。`Decrypt` 不檢查解出來的內容，用錯 key 也會成功。AAC 解碼器大多會回錯誤（`src/audio.rs` 85、89 行，`aac send_packet`、`receive_frame`），但不保證每次都會。
- 第 2 點的條件（PSSH 剛好 1 個 key id，而且 license 有發）已經讓用錯 key 的機會很小。
- 建議驗收加 1 項：qa 記下過了 8 s 之後的 `[audio] stats` 3 行（音量不是 0），並確認 log 沒有 `aac send_packet` 與 `aac receive_frame`。這是本機保留的聲音檢查。

### 8.6 不用改的部分

- `scheme`、`crypt`、`skip`、IV 照 `tenc`：DIAG2 的 `stsd` 只有 1 個 `enca`，沒有 `seig`，`tenc` 的其他欄位沒有理由懷疑。
- license 的請求不用改：網頁版也是每軌 1 次、每次 1 把 key（OBS8 第 3 節），和 omniplay 相同。
