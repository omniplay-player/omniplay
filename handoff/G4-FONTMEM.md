**Task ID:** G4-FONTMEM
**Assignee:** swe-6
**Worktree:** ~/Projects/netflix-linux-poc/wt/G4-FONTMEM-swe-6/netflix-linux-poc（分支 G4-FONTMEM）
**基底:** main 79be28f（含 G4-RENDER）。
**Background:** G4-RENDER 的 `src/subs_render.rs:105` 用 `std::fs::read` 把 Noto Sans CJK Regular 與 Bold 兩個 `.ttc` 整個讀進 heap（各約 20 MB），全部計入 PSS。G3-SYNC 的完整播放已是 PSS 276 MiB，G5 把字幕接進 test-play 後估計約 316 MiB，超過 REQ-PLAY-100 的 300 MiB。G4-RENDER review（~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-RENDER-review.md 建議 1～4）提出改法與 3 個小問題，本任務一起修。

**設計決定（lead）:**
1. 字型檔改用 mmap（review 建議 4 的 A）：用既有相依 `libc` 寫一個小型別，`open` → `mmap(PROT_READ, MAP_PRIVATE)` → `close` fd，實作 `AsRef<[u8]> + Send + Sync`，`Drop` 時 `munmap`。用 `FontData::from_blob(Arc::new(map), index)` 交給 egui。不新增套件。mmap 失敗時退回 `std::fs::read`，印一行警告。
2. 不做按需載入 Bold（建議 4 的 B）。mmap 後沒用到的 Bold 頁不進 RSS，B 效益小。
3. `%{index}` 取 `& 0xFFFF`（建議 1）。可變字型回傳 `face + ((instance + 1) << 16)`，不遮罩時 epaint 0.38 會在第一次畫 `<b>` 時 panic。加單元測試：解析 `65536` 得到 0、`131073` 得到 1。
4. 堆疊後再夾回影片區域（建議 2，`subs_render.rs:202-205` 的迴圈之後）。夾值後可以和其他字幕重疊，這是可以接受的退化。加單元測試：底部 20 行字幕，每個矩形都在影片區域內。
5. `test_subs_render.rs` 的 `--at`、`--from`、`--secs` 解析後檢查 `is_finite()`，`--secs` 還要 > 0（建議 3）。

**Scope:**
- `src/subs_render.rs`
- `src/bin/nfview/commands/test_subs_render.rs`

**Acceptance Criteria:**
1. PSS 比較：同一個指令 `nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --secs 40`，播放中執行 `tools/measure.sh '^\./target/release/nfview test-subs-render' 30`。改前（main 79be28f 的執行檔）與改後各量 1 次，貼出兩次輸出。改後的 `pss_avg` 至少少 25 MiB。
2. 量測期間另外貼出 `/proc/<pid>/smaps` 中兩個 `.ttc` 映射的 `Rss`、`Pss` 行。
3. 樣式不變：用 `--at` 對 zh-Hant.vtt 的 `<b>`、`<i><b>`、`line:`、重疊 4 種各截一張圖，和 G4-RENDER Reply 的描述一致。截圖只放 scratchpad，看完刪除。
4. `cargo test --lib subs` 全部通過，含新的 index 與夾值測試。
5. `NFVIEW_NO_CJK_FONT=1` 的行為和 G4-RENDER 相同（警告、結束碼 0）。
6. `nfview test-subs-render en --secs inf`、`--from nan` 回傳錯誤訊息，結束碼不是 0，不 panic。
7. `cargo clippy --lib --bin nfview`：本任務的檔案沒有新警告。

**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `handoff/G4-RENDER.md`（Reply）、`handoff/G4-RENDER-review.md`（建議 1～4）、`src/subs_render.rs`、`test_subs_render.rs`。
3. 先 `cargo build --release --bin nfview`，量改前的 PSS（條件 1 的改前值）。
4. 實作設計決定 1～5，再 build，執行驗收條件 1～7，輸出貼到 Reply 區。
5. commit：`git commit -m "G4-FONTMEM: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "G4-FONTMEM 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-FONTMEM.md"`。

