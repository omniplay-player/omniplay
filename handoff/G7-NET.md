**Task ID:** G7-NET
**Assignee:** swe-13
**Worktree:** ~/Projects/netflix-linux-poc/wt/G7-NET-swe-13/netflix-linux-poc（分支 G7-NET）
**基底:** main 958706d（含 G6-INDEX）。目標 v0.2.0。
**Background:** G7 是「nfview 播 Netflix」。依 lead 意見 26，G7 先拆出不碰 `engine.rs`、`ui.rs` 的一段，就是本任務 G7-NET。G6-SEEK 合併後，再由 G7 本體把它接進 engine。本任務做 4 件事：
- 把 manifest 解析成結構化的串流清單，供 engine 與跳轉使用：全部音軌、字幕軌、每條串流的 sidx 位置。
- MSL 請求加逾時。
- `negotiate` 另外回傳 xid。
- 修正 DEF-CTRLC-UAF review 建議 2：Ctrl-C handler 太晚安裝，取得 license 後、開始播放前按 Ctrl-C，程式會直接結束，license 沒有釋放，可能造成 E123。

**限制（硬界線）:**
- swe 不送任何請求到 Netflix。不執行 `nfplay probe`、`nfplay play`、`nfview` 的 Netflix 指令。不讀 `~/.config/nfplay/`。Netflix 的實測在合併後由 qa 執行（經 lead 的租約）。
- 單元測試用自己編的假 manifest JSON（虛構的 id、`https://example.invalid/...` 網址）。不要把真實的 manifest、網址、key id 存進 repo。
- manifest 欄位名稱的依據：現有 `src/netflix.rs` 的 `pick_streams`、`docs/player/msl.md`、`docs/catalog/api.md`（B0 分支：~/Projects/netflix-linux-poc/wt/B0-swe-11/netflix-linux-poc/docs/catalog/api.md），以及 plugin.video.netflix 的原始碼（只讀，放 scratchpad 的獨立目錄，不執行；commit 用 `7accc24cfbf2bf798c037996119e08e6334d64cb`，和 `docs/player/msl.md` 相同）。每個欄位在 doc comment 註明來源 `檔名:行號`。不複製該專案的程式碼。

**設計決定（lead）:**
1. 新模組 `src/nfsource.rs`（空檔與 `pub mod` 已建好）：
   ```rust
   pub struct NfStream { pub url: String, pub profile: String, pub bitrate_kbps: u32, pub sidx: Option<(u64, u32)> /* offset, size */ }
   pub struct NfVideo  { pub stream: NfStream, pub width: u32, pub height: u32, pub fps: (u32, u32) }
   pub struct NfAudio  { pub lang: String, pub name: String, pub stream: NfStream }
   pub struct NfText   { pub lang: String, pub name: String, pub url: String, pub forced: bool }
   pub struct NfTitle  { pub movie_id: u64, pub duration_ms: u64, pub video: NfVideo, pub audio: Vec<NfAudio>, pub default_audio: usize, pub texts: Vec<NfText> }
   pub fn from_manifest(m: &serde_json::Value, max_height: Option<u32>) -> anyhow::Result<NfTitle>;
   ```
   - 影片：選法和現在的 `pick_streams` 相同（H.264、同樣的 DRM 篩選、`max_height` 以下最高解析度，再比 bitrate）。
   - 音訊：每條音軌（排除 `trackType == "ASSISTIVE"`）取 bitrate 最高的 `heaac*` 串流。沒有 heaac 串流的音軌略過。`default_audio` 是 `isNative` 的那一條，沒有時用第 0 條。
   - 字幕：每條 `timedtexttracks`（排除 `isNoneTrack`）取 `webvtt-lssdh-ios8` 的網址。`forced` 對應 `isForcedNarrative`。
   - `sidx`：manifest 串流的 sidx 位置欄位（先查證欄位名稱與單位）。manifest 沒有時是 `None`，`seek_index::load` 會自己讀檔頭。
   - 欄位缺漏或型別不對時回傳錯誤，不 panic。`url` 只放在結構內，不印出。
2. `src/netflix.rs`：
   - `pick_streams` 改成呼叫 `nfsource::from_manifest`，再轉成現有的 `Prepared`。`NFPLAY_MAX_HEIGHT`、`NFPLAY_SUB_LANG` 的行為不變。stderr 的 `video ... | audio ...`、`subtitles ...` 兩行格式不變（qa 用它們比對）。
   - `negotiate` 另外回傳 xid（例如回傳一個 struct：manifest、`Option<Release>`、xid）。不依賴 `Option<Release>` 才有 xid（B0 review 建議，B4 的事件要用）。
