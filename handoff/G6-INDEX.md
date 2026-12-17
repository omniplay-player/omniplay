**Task ID:** G6-INDEX
**Assignee:** swe-9
**Worktree:** ~/Projects/netflix-linux-poc/wt/G6-INDEX-swe-9/netflix-linux-poc（分支 G6-INDEX）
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
4. `test-play` 回歸（`mp4.rs` 有改）：`~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 30`，貼出統計行與結束碼 0。
5. `cargo clippy --lib --bin nfview`：本任務改的檔案沒有新警告。

**【規則更新 2026-12-14】聲音:** 測試聲音不可從使用者喇叭播出。驗收條件 3 的 `test-audio` 會出聲，**也要加主 tree 的 `~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh` 字首**（取代上面「不用 headless.sh」的說法）。只用主 tree 的 headless.sh，worktree 內的舊版不導聲音。它把聲音送到不出聲的 null sink `nfnull`。不要自己設 `WAYLAND_DISPLAY`。
**測試規則:** 開視窗的指令一律加 `tools/headless.sh` 前綴（主 tree 的絕對路徑，見上）。禁止 `xdotool`、`ydotool`、`/dev/uinput`、KWin script。不截圖。

**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `docs/gui/spec.md`「跳轉」、`src/mp4.rs`、`src/testcontent.rs`、`test_audio.rs`、`handoff/G5-FIX-review.md`（建議 5、6）。
3. 先跑一次改前的 `nfview test-audio 20`，存下輸出。
4. 實作設計決定 1～5，`cargo build --release --bin nfview`、`cargo test`，執行驗收條件 1～5，輸出貼到 Reply 區。
5. commit：`git commit -m "G6-INDEX: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "G6-INDEX 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G6-INDEX.md"`。

**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/G6-INDEX-swe-9/netflix-linux-poc && cargo run --release --bin nfview -- test-index video`

## Reply

**狀態：** 完成（swe-9）。commit `138f8cf`（分支 G6-INDEX）。只改 Scope 內 4 個檔案，沒有新增相依套件（`rand 0.8` 已在 Cargo.toml）。

### 實作摘要

- `src/seek_index.rs`：`Fragment`、`SegIndex`（`locate`、`duration_secs`）、`parse_sidx`（v0／v1；`reference_type = 1`、截斷、版本不明、0 個 reference、offset 溢位都回傳錯誤）、`load`、`open_from`。
  - Range 請求一律檢查 206，並檢查 `Content-Range` 從要求的位置開始。回 200 時不讀 body，直接回傳錯誤。
  - `load(None)`：先讀 64 KiB，不夠就加倍，上限 4 MiB。先遇到 moof／mdat 而沒有 sidx 時回傳錯誤。
  - `load(Some((off, size)))`：一次讀 0～sidx 結束，並檢查該位置的 box 是 `size` 位元組的 sidx。
  - `range_requests()`：回傳本程序收到 206 的 Range 請求數，給測試輸出用。
- `src/mp4.rs`：
  - 設計決定 2：`FragSample.dur`。
  - 設計決定 3：`read_box` 讀 size 0 的 box 時，用 `take(MAX_BOX + 1)` 讀取，超過 512 MiB 回傳錯誤。上限可由內部的 `read_box_max` 設定，方便測試。
  - 設計決定 4：新增 `field`／`u8_in`／`u16_in`／`u32_in`／`u64_in`，每次讀取都對照 box 結束位置。範圍涵蓋 frma、schm、tenc（含 IV size > 16、const IV 長度）、mdhd、avc1、esds（含 descriptor 長度）、tfhd、tfdt、trun（含負的 data offset、count 大於 fragment）、senc／PIFF uuid、`dump` 的 uuid、`avcc_annexb`（參數集被截斷時停在最後一組完整的，不 panic）。
  - 新增 `moof_tfdt()`、`movie_duration()`（優先用 mehd，沒有時用 mvhd）供 test-index 使用，G6-SEEK 也用得到。
- `test_audio.rs`：改用 `s.dur`，刪掉 `be32`、`boxes()`、`trun_durations()`。
- `test_index.rs`：依設計決定 5 實作。每個抽到的 fragment 額外檢查兩件事：從 offset 讀到的第一個 box 是 moof，且 moof 大小加 mdat 大小等於 `Fragment.size`。亂數種子是固定值 `0x5EE6`。

### 驗收條件 1：test-index（不出聲、不開視窗）

```
$ ./target/release/nfview test-index video; echo exit=$?
video: init=1245 bytes timescale=12288 fragments=222 total=888.000s load=679ms
  #0: start=0.000s dur=4.000s offset=3941 size=5980223
  #1: start=4.000s dur=4.000s offset=5984164 size=3693140
  #2: start=8.000s dur=4.000s offset=9677304 size=1641223
  ...
  #221: start=884.000s dur=4.000s offset=523828824 size=30759
