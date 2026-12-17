**Task ID:** G4-RENDER
**Assignee:** swe-4
**Worktree:** ~/Projects/netflix-linux-poc/wt/G4-RENDER-swe-4/netflix-linux-poc（分支 G4-RENDER）
**基底:** main 5e3c376（含 G3-VIDEO 的 eframe 0.38.0）。`src/subs_render.rs` 與 `test_subs_render.rs` 的空檔、`lib.rs` 與 `commands/mod.rs` 的清單項目已建好。與 G3-SYNC（swe-5）並行，兩邊的 Scope 不重疊。
**Background:** `docs/gui/plan.md` 的 G4 後半：字幕繪製。G4-SUBS 已提供 `subs::parse`、`Track::at`。本任務做一個不依賴 engine 的字幕繪製模組，和自己的測試指令。接進 `test-play` 由 G5 做。設計見 `docs/gui/spec.md`「字幕」。
Sintel 沒有中文字幕（只有 nl en fr de it pl pt ru es vi）。中文、標記與定位用 repo 內自己寫的測試字幕驗證。

**設計決定（lead）:**
1. 模組 `src/subs_render.rs`（空檔與 `pub mod` 已建好）：
   - `pub fn install_fonts(ctx: &egui::Context) -> FontStatus`：用 `fc-match -f '%{file}:%{index}' 'Noto Sans CJK TC'`（再試 `Noto Sans CJK`）找字型檔，`.ttc` 用 `FontData.index`。另找 Bold 字重，掛在 `FontFamily::Name("subs-bold")`；找不到 Bold 時用 Regular。找不到 CJK 字型時在 stderr 印一行警告，用 egui 預設字型。不新增字型相關套件。
   - `pub fn paint(painter: &egui::Painter, video: egui::Rect, cues: &[&subs::Cue])`：畫在影片區域內，不是整個視窗。
2. 樣式：字高 = 影片區域高度 × 5%。白字，每行加半透明黑底（alpha 約 60%）。不做描邊，描邊要畫多次字，CPU 較高。`<i>` 用 egui 的 italics，`<b>` 用 `subs-bold`。
3. 定位：沒有 `line:` 時，最後一行貼在影片區域底部往上 5%。有 `line:` 時，以百分比定位頂端。`position:` 與 `align:` 決定水平位置，預設置中。多個 cue 同時出現時往上堆疊，不重疊。
4. 繪製前去掉 U+200E、U+200F。U+00A0 當空白。
5. `<ruby>`：`src/subs.rs` 目前把 `<rt>` 的注音文字接在本文後面（G4-SUBS review 建議）。改成丟掉 `<rt>…</rt>` 內的文字，加一個單元測試。
6. 測試字幕：`tests/fixtures/subs/zh-Hant.vtt`，正體中文，至少 12 則。內容要有：`<i>`、`<b>`、巢狀 `<i><b>`、`line:` 頂端字幕、`position:` 偏左與偏右、兩則重疊、兩行字幕、`&lrm;`、`<ruby>`。內容自己寫，不抄任何影片的字幕。

**Scope:**
- `src/subs_render.rs`（新檔）
- `src/subs.rs`、`src/subs/tests.rs`：只改 `<rt>` 處理與它的測試
- `src/bin/nfview/commands/test_subs_render.rs`（空檔與清單項目已建好）
- `tests/fixtures/subs/zh-Hant.vtt`（新檔）

**介面備註:** 影片在視窗中的位置由 `video_out::VideoOut::paint` 依等比例縮放決定，目前沒有對外提供影片矩形。測試指令自己算 1920:818 的置中矩形即可。G5 接進 test-play 時再由 video_out 提供同一個矩形。

**測試指令：** `nfview test-subs-render <檔案路徑或 Sintel 語言> [--at <秒>] [--from <秒>]`
- 開一個 1280x720 的 egui 視窗，中間畫一塊 1920:818 比例的深灰色區域代表影片。
- 沒有 `--at` 時，從 `--from`（預設 0）用單調時鐘前進，依 `Track::at` 顯示字幕。重畫只在下一個 cue 開始或結束時（`request_repaint_after`），不是每個 vsync。
- 每次顯示內容改變時，在 stdout 印一行：`t=<實際秒數> cue=<start>-><end> diff=<實際秒數 − cue 邊界時間，ms>`。
- `--at <秒>` 固定在該時間，用來截圖看樣式。