3. `src/msl.rs`：只改 HTTP 的部分。
   - `http_post` 與 `Site::fetch` 改用有逾時的 agent：連線 10 s、讀取 20 s。
   - 逾時的錯誤訊息寫明是哪一個請求（handshake、manifest、license、release）。
   - 不改 `Site`、`Cookies` 的結構（B1 會改，避免衝突）。
4. `src/player.rs` 與 `src/netflix.rs`（DEF-CTRLC-UAF review 建議 2）：
   - `install_signal_handler` 改成 `pub`。`netflix::play` 一開始就安裝，在 `spawn_cdm` 之前。
   - 加 `pub fn interrupted() -> bool`：在 mpv 開始前按過 Ctrl-C 時回傳 true。
   - `netflix::play` 在 `negotiate` 完成後檢查：已中斷時不呼叫 `player::play`，直接走 release，印 `interrupted before playback`，結束碼 130。
   - 第二次 Ctrl-C 仍然 `_exit(130)`（現有行為）。
   - 播放中按 Ctrl-C 的行為不變。
5. 不改 `engine.rs`、`ui.rs`、`audio.rs`、`testcontent.rs`。

**Scope:**
- `src/nfsource.rs`（新檔，空檔已建好）
- `src/netflix.rs`
- `src/msl.rs`（只改 HTTP 逾時，見設計決定 3）
- `src/player.rs`（只改 signal handler，見設計決定 4）

需要改 Scope 以外的檔案時，先在 Reply 區寫理由並通知 lead，不要自己改。新增相依套件時，在 Reply 區列出名稱與版本。

**Acceptance Criteria:**
1. `nfsource` 單元測試（假 manifest）：
   - 正常：2 條影片解析度中選對的那一條；`max_height=720` 時選 720p；3 條音軌（1 條 ASSISTIVE 被排除，1 條沒有 heaac 被略過）；`default_audio` 指向 `isNative`；字幕 `forced` 正確；`sidx` 有與沒有兩種情況。
   - 錯誤：沒有 `video_tracks`、沒有 H.264、沒有任何可用音軌、`urls` 是空陣列、數字欄位是字串。都回傳錯誤，不 panic。
2. `pick_streams` 回歸：用同一份假 manifest，比對改前與改後的 `Prepared`（影片網址、fps、音訊網址、字幕網址）和兩行 stderr 完全相同。寫成單元測試。
3. 逾時：用本機的 `std::net::TcpListener` 接受連線但不回應。測試時把讀取逾時縮短成 1 s（用參數傳入，不用環境變數），`http_post` 在 1 s ± 0.5 s 內回傳逾時錯誤，訊息包含請求名稱。寫成單元測試。正式的逾時值（連線 10 s、讀取 20 s）寫成常數。
4. Ctrl-C：`interrupted()` 的狀態轉換寫成單元測試。實際 Netflix 流程由 qa 驗收（下面「qa 驗收」）。
5. `cargo build --release`、`cargo test` 全部通過。`cargo clippy --lib --bin nfplay --bin nfview`：本任務改的檔案沒有新警告。
6. 回歸（不碰 Netflix）：`~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 20`，結束碼 0，統計行正常。

**qa 驗收（合併後，經 lead 租約，swe 不執行）:**
- `nfplay probe 81205851`：輸出的 `video ... | audio ...`、`subtitles ...` 兩行和合併前相同。
- `nfplay` 播 81205851，在 `license ok` 出現後、畫面出現前按 1 次 Ctrl-C：印 `interrupted before playback` 與 `license released`，結束碼 130，沒有 core。
- 播放中按 q：印 `license released`（DEF-EXIT-SEGV 條件 2）。

**測試規則:**
- 開視窗或會出聲的指令一律加主 tree 的字首 `~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh`。聲音會送到不出聲的 `nfnull`。不要用 worktree 內的 `tools/headless.sh`，不要自己設 `WAYLAND_DISPLAY`。
- 禁止 `xdotool`、`ydotool`、`/dev/uinput`、KWin script。不截圖。

**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/netflix.rs`、`src/msl.rs`、`src/player.rs`、`src/seek_index.rs`（`load` 的 `sidx_range` 參數）、`docs/player/msl.md`、`handoff/DEF-CTRLC-UAF-review.md`（建議 2）。
3. 查證 manifest 的 sidx 欄位名稱與單位，寫在 Reply 區，附來源。
4. 實作設計決定 1～4，執行驗收條件 1～6，輸出貼到 Reply 區。
5. commit：`git commit -m "G7-NET: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "G7-NET 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G7-NET.md"`。

