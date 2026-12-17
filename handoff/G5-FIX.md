**Task ID:** G5-FIX
**Assignee:** swe-8
**Worktree:** ~/Projects/netflix-linux-poc/wt/G5-FIX-swe-8/netflix-linux-poc（分支 G5-FIX）
**基底:** main（含 G5 合併）。
**Background:** G5 review（~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G5-review.md）判定 PASS，留下 5 項建議，本任務修正。目標 v0.1.0。v0.1.0 等本任務合併後才切線（pm 決定），不需要 pick。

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
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `handoff/G5-review.md`、`handoff/G5.md`（Reply）、Scope 內的檔案。
3. 實作項目 1～5，`cargo build --release --bin nfview`、`cargo test`，執行驗收條件 1～7，輸出貼到 Reply 區。
4. commit：`git commit -m "G5-FIX: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
5. 通知 lead：`herdr agent prompt w1A:p8 "G5-FIX 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G5-FIX.md"`。

**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/G5-FIX-swe-8/netflix-linux-poc && cargo run --release --bin nfview -- test-play --subs tests/fixtures/subs/zh-Hant.vtt`

## Reply

**狀態：** 完成。commit `5e4e9fa`（分支 G5-FIX）。只改 Scope 內的 4 個檔案。沒有新增相依套件。

```
 src/bin/nfview/commands/test_play.rs |  38 +++--
 src/engine.rs                        |  73 +++++++--
 src/mp4.rs                           | 180 +++++++++++++++-----
 src/ui.rs                            | 309 +++++++++++++++++++++++++++++++----
 4 files changed, 503 insertions(+), 97 deletions(-)
```

### 桌面視窗說明（lead 補充第 5 點）

收到補充前，我在使用者桌面跑過 2 次：AC6 第一次（Wayland，exit 0）與 AC1 第一次（XWayland＋xdotool，被 coordinator 結束）。這 2 次的結果不採用。下面的驗收結果都用 `tools/headless.sh` 重跑。
`nftest` 共用實例在我的 AC5 執行中途被別人停掉（`Connection reset by peer`、`EventLoopError`、exit 1）。之後改用自己的實例 `NF_HEADLESS=nfswe8`，測完已用 `--stop` 關閉。測試期間 load average 約 26（其他 agent 在 build），headless 的執行有零星 `[audio] buffer underrun`。

### 實作

1. `engine.rs` `View::tick`：時鐘還沒開始（第一個 cpal callback 之前）而且暫停時，回傳 `PAUSED_WAIT`，不再每 5 ms 重畫。
2. `ui.rs` 字幕：
   - 下載結果多帶一個旗標，分辨 `request` 與 prefetch。`loading` 只在 `request` 的結果回來時移除。prefetch 先成功時，延遲用 `loading` 的時間計算，不移除。
   - `request` 失敗，而且選單仍選這一軌、快取沒有這一軌時：`sel` 還原成畫面上正在顯示的那一軌（沒有就是關閉），顯示「字幕 <語言> 載入失敗」3 秒，印 `[ui] notice: <內容>`。prefetch 失敗只印 log。
3. `ui.rs` 新增 `check_sub_file()`（一般檔案、≤ 10 MiB）與 `read_sub_file()`（讀取時再用 `take` 限制 10 MiB＋1）。`test_play` 在啟動時對每個 `--subs` 呼叫 `check_sub_file`，超過時結束碼 1。
4. box 大小：
   - `engine.rs` `boxes()` 改成回傳 `Result`。用 `checked_add` 與 `usize::try_from`。size 溢位、小於標頭、超出範圍、64-bit 標頭被截斷、範圍超出緩衝區時回傳錯誤。`movie_duration_us` 用 `.ok()?`。
   - `mp4.rs` `children()` 同樣處理，改成回傳 `Result`，所有呼叫端加 `?`（都在回傳 `Result` 的函式內）。另外加 `children_prefix()`，回傳錯誤之前的 box 與錯誤，給 `init_kid()`（輸入是串流開頭，最後一個 box 可能不完整）與 `dump()`（除錯，印出錯誤）使用。
   - `mp4::read_box` 原本就檢查 `size < 標頭` 與 `> 512 MiB`，沒有改，只加測試。
   - 單元測試：`engine::tests::boxes_bad_sizes`、`mp4::tests::children_bad_sizes`、`mp4::tests::read_box_bad_sizes`，都含 `u64::MAX`、小於標頭、size 0。
