**Task ID:** G4-SUBS
**Assignee:** swe-3
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G4-SUBS-swe-3/netflix-linux-poc（分支 G4-SUBS）
**Background:** `docs/gui/plan.md` 的 G4 前半：WebVTT 解析與依時間取字幕。繪製在 G5 做，本任務不碰 GUI。設計見 `docs/gui/spec.md`「字幕」。最後要能吃 Netflix 的 `webvtt-lssdh-ios8`，但本任務只用 Sintel 的公開字幕與自己寫的測試字串驗證。
**Scope:**
- `src/subs.rs`：API 建議如下，可調整，但要在 Reply 區寫出最後的 API。
  - `pub struct Span { pub text: String, pub italic: bool, pub bold: bool }`
  - `pub struct Cue { pub start: f64, pub end: f64, pub lines: Vec<Vec<Span>>, pub line: Option<f32>, pub position: Option<f32>, pub align: Option<String> }`（line、position 是百分比）
  - `pub struct Track { cues: Vec<Cue> }`，`pub fn parse(text: &str) -> anyhow::Result<Track>`，`pub fn at(&self, t: f64) -> Vec<&Cue>`（依 start 排序後用二分搜尋，重疊的字幕都回傳）。
- `src/subs/tests.rs`：單元測試。`src/subs.rs` 內只寫 `#[cfg(test)] mod tests;`。
- `src/bin/nfview/commands/test_subs.rs`
**Acceptance Criteria:**
1. 解析：BOM、`WEBVTT` 標頭、`X-TIMESTAMP-MAP`、`NOTE` 與 `STYLE` 區塊、有或沒有 cue id、`mm:ss.ttt` 與 `hh:mm:ss.ttt`、cue 設定（`line:`、`position:`、`align:`）、`<i>` `<b>` 標記（巢狀也要正確）、其他標記（例如 `<c.xxx>`、`<v name>`）去掉只留文字、HTML entity（`&amp;` `&lt;` `&gt;` `&lrm;` `&rlm;` `&nbsp;`）、CRLF。
2. `cargo test --lib subs` 全部通過，每一項條件 1 至少一個測試，`at()` 至少測：區間前、區間內、邊界、重疊、區間後。
3. `nfview test-subs <lang>` 從 `testcontent::DASH_MPD` 找出 Sintel 的字幕 URL（text AdaptationSet），下載、解析，印出字幕總數與前 5 則（時間 + 文字）。人工比對原始檔，時間一致。沒有指定的語言時列出可用語言。
**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. 用 curl 抓 `https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/dash.mpd`，找出字幕 AdaptationSet 與 URL，抓一個字幕檔看格式。
3. 寫 `src/subs.rs` 與 `src/subs/tests.rs`，`cargo test --lib subs`，輸出貼到 Reply 區。
4. 寫 `test_subs.rs`（URL 用簡單字串搜尋或 regex 從 mpd 取，不要加 XML 套件），`cargo build --release --bin nfview`，執行驗收條件 3，輸出貼到 Reply 區。
5. commit：`git commit -m "G4-SUBS: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p2 "G4-SUBS 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-SUBS.md"`。
**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G4-SUBS-swe-3/netflix-linux-poc && cargo run --release --bin nfview -- test-subs`

## Reply

**狀態：** 完成。commit `37bc91f`（分支 G4-SUBS）。沒有改 Scope 以外的檔案。沒有新增相依套件（`regex`、`ureq` 已在 Cargo.toml）。

### 最後的 API（`src/subs.rs`）

```rust
pub struct Span { pub text: String, pub italic: bool, pub bold: bool }
pub struct Cue {
    pub start: f64, pub end: f64,              // 秒
    pub lines: Vec<Vec<Span>>,                 // 每行一組 span
    pub line: Option<f32>, pub position: Option<f32>, // 百分比 0..100
    pub align: Option<String>,                 // align: 的原始值
}
pub struct Track { /* cues（依 start 排序）, max_dur */ }
impl Track {
    pub fn cues(&self) -> &[Cue];
    pub fn at(&self, t: f64) -> Vec<&Cue>;     // start <= t < end，重疊全回傳，依 start 排序
}
pub fn parse(text: &str) -> anyhow::Result<Track>;
```

與交接單建議的差異：
- `Track` 多一個私有欄位 `max_dur`（最長 cue 長度）。`at()` 先用二分搜尋找 start <= t 的上界，再用 `t - max_dur` 找下界。區間內的 cue 才逐一比對 end。這樣長 cue 跨過很多短 cue 時也找得到（有測試 `at_long_cue_spanning_many`）。
- 多一個 `cues()` 給 G5 與 test-subs 列出全部 cue。

行為說明：
- 沒有 `WEBVTT` 標頭時回傳 Err。時間格式錯誤的 cue 會略過，不讓整個檔失敗。
- 標頭區塊（含 `X-TIMESTAMP-MAP`）整塊略過，**不套用時間偏移**。HLS 分段字幕才需要偏移。Netflix 單檔 `webvtt-lssdh-ios8` 如果時間和網頁版差固定秒數，再看 `X-TIMESTAMP-MAP` 的值決定要不要套用。這點要 lead 用 Netflix 實測確認。
- `line:`、`position:` 只接受百分比。Netflix 的 `84.67%,end` 格式會去掉逗號後段。`line:-1` 這種行號值回傳 None。
- `<i>`、`<b>` 用計數器處理巢狀，樣式狀態跨行延續。其他標記（`<c.x>`、`<v name>`、`<u>`、`<ruby>`、時間標記）去掉，文字保留。沒有 `>` 的 `<` 當成文字。
- entity：`&amp; &lt; &gt; &quot; &apos; &nbsp; &lrm; &rlm;` 與 `&#N;`、`&#xH;`。`&lrm;` `&rlm;` 解成 U+200E、U+200F，`&nbsp;` 解成 U+00A0。G5 繪製時如果字型顯示成方框，要在繪製端濾掉。不認得的 entity 保留原字。

