# X1-WIN-NF-TRACKS：Windows 版 Netflix 的字幕與音軌清單為空

issue #594（swe-326）。讀的程式是 `origin/main` `f5b435f2`。只讀程式與文件，沒有連 Netflix、沒有讀登入資料、沒有開視窗、沒有執行播放器。標 **[推論]** 的句子沒有實測。

## 結論

清單為空不是解析失敗。原因有 2 個：

1. **清單沒有接到播放畫面（字幕與音軌都是）。** Windows 的 Netflix 路徑解析了 manifest，但只取 1 條預設音軌，完全不讀字幕。畫面的清單只來自測試假資料，Netflix 的假資料是空的。
2. **manifest 沒有要求字幕格式（只影響字幕）。** Windows 的 profiles 只有 4 項，沒有 `webvtt-lssdh-ios8`。只修第 1 點時，字幕清單很可能仍是空的 **[推論]**。

`X1-windows-ui` 與 `X1-windows-play` 把這項列為「還沒做」：`docs/platforms/windows/browse-play.md:50`、`:58`，`src/platform/windows/mfmedia.rs:155-156`。

## 1. 路徑與原因

### 1.1 manifest 要求

| 步驟 | 位置 |
|---|---|
| Windows 的 profiles：`heaac-2-dash`、`heaac-2hq-dash`、2 個 PlayReady H.264 | `src/msl.rs:30`、`:56-63` |
| `profiles` 與 `profileGroups` 用這 4 項，`showAllSubDubTracks` 是 false | `src/msl.rs:683-722` |
| Windows 送不帶 challenge 的 manifest | `src/msl.rs:736-740`，呼叫在 `src/platform/windows/mfcontent.rs:203` |

### 1.2 解析

`mfcontent.rs:206` 呼叫和 Linux 版相同的 `nfsource::from_manifest`。

- 音軌：`src/nfsource.rs:270-286` 收下所有非 `ASSISTIVE`、有 `heaac*` 串流的音軌。Windows 有要求 HE-AAC，所以 `t.audio` 應該有全部可用的音軌 **[推論]**。
- 字幕：`src/nfsource.rs:297-324` 讀 `timedtexttracks`。沒有 `ttDownloadables["webvtt-lssdh-ios8"]` 的軌直接略過（`:315`），**不印任何 log**。

### 1.3 `Content` 到播放畫面

| 位置 | 做什麼 |
|---|---|
| `mfcontent.rs:207`、`:215` | 只用 `t.audio[t.default_audio]`，其他音軌丟掉 |
| `mfcontent.rs:235-238` | `Opened` 只有 2 條軌（影片、1 條音訊）。`t.texts` 沒有被讀 |
| `mfcontent.rs:35-42` | `Opened` 沒有音軌清單與字幕清單的欄位 |
| `mfcontent.rs:52-54` | `fakes()` 預設是空的。只有測試內容覆寫（`:111-113`） |
| `mfbrowse.rs:369-370` | `State.tracks` 來自 `fakes.audio` |
| `mfbrowse.rs:372`、`:377`、`:380` | 字幕來自 `fakes.subs`，`cfg.audio` 固定是空的 |
| `mfmedia.rs:116-118` → `src/ui.rs:544-545` | 畫面的音軌清單是 `State.tracks`，空的時候用 `cfg.audio`，2 個都是空的 |
| `mfbrowse.rs:515-517` | `Op::Audio` 只處理假項目 |

## 2. 和 Linux 版的差異

Linux 版：`netflix::open_title`（`src/netflix.rs:323-346`）→ `Source::from_title`（`src/nfsource.rs:446-457`）→ `ui_config`（`src/bin/omniplay/commands/play.rs:359-372`）。`browse` 也用 `ui_config`（`commands/browse.rs:260`）。

| 資料 | manifest 欄位 | Linux | Windows |
|---|---|---|---|
| 音軌語言 | `audio_tracks[].language` | `AudioSource.lang` | 只在 log 用預設軌的值 |
| 音軌名稱 | `audio_tracks[].languageDescription` | 引擎的音軌清單（`engine.rs:1564`） | 不用 |
| 音軌串流 | `streams[]` 的 `content_profile`、`bitrate`、`urls[0].url`、`sidx` | 每條軌 1 個 `Track`，預設排第 1 | 只有預設軌 |
| 略過的音軌 | `trackType == "ASSISTIVE"` | 略過 | 相同（同一個解析） |
| 字幕語言 | `timedtexttracks[].language` | `SubSource.lang` | 不用 |
| 字幕名稱 | `timedtexttracks[].languageDescription` | 解析進 `NfText.name`；`ui_config` 只傳 `lang` | 不用 |
| forced | `timedtexttracks[].isForcedNarrative` | `SubSource.forced` | 不用 |
| 字幕網址 | `ttDownloadables["webvtt-lssdh-ios8"].urls[0].url` | `SubSrc::Url` | 不用，而且沒有要求這個 profile |
| 進度回報的軌 id | `new_track_id`、`downloadable_id` | 依目前音軌（`netflix.rs:393-419`） | `audio_track` 固定是 0（`mfbrowse.rs:579`） |