5. 字幕清單：`ui::Config` 新增 `subs_later: Option<Box<dyn FnOnce() -> Vec<SubSource> + Send>>`。ui 在視窗開啟後用背景執行緒 `subs-list` 執行它，完成後 `request_repaint`。清單到達前，選單最後一列顯示灰色的「載入中…」（不能選）。清單到達後放在選單前面，`--subs` 檔案在後面（和原本順序相同）。預設語言在清單到達後再比對一次，使用者已經自己選過時不改。prefetch 在清單完整後才開始（仍是啟動後 3 秒）。`test_play` 的 manifest 下載移到 `subs_later`。`--subs` 仍在啟動時檢查。

### 和交接單不同的地方（請 lead 判斷）

- 選單內部用 `order` 向量記錄顯示順序，`subs` 的索引不變。原因：清單晚到時插在前面，如果改索引，進行中的下載結果會對到錯的軌。
- 測試用環境變數 `NFVIEW_SUBS_LIST_DELAY_MS=<ms>`（`test_play.rs`）：manifest 下載前先等待。AC5 用它模擬慢網路，沒有用 `tc`（需要 sudo，而且會影響整台機器）。
- `src/bin/nfview/commands/test_audio.rs` 也有一份同樣寫法的 `boxes()`（`o + size` 沒有檢查）。不在 Scope，沒有改。`mp4.rs` 的 esds 描述子迴圈與 `avc_to_annexb` 是依描述子／NAL 長度前進，不是 box size，也沒有改。

### NFVIEW_UI_SCRIPT 語法（G6 與 qa 沿用）

```
NFVIEW_UI_SCRIPT="<秒>:<動作>;<秒>:<動作>;..."
```
- `<秒>`：從視窗開啟（`[ui] t=0.000`）起算的秒數，可有小數。項目依時間排序後執行。格式錯的項目印 `[ui] NFVIEW_UI_SCRIPT: bad item ...` 並略過。
- 動作：
  - `key=<名稱>`：送出一次按鍵事件，走和實體按鍵相同的處理（`keys()`）。名稱是 egui 的 key 名稱，不分大小寫：`space`、`k`、`c`、`m`、`f`、`q`、`escape`、`enter`、`arrowup`、`arrowdown`、`arrowleft`、`arrowright`。
  - **lead 更正（2026-12-14，TD-AUDIO-STATS 實測）：** 方向鍵的名稱是 `up`、`down`、`left`、`right`（egui 0.34.3 的 `Key::name()`）。`arrowup` 這類寫法會印 `[ui] script: unknown key arrowdown`，按鍵不會送出。
  - `menu=subs`、`menu=audio`：開啟（已開啟時關閉）選單，同按鈕。
  - `sub=<語言>`、`sub=off`：選字幕選單中這個項目（同名時選最後一個），同滑鼠點選。
- 每個動作印 `[ui] t=<秒> script <動作>`，之後是該動作原本的 log。
- 開啟字幕選單的 log 會列出項目與目前選擇：`menu Subs open: 關閉 nl en ... 載入中 (current en)`。

### 驗收結果（都用 headless.sh）