**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/G7-NET-swe-13/netflix-linux-poc && cargo test --lib nfsource`

## Reply

**狀態：** 完成。commit `3e201bd`（分支 G7-NET）。只改 Scope 內 4 個檔。沒有新增相依套件。沒有送任何請求到 Netflix。

### sidx 欄位查證（步驟 3）

- 欄位：串流物件的 `sidx.offset`、`sidx.size`，單位都是位元組。`offset` 是 sidx box 在檔案中的起點，`size` 是 box 長度。init segment 是 `0 .. offset-1`。
- 來源：plugin.video.netflix `resources/lib/services/nfsession/msl/converter.py:129-146`（commit 7accc24）：`indexRange = offset-(offset+size)`、`Initialization range = 0-(offset-1)`。`docs/player/msl.md:627` 相同。影片與音訊串流都有（`converter.py:262-263`、`:322-323` 都呼叫 `_add_segment_base`；`msl.md:629`）。
- 對應 `seek_index::load(agent, url, sidx_range: Option<(u64, u32)>)` 的 `(offset, size)`，直接傳入。manifest 沒有 `sidx` 時是 `None`。

### 實作

1. `src/nfsource.rs`：照設計決定 1 的 struct 與 `from_manifest`。每個欄位的 doc comment 註明 `msl.md` 與 `converter.py` 行號。
   - 錯誤訊息只寫欄位位置（例如 `video stream 2: urls is empty`），不含網址。struct 刻意不 derive `Debug`，避免 `{:?}` 印出網址。
   - 數字欄位型別不對、`urls` 空陣列、`sidx` 欄位型別不對都回傳錯誤。只檢查候選串流（H.264 影片、heaac 音訊），其他串流不檢查。
   - `framerate_*` 缺漏時用 24000/1001（沿用舊 `pick_streams` 的預設）。`timedtexttracks` 缺漏時字幕清單是空的（舊行為）。
   - `name`：取 `languageDescription`，沒有時用 `lang`。**不確定**：這個欄位不在 `msl.md` 與附加元件原始碼中，請 qa 實測時確認。只影響顯示名稱，不影響選軌。
2. `src/netflix.rs`：
   - `pick_streams` 改成 `prepare()`（呼叫 `nfsource::from_manifest`，回傳 `Prepared` 與兩行 stderr）＋印出。`NFPLAY_MAX_HEIGHT`、`NFPLAY_SUB_LANG` 行為不變。
   - `negotiate` 回傳 `Negotiated { manifest, release: Option<Release>, xid }`。`Release` 移除 `xid` 欄位，release 改用 `Negotiated.xid`（同一個值）。
   - 和舊選法的差異（只在異常 manifest 出現）：舊版在 native 音軌沒有 heaac 時直接失敗；新版改用第 0 條可用音軌。舊版取第一條同語言字幕軌，那條沒有 webvtt 時就是 not available；新版跳過沒有 webvtt 的軌。
3. `src/msl.rs`：`HTTP_CONNECT_TIMEOUT` = 10 s、`HTTP_READ_TIMEOUT` = 20 s（常數）。寫入逾時也用 20 s。`http_post` 收 `&ureq::Agent` 與請求名稱；agent 存在 `Msl` 內（新增私有欄位 `agent`，沒動 `Site`、`Cookies`）。`Site::fetch` 也用有逾時的 agent，名稱 `site`。錯誤格式：`<名稱> request timed out: ...`、`<名稱> request failed: ...`、`<名稱> request: HTTP <code>: ...`。注意：ureq 的錯誤文字含請求網址（MSL 端點與查詢參數，無 cookie），和改前相同。
4. `src/player.rs`：
   - `install_signal_handler` 改 `pub`。狀態移到 `SignalState { pending, started, interrupted }`，handler 與 `play` 都在持有 `SIGNAL_MPV` 鎖時改它。
   - `interrupted()`：mpv 開始前按過 Ctrl-C 時為 true。播放結束後（release 期間）按 Ctrl-C 不會讓它變 true。
   - 補洞：`netflix::play` 檢查 `interrupted()` 之後、`player::play` 登錄 mpv 之前按 Ctrl-C，`player::play` 在登錄時發現已中斷，直接回傳 `Ok(())` 不播放。`netflix::play` 播放後再檢查一次，所以這種情況也印 `interrupted before playback` 並結束碼 130。
   - 第 2 次 Ctrl-C（沒有 mpv 時）仍是 `_exit(130)`。播放中 Ctrl-C 仍送 `quit`。
   - `netflix::play` 一開始就安裝 handler（在 `Site::fetch` 與 `spawn_cdm` 之前）。中斷時：release → `h.shutdown()`（join CDM 執行緒）→ `std::process::exit(130)`。CDM 已銷毀才 exit，不會觸發 DEF-EXIT-SEGV。沒有改 `src/bin/nfplay.rs`。

### 驗收輸出

1＋2＋4（單元測試）：
```
$ cargo test --lib nfsource
test nfsource::tests::error_not_object ... ok
test nfsource::tests::error_no_h264 ... ok
test nfsource::tests::default_audio_without_native_is_first ... ok
test nfsource::tests::error_no_usable_audio ... ok
test nfsource::tests::error_no_video_tracks ... ok
test nfsource::tests::audio_tracks_and_default ... ok
test nfsource::tests::max_height_720 ... ok
test nfsource::tests::error_empty_urls ... ok
test nfsource::tests::picks_highest_h264_matching_drm ... ok
test nfsource::tests::subtitles ... ok
test nfsource::tests::error_number_as_string ... ok
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 58 filtered out; finished in 0.00s
```
- `pick_streams` 回歸：測試內保留 main 958706d 的舊 `pick_streams`（改成回傳兩行），4 組（max_h None/720/540 × 語言 zh-Hant/de/fr）比對 `Prepared` 全部欄位與兩行字串完全相同：
```
None zh-Hant: video playready-h264hpl40-dash 1920x1080 4500 kbps | audio en heaac-2hq-dash 128 kbps / subtitles zh-Hant: found
Some(720) zh-Hant: video playready-h264mpl31-dash 1280x720 2500 kbps | audio en heaac-2hq-dash 128 kbps / subtitles zh-Hant: found
Some(540) de: video playready-h264mpl30-dash 960x540 1000 kbps | audio en heaac-2hq-dash 128 kbps / subtitles de: not available
None fr: video playready-h264hpl40-dash 1920x1080 4500 kbps | audio en heaac-2hq-dash 128 kbps / subtitles fr: not available
test netflix::tests::pick_streams_regression ... ok
```
3（逾時，讀取逾時用參數設 1 s）：
```
elapsed 1.042505802s: manifest request timed out: http://127.0.0.1:34169/msl: Network Error: Network Error: Error encountered in the status line: timed out reading response
test msl::tests::http_post_read_timeout_names_request ... ok
test msl::tests::production_timeouts ... ok
test player::tests::ctrl_c_during_and_after_playback ... ok
test player::tests::ctrl_c_before_playback ... ok
```
5：
```
$ cargo build --release
    Finished `release` profile [optimized] target(s) in 9.98s
