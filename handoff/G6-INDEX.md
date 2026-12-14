**Task ID:** G6-INDEX
**Assignee:** swe-9
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G6-INDEX-swe-9/netflix-linux-poc（分支 G6-INDEX）
**基底:** main（含 G5-FIX）。目標 v0.2.0。review PASS 後等 v0.1.0 切線才合併（AGENTS.md「角色」下方的規則）。
**Background:** `docs/gui/plan.md` 的 G6（跳轉）拆成兩段：本任務 G6-INDEX 做「時間 → 位元組位置」索引與 HTTP Range 下載，不碰 engine 與 ui；下一段 G6-SEEK 用它在 engine 與 ui 實作跳轉、切換音軌。設計見 `docs/gui/spec.md`「跳轉」第 1、2 步。本任務同時處理兩項技術債：TD-FRAGSAMPLE-DUR、TD-TESTAUDIO-BOXES，以及 G5-FIX review 的建議 5、6（mp4 解析對網路輸入的邊界檢查）。

**設計決定（lead）:**
1. 新模組 `src/seek_index.rs`（lead 建空檔與 `pub mod`）：
   - `pub struct Fragment { pub start: i64, pub dur: i64, pub offset: u64, pub size: u32 }`（`start`、`dur` 的單位是串流 timescale）。
   - `pub struct SegIndex { pub timescale: u32, pub fragments: Vec<Fragment> }`，`pub fn locate(&self, t_secs: f64) -> usize`（回傳包含 t 的 fragment；t 超出範圍時夾到第一個或最後一個）。
   - `pub fn parse_sidx(sidx: &[u8], sidx_end_offset: u64) -> Result<SegIndex>`：支援 version 0 與 1。`reference_type = 1`（指向另一個 sidx）回傳錯誤。`first_offset` 從 sidx box 結束位置起算。
   - `pub fn load(agent, url, sidx_range: Option<(u64, u32)>) -> Result<(Vec<u8> /* ftyp+moov */, SegIndex)>`：有 `sidx_range`（G7 由 Netflix manifest 提供）時直接 Range 取 sidx；沒有時用 Range 讀檔頭（先 64 KiB，不夠就加倍，上限 4 MiB），找出 ftyp、moov、sidx。
   - `pub fn open_from(agent, url, index: &SegIndex, frag: usize) -> Result<impl Read>`：`Range: bytes=<offset>-`。伺服器回 200（不支援 Range）時回傳錯誤，不要整檔下載。
   - 用 `testcontent::agent()`（G5-FIX 已有逾時設定）。
2. TD-FRAGSAMPLE-DUR：`mp4::FragSample` 加 `dur` 欄位（trun 的 sample_duration，沒有時用 tfhd default）。`test_audio.rs` 改用它，刪掉自己寫的 trun 解析與 `boxes()`（TD-TESTAUDIO-BOXES 一起解決）。`test_audio` 的輸出數字（樣本數、PCM 長度、音軌長度）必須和改前相同。
3. G5-FIX review 建議 5：`mp4::read_box` 遇到 size 0（到檔尾）時，讀取加 512 MiB 上限（`take`）。
4. G5-FIX review 建議 6：`mp4.rs` 中讀 box 內欄位的位置（`frma`、`tenc`、`avc1`、`esds` 等）都先對照 box 結束位置，用 `get()` 或先檢查長度。超出時回傳錯誤，不 panic。
5. 測試指令 `nfview test-index <video|audio> [n]`（lead 建空檔與清單項目）：對 Sintel 的影片（`VIDEO_1080P`）或音訊（`AUDIO_EN`）建索引，印出 fragment 數、總長、前 3 個與最後 1 個 fragment；再隨機挑 n 個（預設 10，固定亂數種子）fragment，用 `open_from` 下載該 fragment 的 moof，解析 `tfdt`，比對 `tfdt == Fragment.start`。不經 CDM，不解密，不開視窗。

**Scope:**
- `src/seek_index.rs`（新檔，空檔已建好）
- `src/mp4.rs`（設計決定 2、3、4）
- `src/bin/nfview/commands/test_audio.rs`（設計決定 2）
- `src/bin/nfview/commands/test_index.rs`（新檔，空檔與清單項目已建好）

**Acceptance Criteria:**
1. `nfview test-index video` 與 `nfview test-index audio`：fragment 數；所有 `dur` 加總 ÷ timescale 與 `mehd`（或 `mvhd`）總長相差小於 1 個 fragment；10 個隨機 fragment 的 `tfdt` 全部相符；每個 Range 請求回應 206。貼出輸出。
2. 單元測試：`parse_sidx` 的 version 0、version 1、`reference_type = 1`、box 被截斷；`locate` 的片頭前、片尾後、邊界、中間；`read_box` size 0 的上限；`frma`／`tenc`／`avc1` 欄位越界回傳錯誤。`cargo test` 全部通過。
3. `nfview test-audio 20` 與改前 main 的輸出比對：`samples=`、`pcm=`、`track=` 三個數字相同。音訊不需要開視窗，不用 headless.sh。貼出兩次輸出。
4. `test-play` 回歸（`mp4.rs` 有改）：`/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 30`，貼出統計行與結束碼 0。
5. `cargo clippy --lib --bin nfview`：本任務改的檔案沒有新警告。

**測試規則:** 開視窗的指令一律加 `tools/headless.sh` 前綴（主 tree 的絕對路徑，見上）。禁止 `xdotool`、`ydotool`、`/dev/uinput`、KWin script。不截圖。

**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `docs/gui/spec.md`「跳轉」、`src/mp4.rs`、`src/testcontent.rs`、`test_audio.rs`、`handoff/G5-FIX-review.md`（建議 5、6）。
3. 先跑一次改前的 `nfview test-audio 20`，存下輸出。
4. 實作設計決定 1～5，`cargo build --release --bin nfview`、`cargo test`，執行驗收條件 1～5，輸出貼到 Reply 區。
5. commit：`git commit -m "G6-INDEX: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "G6-INDEX 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G6-INDEX.md"`。

**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G6-INDEX-swe-9/netflix-linux-poc && cargo run --release --bin nfview -- test-index video`

## Reply