**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/G4-FONTMEM-swe-6/netflix-linux-poc && cargo run --release --bin nfview -- test-subs-render tests/fixtures/subs/zh-Hant.vtt`

## Reply

### swe-6 回報（2026-12-14）：完成

commit `ddbec33`（分支 G4-FONTMEM）。只改 Scope 內 2 個檔。沒有新增套件（mmap 用既有的 `libc`）。

**做法**
- 設計 1：`src/subs_render.rs` 新增 `Mmap`（`open` → `mmap(PROT_READ, MAP_PRIVATE)` → 關閉 fd；`AsRef<[u8]>`、`Send`、`Sync`；`Drop` 執行 `munmap`）。`load()` 用 `FontData::from_blob(Arc::new(map), index)`。mmap 失敗時印 `warning: mmap <檔案> failed (<錯誤>); reading it into memory`，改用 `std::fs::read`。空檔視為 mmap 失敗。
- 設計 3：`face_index()` 解析 `%{index}` 後取 `& 0xFFFF`。
- 設計 4：`place()` 堆疊迴圈之後再把 `y` 夾回影片區域。
- 設計 5：`--at`、`--from`、`--secs` 解析後檢查 `is_finite()`，`--secs` 另外檢查 > 0。
- 新增 3 個單元測試：`face_index_drops_instance_bits`（`65536`→0、`131073`→1）、`many_bottom_cues_stay_inside_video`（20 則底部字幕）、`mmap_reads_file`（mmap 內容和 `fs::read` 相同）。

**量測方法**：`./target/release/nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --secs 40` 背景執行。2 秒後執行 `tools/measure.sh '^\./target/release/nfview test-subs-render' 30`（實際花 33 秒，在程序結束前跑完）。啟動後約 12 秒讀 `/proc/<pid>/smaps` 與 `smaps_rollup`。
註：第一次量改前時，等 4 秒才開始量，measure 跑到程序結束之後（`cpu_avg=-0.8%`），數字作廢，改成等 2 秒重量。

**AC1 PSS**

改前（main 79be28f 內容，HEAD 7a5779d 只多交接單）：
```
cpu_avg=0.2% cpu_max=1.8% pss_avg=157MiB pss_max=157MiB procs=1 secs=30
```
改後：
```
cpu_avg=0.3% cpu_max=34.8% pss_avg=127MiB pss_max=192MiB procs=1 secs=30
```
改後第一次的 `pss_max=192` 是單一取樣尖峰（同一次 smaps 讀到 `Pss_File` 60557 kB，其他次約 84000 kB，是共用函式庫的 PSS 隨其他程序變動）。改後再量一次：
```
cpu_avg=0.2% cpu_max=1.0% pss_avg=120MiB pss_max=120MiB procs=1 secs=30
```
`pss_avg` 157 → 127 MiB（少 30 MiB），第二次 120 MiB（少 37 MiB）。條件是少 25 MiB 以上，通過。

**AC2 smaps**

改前（字型在 heap，沒有 `.ttc` 映射）：
```
Rss:              223464 kB
Pss:              160891 kB
Pss_Anon:          76720 kB
Pss_File:          84167 kB
```
改後：
```
7f30a5800000-7f30a6b20000 r--p 00000000 00:24 495109                     /usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc
Rss:                2560 kB
Pss:                 466 kB
7f30a6c00000-7f30a7e96000 r--p 00000000 00:24 495114                     /usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc
Rss:                3968 kB
Pss:                 410 kB
（smaps_rollup）
Rss:              191604 kB
Pss:               98692 kB
Pss_Anon:          38132 kB
Pss_File:          60557 kB
```
`Pss_Anon` 76720 → 38132 kB（少約 38 MB，即兩個 `.ttc` 的 heap 副本）。兩個映射合計 Pss 876 kB（Rss 6528 kB，和其他使用 Noto CJK 的程序分攤）。

**AC3 樣式**（`--at`，spectacle 截視窗，看完已刪除）

| --at | 內容 | 結果 |
|---|---|---|
| 6.5 | `<b>` | 整句粗體，底部置中，白字黑底。和 G4-RENDER 相同 |
| 9 | `<i>` 內有 `<b>` | 全句斜體，「粗斜體」三字又粗又斜 |
| 11 | `line:5%` | 影片頂端約 5% 處，水平置中 |
| 20 | 兩則重疊 | 第一則在底部，第二則在它正上方，沒有重疊 |

每次結束碼 0，stdout 例：`t=20.000 cues=[18.000->21.000 19.000->22.000]`。

**AC4 `cargo test --lib subs`**
```
running 35 tests
test subs::tests::at_boundaries ... ok
test subs::tests::at_before ... ok
test subs::tests::at_gap_and_after ... ok
test subs::tests::at_inside ... ok
test subs::tests::at_overlap ... ok
test subs::tests::bad_timestamp_cue_skipped ... ok
test subs::tests::bom ... ok
test subs::tests::crlf_and_cr ... ok
test subs::tests::cue_id_optional ... ok
test subs::tests::header_required ... ok
test subs::tests::italic_bold ... ok
test subs::tests::at_long_cue_spanning_many ... ok
test subs::tests::multiline_text ... ok
test subs::tests::multiple_blank_lines_between_blocks ... ok
test subs::tests::cue_settings ... ok
test subs::tests::nested_italic_bold ... ok
test subs::tests::note_and_style_blocks_skipped ... ok
test subs::tests::ruby_unclosed_rt_ends_at_ruby_close ... ok
test subs::tests::sorted_by_start ... ok
test subs::tests::style_carries_across_lines ... ok
test subs::tests::timestamp_formats ... ok
test subs::tests::empty_track_at ... ok
test subs::tests::unclosed_tag_kept_as_text ... ok
test subs::tests::x_timestamp_map_header ... ok
test subs_render::tests::bottom_centered_by_default ... ok
test subs::tests::entities ... ok
test subs_render::tests::clean_marks_and_nbsp ... ok
test subs_render::tests::face_index_drops_instance_bits ... ok
test subs_render::tests::line_sets_top ... ok
test subs_render::tests::many_bottom_cues_stay_inside_video ... ok
test subs::tests::other_tags_stripped ... ok
test subs_render::tests::overlapping_cues_stack ... ok
test subs_render::tests::position_and_align ... ok
test subs::tests::ruby_annotation_dropped ... ok
test subs_render::tests::mmap_reads_file ... ok

