# DEF-DSN-MULTIMAP：Disney+ 影片有多個 EXT-X-MAP，無法播放

issue #210。triage，2026-12-15。

## 1. 結論

- 失敗的位置：`src/engine.rs` 的 `load_hls`（535 行）。它只接受「1 個 `EXT-X-MAP`，每個分段都用它」的播放清單。`src/hls.rs` 的 `parse_media` 已經能讀多個 `EXT-X-MAP`，限制只在 engine。
- Disney+ 的播放清單是組合的清單。1 個播放清單接起多個部分，例如正片（`MAIN`）與配音卡（`DUB_CARD`）。每個部分有自己的 init segment，以 `EXT-X-DISCONTINUITY` 分開。證據在 3.2 節。實際的數量與順序要看 qa 取得的結構（第 8 節）。
- 網頁用戶端的 HLS 解析器每遇到 1 個 `EXT-X-MAP` 就建 1 個 init segment。每個 init segment 記錄當時有效的金鑰。所以同一個播放清單可以有加密與不加密的 init segment。
- 修正方式：engine 依分段換 init segment。換的時候重新設定解碼器，時間軸照 `EXTINF` 接續。每個分段仍走 CDM `DecryptAndDecodeFrame`，不加密的分段也一樣（決定 54）。
- 另 1 個問題：`seek_index::url_for_log` 只去掉 `?` 之後的部分。Disney+ CDN 的簽章參數在路徑中，所以 log 與錯誤訊息印出了簽章。修正方式在第 6 節。

## 2. 調查範圍

- 只讀程式與公開資料。沒有送 Disney+ 請求，沒有讀 `~/.config/omniplay/`。
- omniplay：main 2da947f 的 `src/hls.rs`、`src/engine.rs`、`src/seek_index.rs`、`src/bin/omniplay/commands/disney_open.rs`。
- 網頁用戶端的播放程式（DEF-DSN-MEDIA 第 2 節取得的公開檔案，不需要登入）：
  - `hiveplayer-static.bamgrid.com/artifacts/hive/fallback/playback-session/all_browser_es5/playback-session.js`（下稱 `playback-session.js`）。檔案只有 1 行，位置寫位元組位移。
  - `hiveplayer-static.bamgrid.com/artifacts/hive/playback-service/26.16.1-piglet/` 的 `playback-service.js`。
- 其他公開原始碼：
  - DualSubs/Universal `archive/js/v0.6/DualSubs.WebVTT.M3U8.js`（commit ab9066f）。
  - vinefeeder/TwinVine `packages/envied/src/envied/extraServices/python314/DSNP/README.md`（commit 1bbe812）。
  - nilaoda/N_m3u8DL-RE `src/N_m3u8DL-RE.Parser/Extractor/HLSExtractor.cs`（main）。
- 對照：`docs/disney/research.md` 2.4、2.5、2.6 節。2.6 節已經把「片頭有沒有 `EXT-X-DISCONTINUITY`」列為不確定（T4）。

## 3. 證據：Disney+ media playlist 的結構（問題 1、2）

### 3.1 網頁用戶端的 HLS 解析器

`playback-session.js` 的播放清單解析函式（`l_`）：

| 標籤 | 處理 | 位元組位移 |
|---|---|---|
| `EXT-X-MAP` | `t.addInitSection(x.URI, 目前的金鑰)`。每個標籤建 1 個 init segment | 346572 |
| `EXT-X-DISCONTINUITY` | `incrementDiscontinuitySequence()`。分段記錄自己的 discontinuity 序號 | 346963 |
| `EXT-X-KEY` | `METHOD=NONE` 清除目前的金鑰（`f={}`）。其他值依 `KEYFORMAT` 存入 `f` | 347164 |
| `EXT-X-BYTERANGE` | 不處理 | 346390 |

init segment 的物件（`sX`，位移 322250 起）：

- `isEncrypted = keys 不是空的`。所以 `EXT-X-KEY:METHOD=NONE` 之後的 `EXT-X-MAP` 是不加密的 init segment。
- 快取的鍵是 init segment 的網址（`initSectionCache[n]`，位移 326940）。同一個網址再出現時，用同一個物件。
- 每個分段記錄建立時最新的 init segment（`initSection`）。

播放流程：影片的 init segment 不加密，且還沒有 license 時，播放器設 `canDecrypt: true`，先開始播放（位移 276574）。這表示網頁用戶端預期影片的前段可能不加密。

推論：