**1. 暫停在第一個 callback 之前**：`NFVIEW_UI_SCRIPT="0.8:key=space;6.5:key=space" headless.sh ./target/release/nfview test-play 20`。啟動 2 s 後執行 `tools/measure.sh '^\./target/release/nfview test-play' 4`（時間落在暫停期間）。
```
[ui] t=0.800 script key=space
[ui] t=0.800 pause via=space pos=0.000s latency=0.0ms
[ui] t=2.106 epoch=1797207792.820 first frame (control bar shown since the first pass)
cpu_avg=2.5% cpu_max=3.8% pss_avg=260MiB pss_max=262MiB procs=1 secs=4
[ui] t=6.500 script key=space
[ui] t=6.500 play via=space pos=0.000s latency=0.0ms
[ui] t=6.511 epoch=1797207797.225 clock started (audio playing)
frames: shown=481 dropped=0 (0.00%) span=24.43s avg_fps=19.65
sync (pts - clock, after 1 s): n=457 mean=-0.5ms p95|err|=0.7ms max|err|=3.7ms; startup max|err|=3.3ms; checkpoints=4 max|err|=0.5ms
cdm: nonmono=0 decode_errors=0
exit=0
```
CPU 平均 2.5% < 3%。恢復後丟棄 0%。`span` 含暫停的時間，所以 `avg_fps` 較低。

**2. 字幕下載失敗**：把 `tests/fixtures/subs/zh-Hant.vtt` 複製成 scratchpad 的 `xx.vtt`，用 `--subs zh-Hant.vtt --subs xx.vtt` 啟動。啟動檢查通過後 1 s 刪掉 `xx.vtt`。沒有改程式碼。`NFVIEW_UI_SCRIPT="5.0:menu=subs;5.5:sub=xx;7.0:menu=subs;7.5:key=escape"`，`test-play 12`：
```
[ui] t=0.000 subtitles=zh-Hant via=default
[ui] t=0.004 subtitles=zh-Hant shown cues=14 latency=3.5ms
[ui] t=5.000 menu Subs open: 關閉 nl en fr de it pl pt ru es vi zh-Hant xx (current zh-Hant)
[ui] t=5.500 script sub=xx
[ui] t=5.500 subtitles=xx via=script
[ui] t=5.510 subtitles xx: load failed via=request (.../xx.vtt: No such file or directory (os error 2)); keeping the previous track
[ui] t=5.510 subtitles=zh-Hant via=load-failed (menu restored; notice shown)
[ui] t=5.510 notice: 字幕 xx 載入失敗
[ui] t=6.310 subtitles xx: load failed via=prefetch (...); keeping the previous track
[ui] t=7.000 menu Subs open: 關閉 nl en fr de it pl pt ru es vi zh-Hant xx (current zh-Hant)
[ui] t=7.500 menu Subs closed via=Esc
[ui] t=8.511 notice hidden
frames: shown=289 dropped=0 (0.00%) span=12.08s avg_fps=23.84
exit=0
```
選單還原成 zh-Hant。訊息 3.0 s 後消失。畫面上的字幕一直是 zh-Hant（失敗後沒有 `shown` 改變）。prefetch 的失敗只印 log，不改選單。

**3. 11 MiB 檔案**：
```
-rw-r--r-- 1 user user 11534336 ... big.vtt
Error: --subs

Caused by:
    .../big.vtt: 11534336 bytes; the limit is 10485760 bytes (10 MiB)
exit=1
```
暫存檔已刪除。這個情況在開視窗之前就結束。