duration: index=888.000s movie=888.000s diff=0.000s max_fragment=4.000s ok
  #2: offset=9677304 start=98304 tfdt=98304 moof+mdat=1641223 size=1641223 ok
  #22: offset=49311860 start=1081344 tfdt=1081344 moof+mdat=1505427 size=1505427 ok
  #31: offset=72004077 start=1523712 tfdt=1523712 moof+mdat=1826138 size=1826138 ok
  #55: offset=133637254 start=2703360 tfdt=2703360 moof+mdat=1562433 size=1562433 ok
  #93: offset=208351477 start=4571136 tfdt=4571136 moof+mdat=1645110 size=1645110 ok
  #94: offset=209996587 start=4620288 tfdt=4620288 moof+mdat=3674994 size=3674994 ok
  #123: offset=274267467 start=6045696 tfdt=6045696 moof+mdat=1236335 size=1236335 ok
  #157: offset=353843769 start=7716864 tfdt=7716864 moof+mdat=1275939 size=1275939 ok
  #165: offset=368721032 start=8110080 tfdt=8110080 moof+mdat=2471865 size=2471865 ok
  #167: offset=373511354 start=8208384 tfdt=8208384 moof+mdat=1895444 size=1895444 ok
tfdt: 10/10 match; range requests: 11 (all 206)
exit=0

$ ./target/release/nfview test-index audio; echo exit=$?
audio: init=1079 bytes timescale=48000 fragments=223 total=888.053s load=680ms
  #0: start=0.000s dur=4.011s offset=3787 size=65455
  #1: start=4.011s dur=3.989s offset=69242 size=65853
  #2: start=8.000s dur=4.011s offset=135095 size=65158
  ...
  #222: start=888.000s dur=0.053s offset=15042123 size=603
duration: index=888.053s movie=888.053s diff=0.000s max_fragment=4.011s ok
  #2: offset=135095 start=384000 tfdt=384000 moof+mdat=65158 size=65158 ok
  #22: offset=1463560 start=4224000 tfdt=4224000 moof+mdat=66698 size=66698 ok
  #31: offset=2062415 start=5952512 tfdt=5952512 moof+mdat=66419 size=66419 ok
  #41: offset=2741389 start=7872512 tfdt=7872512 moof+mdat=69286 size=69286 ok
  #56: offset=3770082 start=10752000 tfdt=10752000 moof+mdat=68007 size=68007 ok
  #124: offset=8404147 start=23808000 tfdt=23808000 moof+mdat=70254 size=70254 ok
  #158: offset=10708362 start=30336000 tfdt=30336000 moof+mdat=66699 size=66699 ok
  #166: offset=11240642 start=31872000 tfdt=31872000 moof+mdat=66700 size=66700 ok
  #169: offset=11440374 start=32448512 tfdt=32448512 moof+mdat=66569 size=66569 ok
  #222: offset=15042123 start=42624000 tfdt=42624000 moof+mdat=603 size=603 ok