請求的差異：Linux 的 `MANIFEST_PROFILES` 有 `webvtt-lssdh-ios8`（`src/msl.rs:37`）。`showAllSubDubTracks: false` 2 邊相同，所以不是這次的差異。另外 Linux 的 manifest 帶 challenge（`netflix.rs:272-283`），Windows 不帶；這是否影響清單 **[沒有驗證]**。

## 3. 修法選項

建議分 2 個任務。A 不改任何請求內容。B 改 manifest 請求，要 lead 決定。

### A. 接上音軌清單（不改 manifest 請求）

改的檔：

- `src/platform/windows/mfcontent.rs`：`Opened` 帶音軌清單（名稱、串流），順序照 `from_title`（預設排第 1），才能對上 `event_streams` 的索引。
- `src/platform/windows/mfbrowse.rs`：
  - `State.tracks` 改用真的名稱。
  - `Op::Audio(k)` 換成第 k 條的下載執行緒與 init。
  - `Op::Seek` 在切換中重送 init 時（`:496-497`）用目前音軌的 init，現在固定用第 1 次的 `ainit`。
  - `Snapshot.audio_track`（`:579`）改成目前的索引。不改時，進度回報會一直報預設軌。
  - `Keep` 記住選的音軌名稱，睡眠後重建工作階段時沿用。
- 其他音軌的 `Stream::load`（抓 `sidx`）在切換時做，放在下載執行緒。放在主迴圈會卡住畫面。`Segments::count`、`at` 要先有索引，介面要跟著調整。

`mfplay::switch_audio`（`mfplay.rs:1070-1085`）已有。各軌都是 HE-AAC，`Media.audio` 的 MIME 固定（`mfcontent.rs:222`），不用重建 `SourceBuffer` **[推論]**。

工作量 **[推論]**：中。約 2 個檔、100～200 行，加單元測試。

### B. 字幕

B1（建議）：**會改 manifest 請求內容。** `WINDOWS_PROFILES`（`src/msl.rs:30`）加 `webvtt-lssdh-ios8`，`profiles` 與 `profileGroups` 都會多這 1 項。

- 決定 171 第 2 點與 REQ-XPL-034 寫明只有 4 項，改任何 1 項都是 1 次新的 license 嘗試，要 lead 決定。REQ-XPL-034 的驗收 (6)、(7) 由 sa 一起改。`msl.rs:25-31` 的註解與 `windows_client_values` 測試（`msl.rs:838`）要跟著改。
- 不改身分：UA、ESN、`drmType`、安全等級都不變。宣告的字幕格式是本程式自己能解析、能畫的格式。授權流程本身不改。
- 伺服器對 PlayReady 的 Edge 用戶端是否回 WebVTT **[沒有驗證]**。Edge 網頁版那次記到的字幕是 `imsc1.1`（`docs/qa/X1-WIN-T1E.md:39`，當次走的是 Widevine，不是 PlayReady）。
- 改的檔：`src/msl.rs`；`mfcontent.rs`（`Opened` 帶 `SubSource`，來源是 `t.texts`，寫法同 `play.rs:360`）；`mfbrowse.rs`（`screen()` 的 `cfg.subs`）。下載、解析、繪製沿用 `ui`、`subs`、`subs_render`，不用改。
- 工作量 **[推論]**：小，約 3 個檔、50 行內。和 A 改同一段程式，適合同一個 swe 依序做。

B2：改用 `imsc1.1`。同樣會改 manifest 請求，還要新寫 TTML 解析（`src/subs.rs:106-115` 只收 WebVTT），profile 的確切名稱也沒有紀錄。工作量大。只在 B1 實測拿不到 WebVTT 時考慮。

不建議：改 `showAllSubDubTracks`。Linux 是 false 也有清單。

### 診斷 log（建議和 A 一起做）

在 `mfcontent::open_once` 印 1 行數量：`audio_tracks=<解析到的數>/<manifest 的數> texts=<解析到的數>/<manifest 的數>`。只印數字。現在字幕軌被略過時沒有任何 log，實機分不出是「沒回傳」還是「沒接上」。

## 4. 需要實機確認

依序，都要 Netflix 租約，由 qa 或 win-lead 做：

1. A 之後：清單的音軌數和 log 的數量相同；切換後 3 秒內聽到新語言，位置差 2 秒內（REQ-XPL-035 (3)）。聲音需要人耳或 lead 決定 167 的替代判定。
2. A 之後：非預設音軌的網址在播放一段時間後是否仍可下載。
3. B1 之後：伺服器是否接受 5 項 profiles 並照樣發 license（只送 1 次 license 請求，失敗不重試）。
4. B1 之後：`timedtexttracks` 是否有 `webvtt-lssdh-ios8` 網址；中文字幕的時間與位置。
5. 清單只有幾個語言時，和 Linux 同一部片比較（`showAllSubDubTracks` 相同，數量應該接近 **[推論]**）。
6. 切換音軌後暫停與停止，網頁版的進度仍正確（軌 id 有跟著換）。