- 網頁用戶端支援同一個播放清單有多個 `EXT-X-MAP`，每個分段用最近的 1 個。
- 解析器不處理 `EXT-X-BYTERANGE`。推論：Disney+ 的分段都是獨立的檔案，不用位元組範圍。**[不確定]** 解析器也用在其他服務。

### 3.2 播放清單由多個部分組成

- `playback-service.js` 的分段類型列舉：`ad`、`bumper`、`main`、`dubcard`、`promo`、`slug`、`unknown`。
- DualSubs 第 213 行（Disney+ 的字幕播放清單）：清單中有路徑含 `-DUB_CARD/` 的分段時，只保留路徑含 `-MAIN/` 的分段。所以同一個播放清單有 `MAIN` 與 `DUB_CARD` 2 種分段。
- TwinVine 的 DSNP README 第 68 到 72 行：`remove_dub_cards` 設定移除「正片之後的配音卡（DUB_CARD）分段」。所以配音卡在正片之後。
- variant 的檔名是 `composite_4250k_CENC_CTR_FHD_SDR`（issue #210）。`composite` 符合「組合的清單」。

### 3.3 回答問題 1

| 項目 | 公開資料可以確定的 | 要 qa 確認的 |
|---|---|---|
| `EXT-X-MAP` 的數量與位置 | 多於 1 個。每個部分的開頭有 1 個 | 實際數量；同一個 init segment 是否重複宣告 |
| `EXT-X-DISCONTINUITY` | 部分之間有 | 數量；是否每個 `EXT-X-MAP` 前都有 |
| 每段的用途 | 有 `MAIN` 與 `DUB_CARD`，`DUB_CARD` 在正片之後。可能還有 `BUMPER`（片頭） | 這部片有哪些部分、順序 |
| 每段的加密 | 網頁用戶端允許不加密的 init segment | 每段的 `EXT-X-KEY`；init segment 的 KID 是否相同 |

`EXT-X-DATERANGE`：網頁用戶端也讀這個標籤（SGAI 的插入點）。omniplay 忽略它，不影響這個問題。

### 3.4 回答問題 2：沒有 `EXT-X-MAP` 的分段

- 公開資料沒有證據顯示 Disney+ 有 TS 分段。DEF-DSN-MEDIA 的請求宣告 `videoSegmentTypes: ["FMP4"]`。預期服務只給 fMP4。
- 網頁用戶端在第 1 個 `EXT-X-MAP` 之前的分段沒有 init segment。這種分段只能是 TS。
- 這次的錯誤訊息把 2 種情況放在同一句：「沒有 `EXT-X-MAP` 的分段，或多於 1 個 `EXT-X-MAP`」。所以不能從錯誤判斷是哪一種。**[不確定]** 要 qa 確認（第 8 節）。修正後的 engine 要分成 2 種錯誤（4.1 節）。

## 4. engine 要改的地方（問題 3）

### 4.1 `src/hls.rs`

1. `parse_media` 的 `maps` 去除重複：`uri` 與 `range` 相同的 `EXT-X-MAP` 用同一個索引。網頁用戶端也這樣做（3.1 節）。這樣重複宣告的 init segment 不會讓解碼器重新設定。
2. 新增 1 個檢查函式，回傳第 1 個 `map` 是 `None` 的分段。engine 用它產生錯誤「分段 N 沒有 `EXT-X-MAP`（TS 不支援）」。
3. 新增結構摘要的函式，給 engine 印 log（4.6 節）。

### 4.2 `src/engine.rs` 的 `load_hls`（521 行起）

1. 刪除 533 到 536 行「只能 1 個 `EXT-X-MAP`」的限制。保留「沒有 `EXT-X-MAP`」與「有分段沒有 `EXT-X-MAP`」的錯誤。
2. 讀取每個不同的 init segment。每個上限照舊 `MAX_INIT_BYTES`（4 MiB）。另加個數上限，例如 16 個。超過時回錯誤。
3. `HlsSegs` 加 `moovs: Vec<Vec<u8>>`。分段的 `map` 是它的索引。`Indexed.0` 改成第 1 個分段的 moov。
4. `hls_fragments` 的 `origin`：取第 1 個分段的 moov，用它的 edit list 起點（現在的行為）。
5. 片長：HLS 用 `p.duration()`，不用 `movie_duration_us(&vidx.0)`（710 行）。第 1 段可能是片頭，它的 `mvhd` 不是整部片的長度。

### 4.3 fetcher：依分段送 init segment