**Acceptance Criteria:**（對應 `docs/requirements/player.md`）
1. REQ-PLAY-053 字幕時間：`nfview test-subs-render en --from 100` 與 `nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt` 各取 10 次顯示變化。`diff` 的絕對值都小於 100 ms。貼出輸出。
2. REQ-PLAY-054 中文與樣式：用 `--at` 對 zh-Hant.vtt 的每一種標記與定位各截一張圖。中文沒有方框，斜體、粗體、頂端、偏左、偏右、重疊堆疊都正確。截圖只放 scratchpad，自己看完後刪除。在 Reply 區用文字描述每張圖的結果。
3. REQ-PLAY-055 沒有 CJK 字型：環境變數 `NFVIEW_NO_CJK_FONT=1` 讓 `install_fonts` 當作找不到字型。stderr 出現警告，視窗照常開啟，程序結束碼 0。
4. `cargo test --lib subs` 全部通過，含新的 `<rt>` 測試。
5. 效能：`nfview test-subs-render en --from 100` 播放中執行 `tools/measure.sh '^\./target/release/nfview test-subs-render' 30`，貼出 CPU 與 PSS。字幕不變時 CPU 應接近 0。
6. `cargo clippy --lib --bin nfview`：新檔沒有警告。

**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `docs/gui/spec.md`「字幕」、`src/subs.rs`、`src/video_out.rs`（egui 用法）、`src/bin/nfview/commands/test_subs.rs`、`test_video.rs`。
3. 寫測試字幕、`subs_render.rs`、`<rt>` 修正、`test_subs_render.rs`。
4. `cargo build --release --bin nfview`、`cargo test --lib subs`，執行驗收條件 1～6，輸出貼到 Reply 區。
5. commit：`git commit -m "G4-RENDER: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "G4-RENDER 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-RENDER.md"`。