### 條件 1、2：`cargo test --lib subs`

```
running 25 tests
test subs::tests::at_boundaries ... ok
test subs::tests::at_before ... ok
test subs::tests::at_gap_and_after ... ok
test subs::tests::at_inside ... ok
test subs::tests::bad_timestamp_cue_skipped ... ok
test subs::tests::at_overlap ... ok
test subs::tests::bom ... ok
test subs::tests::crlf_and_cr ... ok
test subs::tests::cue_id_optional ... ok
test subs::tests::empty_track_at ... ok
test subs::tests::cue_settings ... ok
test subs::tests::at_long_cue_spanning_many ... ok
test subs::tests::entities ... ok
test subs::tests::header_required ... ok
test subs::tests::italic_bold ... ok
test subs::tests::multiline_text ... ok
test subs::tests::multiple_blank_lines_between_blocks ... ok
test subs::tests::nested_italic_bold ... ok
test subs::tests::note_and_style_blocks_skipped ... ok
test subs::tests::other_tags_stripped ... ok
test subs::tests::sorted_by_start ... ok
test subs::tests::style_carries_across_lines ... ok
test subs::tests::timestamp_formats ... ok
test subs::tests::unclosed_tag_kept_as_text ... ok
test subs::tests::x_timestamp_map_header ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

條件 1 對照：BOM→`bom`；標頭→`header_required`；X-TIMESTAMP-MAP→`x_timestamp_map_header`；NOTE/STYLE（含 REGION）→`note_and_style_blocks_skipped`；cue id→`cue_id_optional`；兩種時間格式→`timestamp_formats`；cue 設定→`cue_settings`；`<i>` `<b>`→`italic_bold`、`nested_italic_bold`、`style_carries_across_lines`；其他標記→`other_tags_stripped`；entity→`entities`；CRLF→`crlf_and_cr`。
`at()`：區間前→`at_before`；區間內→`at_inside`；邊界→`at_boundaries`；重疊→`at_overlap`；區間後→`at_gap_and_after`。

`cargo clippy --lib --bin nfview`：subs 與 test_subs 沒有警告（剩下的警告在 player.rs、mp4.rs，不在本任務範圍）。

### 條件 3：`nfview test-subs`

```
$ cargo build --release --bin nfview
    Finished `release` profile [optimized] target(s) in 10.09s
$ ./target/release/nfview test-subs
available languages: nl en fr de it pl pt ru es vi
$ ./target/release/nfview test-subs en
url: https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/s-eng.webvtt
cues: 26
00:01:47.250 --> 00:01:49.220  This blade has a dark past.
00:01:51.800 --> 00:01:55.800  It has shed much innocent blood.
00:01:58.000 --> 00:02:01.450  You're a fool for traveling alone, / so completely unprepared.
00:02:01.750 --> 00:02:04.800  You're lucky your blood's still flowing.
00:02:05.250 --> 00:02:06.300  Thank you.
$ ./target/release/nfview test-subs xx
available languages: nl en fr de it pl pt ru es vi
Error: no subtitle track for language: xx     (exit=1)
```

人工比對原始檔 `s-eng.webvtt`（curl 下載）：前 5 則時間與文字一致（原檔 `01:47.250 --> 01:49.220` 等）。`rg -c -- '-->' s-eng.webvtt` 輸出 26，與 cues 數一致。`ru` 也測過，cues: 26，第一則 `00:01:47.250 --> 00:01:50.880  О! Это копьё с темным прошлым.`，與原檔一致。

### `git log -1 --stat`

```
commit 37bc91f8c1b6d330821ba6ff52a4fa1c189b6ea4
Author: Wusung Peng
Date:   Mon Dec 14 02:22:06 2026 +0800

    G4-SUBS: WebVTT parser with styled spans, cue settings and time lookup; nfview test-subs

 src/bin/nfview/commands/test_subs.rs |  52 +++++++-
 src/subs.rs                          | 239 +++++++++++++++++++++++++++++++++++
 src/subs/tests.rs                    | 218 ++++++++++++++++++++++++++++++++
 3 files changed, 507 insertions(+), 2 deletions(-)
```
