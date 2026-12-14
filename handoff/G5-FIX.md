**Task ID:** G5-FIX
**Assignee:** swe-8
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G5-FIX-swe-8/netflix-linux-poc（分支 G5-FIX）
**基底:** main（含 G5 合併）。
**Background:** G5 review（/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G5-review.md）判定 PASS，留下 5 項建議，本任務修正。目標 v0.1.0。v0.1.0 等本任務合併後才切線（pm 決定），不需要 pick。

**修正項目（lead 決定）:**
1. 建議 1｜`src/engine.rs` 約 549～559 行：有音訊、第一個 cpal callback 之前就暫停時，`tick` 每 5 ms 要求重畫。在這個分支也檢查暫停狀態，暫停時回傳和其他暫停情況相同的等待。
2. 建議 2｜`src/ui.rs` 約 330、346 行：
   - 使用者選的字幕下載失敗時，選單選擇還原成畫面上正在顯示的那一軌，並在畫面顯示一行訊息（約 3 秒後消失）。
   - `loading` 只在該軌自己的 request 結果回來時移除。prefetch 的結果不可以移除使用者選擇觸發的 request。
3. 建議 3｜`src/ui.rs` 約 780 行：`SubSrc::File` 讀檔前檢查大小，上限 10 MiB，超過時回傳錯誤並在 stderr 說明。
4. 建議 5｜`src/engine.rs` 約 1002 行 `boxes()`：box 大小的加法用 `checked_add`，溢位或超出緩衝區時停止解析並回傳錯誤，不 panic、不無限迴圈。`src/mp4.rs` 的 `read_box` 與其他依 box size 前進的迴圈一起檢查，同樣處理。各加一個單元測試（64-bit size 為 `u64::MAX`、size 小於標頭長度、size 為 0）。
5. 建議 6｜`src/bin/nfview/commands/test_play.rs` 約 49 行：字幕清單（`text_tracks()`）改成在背景執行緒取得，先開視窗與開播。清單到達前，字幕選單顯示「載入中」。`--subs` 的外部檔案仍在啟動時同步讀取（本機檔案）。

**Scope:**
- `src/engine.rs`：項目 1、4
- `src/ui.rs`：項目 2、3、5（選單的「載入中」）
- `src/mp4.rs`：項目 4（只改 box 大小的邊界檢查與測試）
- `src/bin/nfview/commands/test_play.rs`：項目 5

**Acceptance Criteria:**
1. 項目 1：`nfview test-play` 啟動後 1 秒內按空白鍵，等 5 秒再恢復。暫停期間用 `tools/measure.sh '^\./target/release/nfview test-play' 4` 量，CPU 平均 < 3%。恢復後正常播放（丟棄 < 1%）。
2. 項目 2：暫時讓某一軌字幕下載失敗（例如測試用環境變數或暫時改 URL，不要 commit 改壞的部分），選這一軌：選單還原、畫面出現訊息、舊字幕保留。貼出 log。
3. 項目 3：`--subs` 指向一個 11 MiB 的暫存檔（放 scratchpad，測完刪除），結束碼不是 0，stderr 有說明。
4. 項目 4：`cargo test` 全部通過，含新的邊界測試。
5. 項目 5：用 `tc` 或環境變數模擬 manifest 下載延遲 5 秒以上（方法寫在 Reply）。視窗與畫面在 5 秒內出現（REQ-PLAY-002），字幕選單先顯示「載入中」，清單到達後列出語言。
6. 回歸：`nfview test-play 60 --subs tests/fixtures/subs/zh-Hant.vtt` 一次，貼出統計行（丟棄 < 1%、p95 < 50 ms、`frames` ≤ 8、`nonmono=0`）與結束碼 0。
7. `cargo clippy --lib --bin nfview`：本任務改的檔案沒有新警告。

**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `handoff/G5-review.md`、`handoff/G5.md`（Reply）、Scope 內的檔案。
3. 實作項目 1～5，`cargo build --release --bin nfview`、`cargo test`，執行驗收條件 1～7，輸出貼到 Reply 區。
4. commit：`git commit -m "G5-FIX: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
5. 通知 lead：`herdr agent prompt w1A:p8 "G5-FIX 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G5-FIX.md"`。

**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G5-FIX-swe-8/netflix-linux-poc && cargo run --release --bin nfview -- test-play --subs tests/fixtures/subs/zh-Hant.vtt`

## Reply