$ cargo test
test result: ok. 70 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.00s
```
（另一個 test result 是 0 tests 的 bin/doc。）`cargo clippy --lib --bin nfplay --bin nfview`：改的 4 個檔剩下的警告都在既有程式碼（`msl.rs:137`、`netflix.rs:57`、`netflix.rs:130`、`player.rs:153`、`:193`、`:436` 附近的 `if let Err(e) = res`），本任務新增的程式碼沒有警告。`player.rs:153` 的 unused `mut` 是既有警告。

6：
```
$ ~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 20
exit=0
frames: shown=481 dropped=0 (0.00%) span=20.03s avg_fps=23.96
sync (pts - clock, after 1 s): n=457 mean=-1.0ms p95|err|=3.3ms max|err|=15.5ms; startup max|err|=14.0ms; checkpoints=4 max|err|=3.1ms
cdm: nonmono=0 decode_errors=0
```

commit：
```
commit 3e201bdc877f834453115d83fbd83f812e178cca
    G7-NET: nfsource manifest parser, MSL HTTP timeouts, negotiate xid, Ctrl-C before playback releases license

 src/msl.rs      | 103 +++++++++++--
 src/netflix.rs  | 195 ++++++++++++++++--------
 src/nfsource.rs | 454 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/player.rs   | 111 ++++++++++++--
 4 files changed, 774 insertions(+), 89 deletions(-)
```

### 給 qa 的補充
- 中斷時的 handler 提示仍是 `[nfplay] finishing license release; press Ctrl-C again to quit now`，接著印 `interrupted before playback`、`license released`，結束碼 130。
- 附加元件原始碼放在 swe-13 scratchpad 的獨立目錄（commit 7accc24），只讀，沒有執行，沒有進 repo。