test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
```

**AC5 `NFVIEW_NO_CJK_FONT=1`**

`NFVIEW_NO_CJK_FONT=1 ./target/release/nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --at 1 --secs 4`：
```
cues: 14
warning: no CJK font found (fc-match 'Noto Sans CJK TC'); subtitles use the default font, CJK text shows as boxes
font: egui default
t=1.000 cues=[0.500->2.500]
exit=0
```
和 G4-RENDER 的輸出相同。

**AC6 非有限數**
```
$ ./target/release/nfview test-subs-render en --secs inf
Error: --secs must be a finite number, got inf
exit=1
$ ./target/release/nfview test-subs-render en --from nan
Error: --from must be a finite number, got NaN
exit=1
$ ./target/release/nfview test-subs-render en --secs 0
Error: --secs must be > 0
exit=1
```
檢查在下載 Sintel 字幕之前執行，不開視窗。

**AC7 `cargo clippy --lib --bin nfview`**：警告只在 audio.rs、cdm.rs、ffdec.rs、mp4.rs、msl.rs、netflix.rs、player.rs、test_audio.rs（既有，和 G4-RENDER 相同）。`subs_render.rs`、`test_subs_render.rs` 沒有警告。

**git log -1 --stat**
```
commit ddbec333449565e27f46ba13e639f526b76f3477
Author: wusung <wusung@users.noreply.github.com>
Date:   Mon Dec 14 04:42:29 2026 +0800

    G4-FONTMEM: mmap subtitle fonts, mask fontconfig index, clamp stacked cues, check test-subs-render numbers

 src/bin/nfview/commands/test_subs_render.rs |  10 ++-
 src/subs_render.rs                          | 100 ++++++++++++++++++++++++++--
 2 files changed, 102 insertions(+), 8 deletions(-)
```

**沒有測到的部分**：mmap 失敗時退回 `std::fs::read` 的路徑沒有實際觸發（本機 mmap 都成功）。程式碼只有 match 的一個分支。