**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/G4-RENDER-swe-4/netflix-linux-poc && cargo run --release --bin nfview -- test-subs-render tests/fixtures/subs/zh-Hant.vtt`

## Reply

### swe-4 回報（2026-12-14）：完成

commit `512309d`（分支 G4-RENDER）。只改 Scope 內 5 個檔。沒有新增套件。

**做法摘要**
- `src/subs_render.rs`：
  - `install_fonts`：`fc-match -f '%{file}\t%{index}\t%{family}\t%{style}'`。依序試 `Noto Sans CJK TC`、`Noto Sans CJK`。fc-match 一定會回傳某個字型，所以只接受 family 含 `CJK` 的結果（本機 `Noto Sans CJK` 會回 `NotoSans-Regular.ttf`，被排除）。Bold 用 `<pattern>:style=Bold`，style 要含 `Bold`。`.ttc` 用 `FontData.index`。
  - 字型家族：`subs`（CJK Regular + egui 預設）、`subs-bold`（CJK Bold，沒有時用 Regular）。CJK Regular 也加在 `Proportional` 最後一個 fallback，G5 控制列可顯示中文片名。
  - `paint` 在呼叫前沒有 `subs` 家族時改用 `Proportional`，不會 panic。
  - 定位：`place()` 是純函式，有 5 個單元測試（底部置中、`line:`、`position`/`align`、上下堆疊、去標記）。
- `src/subs.rs`：`<rt>…</rt>` 內的文字丟掉。`</ruby>` 也會結束沒有關閉的 `<rt>`。新增 2 個測試。
- `test_subs_render.rs`：
  - Sintel 語言查詢在本檔另寫一份（約 15 行）。`test_subs.rs` 的 `text_tracks` 是私有函式，改它超出 Scope。G5 可以把兩份合併。
  - 另加 `--secs <n>`：n 秒後關窗、結束碼 0。用途是自動量測與 AC3 不必手動關窗。
  - `diff` 的 `t` 是該次 UI pass 開始時的單調時鐘。不含 GPU present 的延遲（約 1 個 vsync）。

**AC1 REQ-PLAY-053 字幕時間**（全部 |diff| < 1 ms）

`./target/release/nfview test-subs-render en --from 100 --secs 45`：
```
cues: 26
font: /usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc bold: /usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc
t=107.250 cue=107.250->109.220 diff=0.1
t=109.221 cue=107.250->109.220 diff=0.8
t=111.800 cue=111.800->115.800 diff=0.1
t=115.800 cue=111.800->115.800 diff=0.1
t=118.000 cue=118.000->121.450 diff=0.1
t=121.451 cue=118.000->121.450 diff=0.6
t=121.750 cue=121.750->124.800 diff=0.1
t=124.800 cue=121.750->124.800 diff=0.4
t=125.250 cue=125.250->126.300 diff=0.1
t=126.300 cue=125.250->126.300 diff=0.2
t=127.500 cue=127.500->129.000 diff=0.1
t=129.000 cue=127.500->129.000 diff=0.2
t=129.400 cue=129.400->133.800 diff=0.1
t=133.800 cue=129.400->133.800 diff=0.1
t=135.000 cue=135.000->137.500 diff=0.1
t=137.500 cue=135.000->137.500 diff=0.3
t=138.000 cue=138.000->142.200 diff=0.1
t=142.200 cue=138.000->142.200 diff=0.3
t=143.400 cue=143.400->145.000 diff=0.2
t=145.000 cue=143.400->145.000 diff=0.2
```

`./target/release/nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --secs 36`（exit=0）：
```
cues: 14
font: /usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc bold: /usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc
t=0.500 cue=0.500->2.500 diff=0.1
t=2.501 cue=0.500->2.500 diff=0.8
t=3.000 cue=3.000->5.000 diff=0.1
t=5.001 cue=3.000->5.000 diff=0.6
t=5.500 cue=5.500->7.500 diff=0.1
t=7.501 cue=5.500->7.500 diff=0.8
t=8.000 cue=8.000->10.000 diff=0.1
t=10.000 cue=8.000->10.000 diff=0.4
t=10.500 cue=10.500->12.500 diff=0.1
t=12.501 cue=10.500->12.500 diff=0.5
t=13.000 cue=13.000->15.000 diff=0.1
t=15.000 cue=13.000->15.000 diff=0.4
t=15.500 cue=15.500->17.500 diff=0.1
t=17.500 cue=15.500->17.500 diff=0.2
t=18.000 cue=18.000->21.000 diff=0.1
t=19.000 cue=19.000->22.000 diff=0.3
t=21.000 cue=18.000->21.000 diff=0.3
t=22.000 cue=19.000->22.000 diff=0.1
t=22.500 cue=22.500->24.500 diff=0.1
t=24.500 cue=22.500->24.500 diff=0.4
t=25.000 cue=25.000->27.000 diff=0.1
t=27.001 cue=25.000->27.000 diff=0.5
t=27.500 cue=27.500->29.500 diff=0.1
t=29.500 cue=27.500->29.500 diff=0.3
t=30.000 cue=30.000->32.000 diff=0.1
t=32.001 cue=30.000->32.000 diff=0.6
t=32.500 cue=32.500->34.500 diff=0.1
t=34.500 cue=32.500->34.500 diff=0.3
```

**AC2 REQ-PLAY-054 中文與樣式**（`--at` 截圖 13 張，用 spectacle 截視窗，看完已刪除）

視窗 1280x720，影片區 1280x546，字高約 27 pt。所有圖的中文都正常，沒有方框。

| --at | 內容 | 結果 |
|---|---|---|
| 1 | 一般中文 | 底部置中，離影片底邊約 5%，白字黑底 |
| 4 | `<i>` | 整句斜體 |
| 6.5 | `<b>` | 整句粗體（NotoSansCJK-Bold），明顯比一般字粗 |
| 9 | `<i>` 內有 `<b>` | 全句斜體，「粗斜體」三字又粗又斜 |
| 11 | `line:5%` | 在影片頂端約 5% 處，水平置中 |
| 14 | `position:10% align:start` | 方塊左緣在影片寬度約 10% 處，偏左 |
| 16.5 | `position:90% align:end` | 方塊右緣在約 90% 處，偏右 |
| 20 | 兩則重疊 | 第一則在底部，第二則在它正上方，沒有重疊 |
| 23.5 | 兩行 | 兩行各自置中，每行一塊黑底 |
| 26 | `&lrm;` `&rlm;` `&nbsp;` | 方向標記沒有顯示成方框，`&nbsp;` 顯示為空白 |
| 28.5 | `<ruby>` | 只顯示「漢字上方的注音不應顯示。」，沒有注音 |
| 31 | 中英混排 | 英文與中文都用 Noto Sans CJK 顯示，基線一致 |
| 33.5 | `line:5% position:10% align:start` + `<i>` | 左上角斜體 |

**AC3 REQ-PLAY-055 沒有 CJK 字型**

`NFVIEW_NO_CJK_FONT=1 ./target/release/nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --at 1 --secs 4`：
```
exit=0
--stdout
cues: 14
t=1.000 cues=[0.500->2.500]
--stderr
warning: no CJK font found (fc-match 'Noto Sans CJK TC'); subtitles use the default font, CJK text shows as boxes
font: egui default
```
截圖：視窗正常開啟，字幕位置與黑底正常，中文字顯示為方框（預期行為）。

**AC4 `cargo test --lib subs`**
```
test subs::tests::at_boundaries ... ok
test subs::tests::at_before ... ok
test subs::tests::at_gap_and_after ... ok
test subs::tests::at_overlap ... ok
test subs::tests::at_inside ... ok
test subs::tests::bad_timestamp_cue_skipped ... ok
test subs::tests::bom ... ok
test subs::tests::crlf_and_cr ... ok
test subs::tests::cue_id_optional ... ok
test subs::tests::empty_track_at ... ok
test subs::tests::cue_settings ... ok
test subs::tests::entities ... ok
test subs::tests::header_required ... ok
test subs::tests::at_long_cue_spanning_many ... ok
test subs::tests::italic_bold ... ok
test subs::tests::multiline_text ... ok
test subs::tests::multiple_blank_lines_between_blocks ... ok
test subs::tests::nested_italic_bold ... ok
test subs::tests::note_and_style_blocks_skipped ... ok
test subs::tests::other_tags_stripped ... ok
test subs::tests::ruby_annotation_dropped ... ok
test subs::tests::ruby_unclosed_rt_ends_at_ruby_close ... ok
test subs::tests::sorted_by_start ... ok
test subs::tests::style_carries_across_lines ... ok
test subs::tests::timestamp_formats ... ok
test subs::tests::unclosed_tag_kept_as_text ... ok
test subs::tests::x_timestamp_map_header ... ok
test subs_render::tests::bottom_centered_by_default ... ok
test subs_render::tests::clean_marks_and_nbsp ... ok
test subs_render::tests::line_sets_top ... ok
test subs_render::tests::overlapping_cues_stack ... ok
test subs_render::tests::position_and_align ... ok
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