**4. cargo test**：
```
test engine::tests::boxes_bad_sizes ... ok
test mp4::tests::children_bad_sizes ... ok
test mp4::tests::read_box_bad_sizes ... ok
test ui::tests::script_parse ... ok
test result: ok. 45 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

**5. 慢的字幕清單**：`NFVIEW_SUBS_LIST_DELAY_MS=6000 NFVIEW_UI_SCRIPT="1.0:menu=subs;8.0:menu=subs;8.5:menu=subs;9.0:key=escape" headless.sh ./target/release/nfview test-play 12 --sub-lang en`（`NF_HEADLESS=nfswe8`）：
```
launch epoch=1797207879.070976113
[ui] t=0.000 subtitle menu: 關閉  載入中
[ui] subtitles: default en not in the list yet; waiting for the track list
[test-play] NFVIEW_SUBS_LIST_DELAY_MS: waiting 6000 ms before the manifest download
[ui] t=0.527 epoch=1797207882.682 first frame (control bar shown since the first pass)
[ui] t=0.544 epoch=1797207882.698 clock started (audio playing)
[ui] t=1.002 menu Subs open: 關閉  載入中 (current 關閉)
[test-play] subtitle list read in 6230 ms
[ui] t=6.232 subtitle menu: 關閉 nl en fr de it pl pt ru es vi
[ui] subtitles: default en found
[ui] t=6.424 subtitles=en shown cues=26 latency=191.8ms
[ui] t=8.501 menu Subs open: 關閉 nl en fr de it pl pt ru es vi (current en)
frames: shown=289 dropped=0 (0.00%) span=12.09s avg_fps=23.83
exit=0
```
從啟動指令到第一張畫面 3.61 s（882.682 − 879.071，含第一次啟動 headless KWin 的時間），< 5 s。清單在 6.2 s 才到。

**6. 回歸**（`headless.sh ./target/release/nfview test-play 60 --subs tests/fixtures/subs/zh-Hant.vtt`）：
```
frames: shown=1442 dropped=0 (0.00%) span=60.12s avg_fps=23.97
sync (pts - clock, after 1 s): n=1418 mean=-0.9ms p95|err|=2.0ms max|err|=33.1ms; startup max|err|=3.5ms; checkpoints=12 max|err|=10.2ms
queues max: frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s
cdm: nonmono=0 decode_errors=0
exit=0
```
執行時 load average 26.13，有 2 次 `[audio] buffer underrun`。

**7. clippy**（`cargo clippy --lib --bin nfview`）：改到的 4 個檔案只有 `src/mp4.rs` 的 3 個警告：121 行 `collapsible_if`、470 行 2 個 `possible_missing_else`。這 3 行在 main 上就有，本任務只在 121 行的 `children(...)` 後面加了 `?`。`ui.rs`、`engine.rs`、`test_play.rs` 沒有警告。

**Build**：`cargo build --release --bin nfview` → `Finished release profile [optimized]`，只有 `src/player.rs:152` 的 `unused_mut` 警告，main 上就有。

## lead 補充（緊急，優先於上面的步驟）：不可在使用者桌面開視窗

使用者要求：任何測試視窗都不可以開在使用者桌面（`WAYLAND_DISPLAY=wayland-1`、`DISPLAY=:0`）。

1. 所有 GUI 執行一律包在 `~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh` 裡（主 tree 的絕對路徑，worktree 沒有這個檔），例如：
   `~/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 20`
   它在私有的無頭 KWin 上執行，仍用 GPU。`exec` 保留原本的指令列，所以 `tools/measure.sh '^\./target/release/nfview test-play'` 照樣量得到。
2. 禁止用 `xdotool`、`ydotool`、`/dev/uinput`、KWin script 對使用者的工作階段送輸入或讀視窗。這些都會作用在使用者桌面。
3. 需要模擬輸入時，在 `src/ui.rs` 加測試用的腳本輸入（Scope 內）：環境變數 `NFVIEW_UI_SCRIPT`，格式例如 `1.0:key=space;6.0:key=space;8.0:sub=en`（秒數：動作），只在設定時生效，每個動作印一行 log。驗收條件 1、2 用它。G6 以後的任務與 qa 會沿用這個格式，在 Reply 區寫出完整語法。
4. 不截圖。畫面上的訊息（驗收條件 2）用 log 證明：顯示訊息時印一行 `[ui] notice: <內容>`。
5. 如果已經在桌面上跑過視窗，不用重跑之前的結果，但之後的驗收一律用 headless.sh 重跑，並在 Reply 區註明。