- 現在 fetcher 在每個 generation 開始時送 1 次 `Msg::Init(g, moov, track)`（2025 行）。
- 改成：開始時送 `next` 分段的 moov。之後每個分段送出前，比較它的 `map` 和上一個送出的 `map`。不同時，先送新的 `Msg::Init`，再送 `Msg::Frag`。
- seek 到第 2 部分時，第 1 個 `Msg::Init` 就是第 2 部分的 moov。

### 4.4 解碼器與 CDM

影片（`VideoTrack`）：

- 現在 `Msg::Init` 的 `track` 和目前相同時，就不重新設定（2565 到 2571 行）。engine 不用新的 moov，所以要改。
- 改成比較 moov 的內容。不同時，走現有方案 A 的流程：設 `switch_to`，先用 `decode(None)` 取出解碼器剩下的畫面，再 `configure`。`configure` 做 `deinit_video` 與 `init_video_h264`。
- `configure` 讀新 moov 的 `avcC`、`tenc`（scheme、KID、IV 長度）、`trex`、edit list。之後的分段用新的值解析 `senc`。
- 不加密的 moov（沒有 `sinf`）：`vi.crypto` 是 `None`。樣本照舊送 CDM，`key_id` 與 IV 是空的（2669 到 2676 行）。
- `[video] path=cdm scheme=` 的 log 現在只在第 1 次 `configure` 印。第 1 段不加密時會印 `scheme=clear`，但整部片有加密。改成每次換 init segment 都印 1 行：分段編號、scheme、解析度。

CDM 與 license：

- 不用重新建立 CDM session，也不用重新申請 license。`hls::widevine_pssh` 已經合併所有金鑰組的 PSSH，license 請求包含所有 KID。
- 新的 init segment 的 KID 不在 license 中時，CDM 解密失敗。照決定 54 判定失敗，不略過分段。
- 方案 A：Disney+ 的 `Source` 沒有低解析度檔（`disney_open.rs` 66 行）。這次不用改。以後 HLS 要用方案 A 時，要選目標分段的 moov 比較。

音訊（`AudioTrack`）：

- 音訊播放清單可能也有多個 `EXT-X-MAP`。`load_hls` 共用，所以音訊同樣會失敗，同樣要修。
- 音訊每收到 `Msg::Init` 都重設（2756 行起）。`asc` 相同時，解碼執行緒只 `flush`（2206 行）。所以音訊只要 fetcher 送新的 `Msg::Init`。swe 要確認：中途的 `AuMsg::Start` 不會讓時鐘或 PCM 佇列重設。

### 4.5 時間軸

- engine 的分段開始時間是 `EXTINF` 的累計（`hls_fragments`），跨越 discontinuity 也接續。樣本的時間來自 `tfdt`。
- 每個部分是不同的編碼。部分開頭的 `tfdt` 可能從 0 開始。這時樣本的時間會往回跳，影音同步與 seek 都會錯。
- 網頁用戶端用 `EXTINF` 的累計時間（`pdtStart`）放置每個分段。init segment 也記錄自己的 `pdtStart`（3.1 節）。
- 修正方式：fetcher 對每個 discontinuity 區段算 1 個位移，交給解碼端加到樣本的時間：
  - 第 1 個區段的位移是 0（現在的行為）。
  - 其他區段：用這個 generation 收到的第 1 個分段算。位移 = 分段在索引中的開始時間 − 樣本時間。樣本時間 = `tfdt` 換算成秒 − 目前 moov 中 edit list 起點。
  - 位移的絕對值小於 0.5 秒時，用 0。`EXTINF` 的捨入誤差不改變時間軸。
  - 同一個區段的其他分段用同一個位移。
- 現在的 log（1995 到 2001 行）只印 `tfdt`。改成也印位移。
- 位移可以放在 `Frag` 的新欄位，或放在 `Msg::Init` 中。由 swe 決定。

### 4.6 結構摘要的 log

`load_hls` 讀完播放清單後，每個 init segment 印 1 行。只印結構，不印網址：

```
[engine] hls video map 1/3: segments 1-2 (8.0s), keys cenc, dir ...-BUMPER
[engine] hls video map 2/3: segments 3-412 (2470.4s), keys cenc, dir ...-MAIN
```

- `dir` 是分段路徑的倒數第 2 段，只取最後 1 個 `-` 之後的部分。路徑段含 `=` 或 `~` 時不印。
- `keys` 是金鑰組的 `Protection::name()`。
- 不印 KID、PSSH 與網址。

## 5. 硬界線（問題 4）