tfdt: 10/10 match; range requests: 11 (all 206)
exit=0
```

Range 請求共 11 次：`load` 1 次（64 KiB 內已有 ftyp、moov、sidx），加上 10 次 `open_from`。非 206 的回應會讓指令以錯誤結束，所以 11 次全部是 206。`movie` 取自 mehd。

### 驗收條件 2：cargo test

```
$ cargo test
test result: ok. 54 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s
（另 3 組 0 tests，ok）
```
本任務新增的測試：
- `seek_index::tests::parse_sidx_v0`
- `seek_index::tests::parse_sidx_v1`
- `seek_index::tests::parse_sidx_errors`：reference_type 1、逐位元組截斷、count 大於 box、非 sidx、版本 2、0 個 reference、offset 溢位。
- `seek_index::tests::locate_cases`：片頭前、片尾後、邊界、中間、空索引。
- `seek_index::tests::top_boxes_and_init`
- `mp4::tests::read_box_size0_limit`：無限串流、剛好等於上限、超過上限 1 位元組。
- `mp4::tests::box_fields_out_of_bounds`：frma、schm、tenc（KID 截斷、const IV 越界、IV size 17）、avc1、mdhd、esds、avcC。
- `mp4::tests::fragment_fields_out_of_bounds`：tfhd、trun、負的 data offset、tfdt。
- `mp4::tests::movie_duration_mehd_mvhd`

### 驗收條件 3：test-audio 20，改前與改後

**注意：** 改前一次、改後第一次執行時，我還沒收到「規則更新」，當時沒有加 headless.sh。這兩次的聲音各約 20 秒，從使用者喇叭播出。收到規則更新後，改後版本已用主 tree 的 headless.sh 重跑（聲音送到 nfnull），數字相同。

改前（main 基底 `f78e259`，沒有加 headless.sh）：
```
audio: asc=[11, 90, 56, e5, 00] timescale=48000 scheme=cenc
samples=938 pcm=20.0107s track=20.0107s diff=+0.00ms (+0 frames @48k) played=19.9788s
level: peak=0.925 rms=0.0372 (0 = silence)
clock: max |Pcm::clock() - wall| = 0.3ms over 19 samples
```
改後（`~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-audio 20`，exit=0）：
```
audio: asc=[11, 90, 56, e5, 00] timescale=48000 scheme=cenc
samples=938 pcm=20.0107s track=20.0107s diff=+0.00ms (+0 frames @48k) played=19.9894s
level: peak=0.925 rms=0.0372 (0 = silence)
clock: max |Pcm::clock() - wall| = 0.9ms over 19 samples
```
`samples=938`、`pcm=20.0107s`、`track=20.0107s` 三個數字相同。

### 驗收條件 4：test-play 30 回歸

`~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 30` → `play_exit=0`
```
frames: shown=721 dropped=0 (0.00%) span=30.03s avg_fps=23.98
sync (pts - clock, after 1 s): n=697 mean=-0.9ms p95|err|=2.2ms max|err|=33.5ms; startup max|err|=2.5ms; checkpoints=6 max|err|=1.5ms
clock: audio; output latency=21.3ms (cpal timestamp)
audio: peak sent to device=0.925 (limited to 1.0)
queues max: frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s
cdm: nonmono=0 decode_errors=0
```

### 驗收條件 5：clippy

`cargo clippy --lib --bin nfview`：本任務改的 4 個檔案剩 2 個 `collapsible_if` 警告，兩個都是 main 原有的：
- `src/mp4.rs:136`：schi／tenc 的巢狀 if，等於 main 的 `src/mp4.rs:121`。
- `test_audio.rs:72`：`if let Some(l) = limit`，沒有改動。

本任務新增的 2 個 `collapsible_if` 已改成 let-chain。沒有新警告。

### git log -1 --stat

```
commit 138f8cf79cf39a6e4ca9020eac79cae724a98807
Author: wusung <wusung@users.noreply.github.com>
Date:   Mon Dec 14 08:47:47 2026 +0800

    G6-INDEX: seek index (sidx, HTTP Range), FragSample.dur, mp4 bounds checks

 src/bin/nfview/commands/test_audio.rs |  59 +-----
 src/bin/nfview/commands/test_index.rs |  78 +++++++-
 src/mp4.rs                            | 357 +++++++++++++++++++++++++++-------
 src/seek_index.rs                     | 355 +++++++++++++++++++++++++++++++++
 4 files changed, 714 insertions(+), 135 deletions(-)
```

### 給 review／G6-SEEK 的備註

- `open_from` 回傳的 reader 從該 fragment 的 moof 開始，可以直接接 `mp4::read_box`。
- `mp4::fragment_samples` 的行為改變：以前會 panic 或產生錯誤位置的輸入，現在回傳錯誤。正常的 Sintel 輸入結果不變（驗收條件 3、4）。