**AC5 效能**（`en --from 100` 播放中，開始後 4 秒量 30 秒，期間字幕變化約 10 次）
```
$ tools/measure.sh '^\./target/release/nfview test-subs-render' 30
cpu_avg=0.1% cpu_max=0.9% pss_avg=148MiB pss_max=161MiB procs=1 secs=30
```
PSS 主要是兩個 Noto Sans CJK `.ttc` 讀進記憶體（Regular 與 Bold 各約 20 MB）與 wgpu。

**AC6 `cargo clippy --lib --bin nfview`**：警告只在 audio.rs、cdm.rs、ffdec.rs、mp4.rs、msl.rs、netflix.rs、player.rs、test_audio.rs（既有）。`subs_render.rs`、`subs.rs`、`test_subs_render.rs` 沒有警告。

**git log -1 --stat**
```
commit 512309d2b8891ca34b3558817ae6a92c56abb79e
Author: wusung <wusung@users.noreply.github.com>
Date:   Mon Dec 14 04:15:51 2026 +0800

    G4-RENDER: subtitle drawing (CJK fonts, styles, positioning), test-subs-render, drop <rt> text

 src/bin/nfview/commands/test_subs_render.rs | 161 ++++++++++++++++-
 src/subs.rs                                 |  18 +-
 src/subs/tests.rs                           |  12 ++
 src/subs_render.rs                          | 268 +++++++++++++++++++++++++++-
 tests/fixtures/subs/zh-Hant.vtt             |  60 +++++++
 5 files changed, 511 insertions(+), 8 deletions(-)
```
