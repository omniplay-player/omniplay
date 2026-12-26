# DEF-YT-SUBS-VTT：YouTube 字幕載入失敗

triage，2026-12-26。來源：lead 交接單 `def-yt-subs-vtt.md`（使用者，v0.21.1）。

## 結論

- 根因：字幕請求少了 `c` 參數。
  - `src/youtube_subs.rs` 的 `subtitle_url` 在 `baseUrl` 後面只加 `fmt=vtt` 與 `pot=<PO token>`。
  - YouTube 現在對這種請求回 HTTP 200、`content-type: text/html`、`content-length: 0`，body 是空的。
  - `subs::parse` 讀到空字串，報 `not a WebVTT file: missing WEBVTT header`。
  - 加上 `c=WEB` 後，同一個網址回 `text/vtt`，body 開頭是 `WEBVTT`，可以解析。
- 範圍：所有 YouTube 字幕都失敗。手動字幕與自動字幕相同，未登入就能重現。不是 `fmt` 的問題，不是缺 PO token，也不是自動翻譯（`tlang`）的問題。
- 修法：照網頁版的寫法，在字幕網址加 `c=WEB` 與 `potc=1`。`WEB` 是 omniplay 已經用的網頁用戶端名稱，不是偽造的用戶端。

## 重現

- 執行檔：v0.23.0（`2a1ca3e4`）。我在暫存目錄用 `git archive v0.23.0` 取出原始碼，加上只印結構的 log，做 debug 建置。這份修改沒有 commit。
- 環境：主 tree 的 `tools/headless.sh`，暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，未登入（`cookies n=0`）。沒有用登入狀態。
- `omniplay yt-play` 沒有字幕選單（`yt_play.rs` 的 `subs_later: None`）。所以我在暫存的修改裡加了 1 個環境變數：`player` 回應之後，用 browse 的同一個 `youtube_subs::fetch` 下載每一條字幕，然後結束，不播放。
- 未修改的 v0.23.0 先跑過 1 次 `yt-play TvNYRR_Q-ow`：`player` 回應有 1 條字幕，PO token 128 bytes。

### 字幕清單（`player` 回應，未登入）

| 影片 | 字幕 | `kind` | 網址的 `caps`、`exp` |
|---|---|---|---|
| `TvNYRR_Q-ow` | `zh-TW` | 沒有（手動字幕） | `caps=asr`、`exp=xpe` |
| `jNQXAC9IVRw` | `en`、`de` | 沒有 | 同上 |
| `9bZkp7q19f0` | `ko` | `asr`（只有自動字幕） | 同上 |

- `captionTracks[]` 的鍵：`baseUrl`、`isTranslatable`、`languageCode`、`name`、`trackName`、`vssId`。自動字幕另有 `kind`。
- `baseUrl` 的參數名稱：`v`、`ei`、`caps`、`opi`、`exp`、`xoaf`、`xowf`、`xospf`、`hl`、`ip`、`ipbits`、`expire`、`sparams`、`signature`、`key`、`lang`。沒有 `fmt`、`tlang`、`pot`、`kind`、`c`。

### omniplay 送出的請求

- 參數名稱：上面的 16 個，加 `fmt`、`pot`。沒有 `tlang`、`kind`、`c`、`potc`。
- 回應：HTTP 200，`content-type: text/html; charset=UTF-8`，`content-length: 0`，body 0 bytes。從送出到回應 23 ms，和使用者 log 的 20～35 ms 相同。

### 換參數的比較

用同一個 PO token、同一組 header，每條字幕各送 1 次。

