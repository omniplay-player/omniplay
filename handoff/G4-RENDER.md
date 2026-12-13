**Task ID:** G4-RENDER
**Assignee:** swe-4
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G4-RENDER-swe-4/netflix-linux-poc（分支 G4-RENDER）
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
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `docs/gui/spec.md`「字幕」、`src/subs.rs`、`src/video_out.rs`（egui 用法）、`src/bin/nfview/commands/test_subs.rs`、`test_video.rs`。
3. 寫測試字幕、`subs_render.rs`、`<rt>` 修正、`test_subs_render.rs`。
4. `cargo build --release --bin nfview`、`cargo test --lib subs`，執行驗收條件 1～6，輸出貼到 Reply 區。
5. commit：`git commit -m "G4-RENDER: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "G4-RENDER 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-RENDER.md"`。

**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G4-RENDER-swe-4/netflix-linux-poc && cargo run --release --bin nfview -- test-subs-render tests/fixtures/subs/zh-Hant.vtt`

## Reply
