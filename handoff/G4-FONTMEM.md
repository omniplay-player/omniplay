**Task ID:** G4-FONTMEM
**Assignee:** swe-6
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G4-FONTMEM-swe-6/netflix-linux-poc（分支 G4-FONTMEM）
**基底:** main 79be28f（含 G4-RENDER）。
**Background:** G4-RENDER 的 `src/subs_render.rs:105` 用 `std::fs::read` 把 Noto Sans CJK Regular 與 Bold 兩個 `.ttc` 整個讀進 heap（各約 20 MB），全部計入 PSS。G3-SYNC 的完整播放已是 PSS 276 MiB，G5 把字幕接進 test-play 後估計約 316 MiB，超過 REQ-PLAY-100 的 300 MiB。G4-RENDER review（/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-RENDER-review.md 建議 1～4）提出改法與 3 個小問題，本任務一起修。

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
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `handoff/G4-RENDER.md`（Reply）、`handoff/G4-RENDER-review.md`（建議 1～4）、`src/subs_render.rs`、`test_subs_render.rs`。
3. 先 `cargo build --release --bin nfview`，量改前的 PSS（條件 1 的改前值）。
4. 實作設計決定 1～5，再 build，執行驗收條件 1～7，輸出貼到 Reply 區。
5. commit：`git commit -m "G4-FONTMEM: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "G4-FONTMEM 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-FONTMEM.md"`。

**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G4-FONTMEM-swe-6/netflix-linux-poc && cargo run --release --bin nfview -- test-subs-render tests/fixtures/subs/zh-Hant.vtt`

## Reply