- 整部片有加密訊號時，所有影片分段走 CDM `DecryptAndDecodeFrame`，不加密的部分也一樣。`hls::combine` 已經這樣判定整部片（決定 54）。engine 不能依分段改走 libav。
- 不加密的 init segment 用 `init_video_h264(..., cbcs=false)` 設定 CDM 解碼器。樣本不帶 KID 與 IV。現有程式已經支援（4.4 節）。
- 不略過任何部分。片頭、配音卡照原樣播放。這和 SSAI 廣告的規則相同（決定 54）。第 3.2 節的下載工具移除配音卡，omniplay 不這樣做。
- 任一部分的金鑰組是不支援的方式時，整部片停止播放（現有的 `key_set_protection` 檢查）。
- 部分之間的加密方式不同（例如 1 段 `cenc`、1 段 `cbcs`）：`combine` 判定「不支援」，停止播放。這是現有的行為，不改。
- 有分段沒有 `EXT-X-MAP`（TS）：停止播放，錯誤寫明。不改用其他串流。

## 6. log 與錯誤訊息中的 CDN 網址（問題 5，REQ-MSV-061）

### 6.1 位置

`seek_index::url_for_log`（`src/seek_index.rs` 127 行）只去掉 `?` 與 `#` 之後的部分。依 issue #210，Disney+ CDN 網址的簽章參數（`hmac=`、`aid=`、`did=`、`psid=`）在路徑中，所以留下來了。

用到 `url_for_log` 的錯誤與 log：

| 檔案與行號 | 內容 |
|---|---|
| `src/engine.rs` 526 | `media playlist <網址>`（播放清單解析錯誤） |
| `src/engine.rs` 534、535 | `EXT-X-MAP` 的錯誤（這次的錯誤） |
| `src/engine.rs` 517、540、549 | init segment 的錯誤 |
| `src/engine.rs` 601、603 | `GET <網址>` 的錯誤 |
| `src/hls.rs` 524、526、528 | 播放清單下載的錯誤 |
| `src/hls.rs` 553 | 音訊播放清單的 `[hls]` log |
| `src/hls.rs` 561 | `media playlist <網址>` |
| `src/seek_index.rs` 167、183 | Range 請求的錯誤 |

這些錯誤再經 `src/bin/omniplay/commands/play.rs` 318 行（`playback stopped:`）與 363 行（`[play]`）印出。363 行用 `redact_queries`，它也只處理 `?` 之後的部分（`src/seek_index.rs` 133 行）。

`src/engine.rs` 559 行只印檔名（最後 1 段），沒有問題。

### 6.2 修正方式

1. `url_for_log` 改成：去掉 `?` 與 `#` 之後的部分，再把含 `=` 或 `~` 的路徑段換成 `…`。回傳型別改成 `Cow<'_, str>`。
   - 例：`https://h/a=1~hmac=x/ps01/f.m3u8?x=1` 變成 `https://h/…/ps01/f.m3u8`。
   - 現有的呼叫都在 `format!` 中或呼叫字串方法，`Cow` 可以直接用。`engine.rs` 499 行的 `is_hls` 只看結尾 `.m3u8`，結果不變。
2. `redact_queries` 的規則加上：網址路徑中含 `=` 的段換成 `…`。
3. **[不確定]** Disney+ CDN 網址的實際格式只來自 issue #210 的描述。規則用「含 `=` 或 `~` 的路徑段」，不依賴參數名稱。qa 在第 8 節確認 log 中沒有 `hmac=`。
4. 建議 sa 在 REQ-MSV-061 的驗收條件加 1 個搜尋：`rg 'hmac=|psid=|aid=|did='`，0 筆。這是需求的修改，由 lead 轉 sa 決定。

## 7. 任務拆法（問題 6，交 lead 派工）

2 個任務改的檔案不重疊，可以同時派（swe 上限 2，決定 85）。

| 任務 | Scope | 內容 | 相依 |
|---|---|---|---|
| `DEF-DSN-LOGURL` | `src/seek_index.rs`（含測試） | 第 6.2 節第 1、2 項 | 無 |
| `DEF-DSN-MULTIMAP` | `src/hls.rs`、`src/engine.rs`（含測試） | 第 4 節全部 | 無。建議在 `DEF-DSN-LOGURL` 之後合併，qa 實測時 log 已經遮掉簽章 |

`DEF-DSN-MULTIMAP` 的開發測試只用公開內容：

