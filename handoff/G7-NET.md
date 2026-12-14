**Task ID:** G7-NET
**Assignee:** swe-13
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G7-NET-swe-13/netflix-linux-poc（分支 G7-NET）
**基底:** main 958706d（含 G6-INDEX）。目標 v0.2.0。
**Background:** G7 是「nfview 播 Netflix」。依 lead 意見 26，G7 先拆出不碰 `engine.rs`、`ui.rs` 的一段，就是本任務 G7-NET。G6-SEEK 合併後，再由 G7 本體把它接進 engine。本任務做 4 件事：
- 把 manifest 解析成結構化的串流清單，供 engine 與跳轉使用：全部音軌、字幕軌、每條串流的 sidx 位置。
- MSL 請求加逾時。
- `negotiate` 另外回傳 xid。
- 修正 DEF-CTRLC-UAF review 建議 2：Ctrl-C handler 太晚安裝，取得 license 後、開始播放前按 Ctrl-C，程式會直接結束，license 沒有釋放，可能造成 E123。

**限制（硬界線）:**
- swe 不送任何請求到 Netflix。不執行 `nfplay probe`、`nfplay play`、`nfview` 的 Netflix 指令。不讀 `~/.config/nfplay/`。Netflix 的實測在合併後由 qa 執行（經 lead 的租約）。
- 單元測試用自己編的假 manifest JSON（虛構的 id、`https://example.invalid/...` 網址）。不要把真實的 manifest、網址、key id 存進 repo。
- manifest 欄位名稱的依據：現有 `src/netflix.rs` 的 `pick_streams`、`docs/player/msl.md`、`docs/catalog/api.md`（B0 分支：/home/foxdie/Projects/netflix-linux-poc/wt/B0-swe-11/netflix-linux-poc/docs/catalog/api.md），以及 plugin.video.netflix 的原始碼（只讀，放 scratchpad 的獨立目錄，不執行；commit 用 `7accc24cfbf2bf798c037996119e08e6334d64cb`，和 `docs/player/msl.md` 相同）。每個欄位在 doc comment 註明來源 `檔名:行號`。不複製該專案的程式碼。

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
6. 回歸（不碰 Netflix）：`/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 20`，結束碼 0，統計行正常。

**qa 驗收（合併後，經 lead 租約，swe 不執行）:**
- `nfplay probe 81205851`：輸出的 `video ... | audio ...`、`subtitles ...` 兩行和合併前相同。
- `nfplay` 播 81205851，在 `license ok` 出現後、畫面出現前按 1 次 Ctrl-C：印 `interrupted before playback` 與 `license released`，結束碼 130，沒有 core。
- 播放中按 q：印 `license released`（DEF-EXIT-SEGV 條件 2）。

**測試規則:**
- 開視窗或會出聲的指令一律加主 tree 的字首 `/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh`。聲音會送到不出聲的 `nfnull`。不要用 worktree 內的 `tools/headless.sh`，不要自己設 `WAYLAND_DISPLAY`。
- 禁止 `xdotool`、`ydotool`、`/dev/uinput`、KWin script。不截圖。

**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/netflix.rs`、`src/msl.rs`、`src/player.rs`、`src/seek_index.rs`（`load` 的 `sidx_range` 參數）、`docs/player/msl.md`、`handoff/DEF-CTRLC-UAF-review.md`（建議 2）。
3. 查證 manifest 的 sidx 欄位名稱與單位，寫在 Reply 區，附來源。
4. 實作設計決定 1～4，執行驗收條件 1～6，輸出貼到 Reply 區。
5. commit：`git commit -m "G7-NET: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "G7-NET 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G7-NET.md"`。

**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G7-NET-swe-13/netflix-linux-poc && cargo test --lib nfsource`

## Reply
