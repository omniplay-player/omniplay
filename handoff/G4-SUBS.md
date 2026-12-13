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