- 單元測試用合成的播放清單（第 9 節）。
- 整合測試的建議：用 `HLS_CENC`（Shaka Angel One）的 2 個 variant 組成 1 個合成的影片播放清單。前 2 段用 480p 的分段與 init segment，之後加 `EXT-X-DISCONTINUITY` 與 576p 的 `EXT-X-MAP`。2 個 variant 的解析度與 `avcC` 不同，可以測重新設定解碼器。播放清單由測試內的本機 HTTP 伺服器提供。做法由 swe 決定。
- 不播 Disney+。

## 8. qa 取得 playlist 結構的步驟（由 lead 安排）

目的：確認第 3.3 節的不確定項目。只讀播放清單，不播放。

前提：`DEF-DSN-LOGURL` 與 `DEF-DSN-MULTIMAP` 已合併。結構摘要的 log 在 `DEF-DSN-MULTIMAP` 中（4.6 節）。

1. lead 發 Disney+ 租約。
2. qa 用 issue #210 的同一集網址執行 `tools/headless.sh ./target/release/omniplay play <網址>`，stderr 寫到檔案。
3. 出現第 1 個 `[engine] hls video segment` 行之後，按 Ctrl-C 結束。
4. 從 log 取出以下行，貼到 issue：
   - `[hls] master:` 行。
   - 所有 `[engine] hls ... map` 行（4.6 節）。
   - 所有 `after EXT-X-DISCONTINUITY` 行。
   - 所有 `[video] path=cdm` 行。
5. 確認 license 已釋放，歸還租約。
6. 貼出前，對 log 執行 `rg 'hmac=|psid=|aid=|did=|eyJ|Bearer'`，0 筆才可以貼。

不要貼完整的播放清單。播放清單的網址與分段網址含簽章。

如果 lead 要在修正前先確認結構：另開 1 個小任務，只在 `hls.rs` 的 `open` 加第 4.6 節的摘要 log。目前的 main 在 `load_hls` 失敗之前已經跑過 `hls::open`，所以 qa 照上面的步驟執行，在錯誤之前就能取得摘要。

## 9. 測試案例

`src/hls.rs`：

1. 播放清單有 3 個 `EXT-X-MAP`（A、B、A），以 `EXT-X-DISCONTINUITY` 分開：`maps` 有 2 個，分段的 `map` 依序是 0、1、0。
2. 第 1 個分段在 `EXT-X-MAP` 之前：檢查函式回傳分段 1。
3. `EXT-X-KEY:METHOD=NONE`、`EXT-X-MAP` A、2 個分段，然後 `EXT-X-KEY` cenc、`EXT-X-MAP` B、2 個分段：第 1 部分的金鑰組是 `Clear`，第 2 部分是 `Widevine(Cenc)`。`title_protection` 是 `Widevine(Cenc)`。

`src/engine.rs`：

4. `load_hls` 讀 2 個不同的 init segment（假 HTTP）：`HlsSegs.moovs` 有 2 個。`Indexed.0` 是第 1 個分段的 moov。
5. 播放清單有分段沒有 `EXT-X-MAP`：錯誤訊息寫明分段編號與「TS 不支援」。
6. fetcher 從分段 1 開始，經過換 init segment 的位置：送出的訊息依序是 `Init(A)`、`Frag`、`Frag`、`Init(B)`、`Frag`。
7. seek 到第 2 部分：第 1 個訊息是 `Init(B)`。
8. `VideoTrack` 收到同一個 `track` 但內容不同的 moov：先取出剩下的畫面，再重新設定。內容相同時不重新設定。
9. 時間軸：第 2 區段的 `tfdt` 從 0 開始，`EXTINF` 開始時間是 8 秒：樣本的時間從 8 秒開始，往前遞增。
10. 時間軸：`tfdt` 和 `EXTINF` 差 0.1 秒：位移是 0。
11. 不加密的 moov 之後接加密的 moov：2 部分的樣本都送 CDM。不加密部分的樣本 `key_id` 是空的。

`src/seek_index.rs`：

12. `url_for_log("https://h/a=1~hmac=x/ps01/f.m3u8?x=1")` 回 `https://h/…/ps01/f.m3u8`。
13. 現有的 `url_for_log` 測試照常通過（427 行）。
14. `redact_queries("GET https://h/a=1~hmac=x/f.mp4?y=2 failed")` 不含 `hmac`。

## 10. 實測

- 2 個任務合併後，由 lead 安排使用者用同一集的網址再試 1 次（Disney+ 租約）。
- 預期：`[engine] hls video map` 行有多個，影片開始播放，換 init segment 的位置沒有停止，影音同步。
- 失敗時只回報錯誤訊息與 `[engine]`、`[video]` 開頭的 log。貼出前照第 8 節第 6 步檢查。