| 加的參數 | `TvNYRR_Q-ow` zh-TW | `jNQXAC9IVRw` en | `jNQXAC9IVRw` de | `9bZkp7q19f0` ko（自動） |
|---|---|---|---|---|
| `fmt=vtt`、`pot`（現在的寫法） | 0 bytes | 0 bytes | 0 bytes | 0 bytes |
| `fmt=vtt`、沒有 `pot` | 0 bytes | 沒有測 | 沒有測 | 沒有測 |
| `fmt=vtt`、`pot`、`potc=1` | 0 bytes | 0 bytes | 0 bytes | 0 bytes |
| `fmt=vtt`、`pot`、`c=WEB` | 9842 bytes，`text/vtt` | 440 bytes | 339 bytes | 14288 bytes |
| `fmt=vtt`、`pot`、`potc=1`、`c=WEB` | 9842 bytes，`text/vtt` | 440 bytes | 339 bytes | 14288 bytes |

- 成功的 body 開頭都是 `WEBVTT`，接著是 `Kind: cap`。
- 決定結果的是 `c=WEB`。`potc=1` 單獨加沒有效果。

### 網頁版的寫法（播放器 JS `base-e03ac44d`）

- 字幕網址的 `exp` 含 `xpe` 或 `xpv` 時，播放器在網址加 `{potc:"1", pot:<token>}`。
- 播放器的用戶端參數有 `c`（`interfaceName`，預設 `"WEB"`）、`cver`（預設 `"html5"`）、`cplayer`（`"UNIPLAYER"`），另有 `cos`、`cbr` 這類裝置參數。網頁版的請求會帶這組參數 [推論]：這次只讀了 JS，沒有看網頁版實際送出的字幕網址。
- 所以 `c=WEB` 與 `potc=1` 都是網頁版本身會送的參數，符合決定 56 的「網頁用戶端的公開協定」。

## 修正交接單（交 lead，技術段落由 lead 定）

主要檔案：`src/youtube_subs.rs`。

1. `subtitle_url` 加 2 個參數：`c=WEB` 與 `potc=1`。
   - 先刪掉 `baseUrl` 原有的 `c` 與 `potc`，和現在刪 `fmt`、`pot`、`tlang` 的寫法相同。
   - `c` 的值用 `youtube_play.rs` 的 `WEB_CLIENT_NAME`（目前是私有常數，要改成 `pub(crate)`）。`Client::new` 已經檢查 `INNERTUBE_CONTEXT.client.clientName` 是這個值，不另寫字串。
   - 要不要加 `cver`（`INNERTUBE_CONTEXT.client.clientVersion`）由 lead 決定。這次只測過 `c` 與 `potc`。
2. 回應是空的時，錯誤訊息寫清楚原因。
   - 例如 `empty answer (0 bytes)`，不寫 `missing WEBVTT header`。畫面照現在的寫法顯示「字幕 <名稱> 載入失敗」。
   - log 只寫語言代碼與結果，不寫網址、token、cookie，和現在相同。
3. 測試（`cargo test`，只用假回應）：
   - `subtitle_url` 的結果有 `fmt=vtt`、`pot=<token>`、`c=WEB`、`potc=1`，而且每個參數只有 1 個。
   - `baseUrl` 原本有 `c=X`、`potc=0` 時，結果只有新的值。
   - 假的 HTTP 回 0 bytes 時，錯誤訊息是新的寫法。
4. 驗收（qa，YouTube 不用租約，可以用未登入）：
   - `TvNYRR_Q-ow` 的 Chinese (Taiwan)：在 browse 選這條字幕，log 有 `[youtube_subs] zh-TW: ok` 與 `subtitles=… shown cues=<大於 0>`，畫面有字幕。
   - `9bZkp7q19f0`（只有自動字幕 `ko`）：選「（自動產生）」那條，結果相同。
   - 已登入時各做 1 次，結果相同。

## 另外看到的事

- 這次 4 條字幕全部失敗。v0.23.0 的 YouTube 字幕很可能全部不能用。Y-SUBS 驗收時能用，所以是 YouTube 後來改了規則 [推論]。
- `yt-play` 沒有字幕選單。要用 `NFVIEW_UI_SCRIPT` 的 `sub=` 測 YouTube 字幕，目前只能走 browse。要不要讓 `yt-play` 也有字幕，交 pm 判斷。
