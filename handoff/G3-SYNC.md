**Task ID:** G3-SYNC
**Assignee:** swe-5
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G3-SYNC-swe-5/netflix-linux-poc（分支 G3-SYNC）
**基底:** main 5e3c376（含 G2-AUDIO、G3-VIDEO、DEF-EXIT-SEGV、DEF-CTRLC-UAF、DEF-CDM-EARLY-DESTROY）。`src/engine.rs` 與 `test_play.rs` 的空檔、`lib.rs` 與 `commands/mod.rs` 的清單項目已建好，build 通過。
**Background:** `docs/gui/plan.md` 的 G3 後半。G3-VIDEO 已能用單調時鐘播畫面，G2-AUDIO 已能播音訊並提供樣本計數時鐘（`audio::Pcm::clock`）。本任務把兩者接起來：音訊是主時鐘，畫面依音訊時鐘顯示。設計見 `docs/gui/spec.md`「時鐘與同步」「佇列與記憶體上限」。本任務含第一次效能量測。

**設計決定（lead）:**
1. 只用一個 `Cdm` 實例，只取一次 license。CDM 物件不跨執行緒，所以一個 CDM 執行緒同時處理影片 `decode` 與音訊 `decrypt`。不可為音訊另開第二個 `Cdm`。
2. 執行緒：
   - 下載執行緒 2 條（影片、音訊）：串流 fMP4，拆成 fragment，各用 `sync_channel(2)` 送給 CDM 執行緒。
   - CDM 執行緒：用 `select` 或輪流 `try_recv` 收兩邊的 fragment。音訊優先：PCM 佇列少於 0.5 秒時先處理音訊。影片畫面依 pts 重排後送 `sync_channel(8)` 給 GUI。解密後的 AAC 樣本送給音訊解碼執行緒。
   - 音訊解碼執行緒：`AacDecoder::decode` → `Pcm::push`（`push` 本身在佇列超過 1 秒時阻塞，這就是背壓）。
   - GUI 執行緒：每次重畫讀 `Pcm::clock()`，取 pts ≤ 時鐘的最新一張顯示，更舊的丟棄並計數。下一張比時鐘晚多少，就 `request_repaint_after` 多久。
3. 時鐘原點：影片與音訊的第一個樣本 pts 可能不同（tfdt、edit list）。兩條串流的 pts 都換成秒，以音訊第一個樣本的 pts 為 0。時鐘 = 音訊原點 + `Pcm::clock()`。
4. 輸出延遲：spec 規定時鐘要扣掉輸出延遲。`Pcm::clock()` 目前沒有扣。在 cpal callback 用 `OutputCallbackInfo::timestamp()` 的 `playback - callback` 算延遲，存進 `Pcm`，`clock()` 回傳時扣掉。取不到時延遲當 0，並印一行警告。
5. 音訊還沒開始輸出（`played == 0`）時，GUI 顯示第一張畫面後等待，不前進。
6. 程式放 `src/engine.rs`（不依賴 egui）：下載、CDM 執行緒、音訊解碼執行緒、畫面佇列、時鐘。GUI 只從 engine 取畫面與時鐘。G5、G6 會在 engine 上加暫停與跳轉。
7. 結束與阻塞：`Pcm::push` 在佇列滿時無限等待，cpal stream 失效或視窗關閉時會卡住。在 `Pcm` 加停止旗標，`push` 等待時檢查旗標（或用 `wait_timeout`），engine 結束時設旗標並 `notify_all`。G2-AUDIO review 指出這個問題。
8. 統計時鐘誤差時，不要用「第一次 `clock() > 0` 的牆鐘」當原點。G2-AUDIO 的 10.6 ms 就是這個偏移（第一個 callback 512 frames）。本任務的同步誤差直接比較畫面 pts 與時鐘，不需要牆鐘。
9. 音軌結尾的 PCM 修剪（G2-AUDIO 完整播放多出 512 frames）不在本任務範圍，等 G6 處理片尾（REQ-PLAY-014）時做。
10. CDM 結束順序（DEF-EXIT-SEGV 的根因）：main 進入 `exit()` 時，如果 CDM 執行緒還在 destroy `Cdm`，libwidevinecdm 會 SIGSEGV。engine 結束時必須先讓 CDM 執行緒離開迴圈、drop `Cdm`，再 join 這條執行緒，然後 main 才回傳。視窗關閉、播完、錯誤三條路徑都要照這個順序。
11. 記憶體（G3-VIDEO 實測：只有影片時 PSS 約 290 MiB，加上音訊後可能超過 REQ-PLAY-100 的 300 MiB）：
    - 拿掉影片重排緩衝。G3-VIDEO 實測 CDM 已依顯示順序輸出（前 240 張 nonmono=0），可省約 19 MiB。保留檢查：pts 不遞增時計數，結束時印出 `nonmono=<次數>`，必須是 0。
    - wgpu 用 `PowerPreference::LowPower`（eframe 的 `WgpuConfiguration`）。G3-VIDEO 實測改用內顯少約 17 MiB。影片由 CDM 在 CPU 解碼，GPU 只做轉色，內顯足夠。
    - 查出 G3-VIDEO 量到的 2 個約 60 MiB anon 區塊的來源（`/proc/<pid>/smaps` 依位址對照，或 `heaptrack`）。在 Reply 區寫出結果。
12. 畫面上傳沿用 G3-VIDEO 的 `video_out.rs`，GUI 端只持有下一張畫面。佇列上限依 spec：已解碼畫面 8 張。

**介面備註:** `Cdm::decode` 回傳 `Result<Option<VideoFrame>>`（每次最多一張）。`video_out::VideoOut` 的 `new`、`upload`、`paint` 沿用。`test_video.rs` 的解碼迴圈、`PREBUFFER`、starved 旗標與結束流程可以搬到 engine 重用。CDM 函式庫現在每個程序只載入一次（DEF-CDM-EARLY-DESTROY）。

**Scope:**
- `src/engine.rs`（空檔與 `pub mod` 已建好）
- `src/bin/nfview/commands/test_play.rs`（空檔與清單項目已建好）
- `src/audio.rs`：只改 `Pcm` 與 `AudioOut::open` 的 callback（輸出延遲、限幅）
- `src/video_out.rs`：只在需要讓 engine 送畫面時調整介面
- 需要改 `test_video.rs` 或 `test_audio.rs` 共用程式碼時，先在 Reply 區說明，通知 lead。

**Acceptance Criteria:**（對應 `docs/requirements/player.md`）
1. `nfview test-play 60` 開視窗，播 60 秒 Sintel 1080p 影片與英文音軌。聽得到聲音，畫面流暢。
2. REQ-PLAY-013 同步誤差：每顯示一張畫面，記錄 `畫面 pts − 時鐘`（ms）。結束時印出顯示張數、誤差的平均值、p95 絕對值、最大絕對值。另外從第 5 秒起每 5 秒印一個量測點（共 10 點以上）。每個量測點與 p95 絕對值都小於 50 ms。前 1 秒（啟動）不列入統計，另外印出啟動期的最大值。
3. 印出輸出延遲的值（ms）與取得方式（cpal timestamp 或 0）。
4. 平均 fps 與 24 的差距小於 1。
5. REQ-PLAY-102：丟棄張數 ÷ 總張數 < 1%。
6. REQ-PLAY-103 背壓：結束時印出已解碼畫面佇列（≤ 8 張）、每條串流的影片片段佇列（≤ 2 個 fragment）、PCM 佇列（≤ 1 秒）的最大值。
7. REQ-PLAY-100 第一次效能量測：播放中另開終端機執行 `tools/measure.sh '^\./target/release/nfview test-play' 60`（`test-play` 帶 90 秒以上，確保量測期間都在播放）。貼出輸出，和目標對照（avg CPU ≤ 40%、avg PSS ≤ 300 MiB）。量測時播放視窗不可被蓋住（KWin 會把蓋住的視窗降到約 16 fps）。
8. 超標時，寫下查到的原因與數據（例如 `perf top`、各執行緒 CPU：`top -H -p <pid>`、`/proc/<pid>/smaps_rollup` 的組成）。plan.md 規定超標時先查原因，再做 G4 以後。
9. REQ-PLAY-083 解碼錯誤：CDM 解碼錯誤時跳過該 fragment，log 記錄次數。連續 3 個 fragment 失敗時停止播放，視窗顯示中文訊息。用環境變數 `NFVIEW_INJECT_DECODE_ERR=<fragment 序號,...>` 注入錯誤（只在這個變數存在時生效）。貼出注入 1 次與連續 3 次的輸出。
10. REQ-PLAY-123 音訊削波：`AudioOut` callback 乘上音量後限制在 ±1.0。G2-AUDIO 完整播放量到 peak 1.663。結束時印出送到裝置的 peak（限幅後），值 ≤ 1.0。
13. REQ-PLAY-124 無音訊時退回單調時鐘：沒有音軌或 `AudioOut::open` 失敗時，engine 改用系統單調時鐘。用環境變數 `NFVIEW_NO_AUDIO=1` 模擬。執行 `NFVIEW_NO_AUDIO=1 nfview test-play 60`，每 5 秒印出播放時間與牆鐘的差，60 秒內都小於 0.5 秒。
11. 視窗關閉時，所有執行緒正常結束，程序結束碼 0，沒有 core dump（`coredumpctl list nfview` 沒有新紀錄）。
12. REQ-PLAY-110～112：不印出金鑰；影片只走 `DecryptAndDecodeFrame`；解碼後的畫面與解密後的音訊不寫檔。播放中執行 `ls -l /proc/<pid>/fd`，貼出輸出：除了 GPU、音訊裝置、網路連線、log，沒有其他檔案或管線。

**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `docs/gui/spec.md`（時鐘與同步、佇列與記憶體上限）、`docs/requirements/player.md`（驗收條件列出的 REQ）、`handoff/G3-VIDEO.md` 與 `handoff/G2-AUDIO.md` 的 Reply（實測數據與已知問題）、`src/audio.rs`、`src/video_out.rs`、`src/bin/nfview/commands/test_audio.rs`、`test_video.rs`、`src/cdm.rs`、`src/testcontent.rs`。
3. 實作 `src/engine.rs` 與 `test_play.rs`，依上面的設計決定。
4. `cargo build --release --bin nfview`，`cargo clippy --lib --bin nfview`（新檔不可有警告）。
5. 執行驗收條件 1～13，把輸出貼到 Reply 區。數字從輸出複製。
6. commit：`git commit -m "G3-SYNC: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
7. 通知 lead：`herdr agent prompt w1A:p8 "G3-SYNC 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G3-SYNC.md"`。

**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G3-SYNC-swe-5/netflix-linux-poc && cargo run --release --bin nfview -- test-play 60`

## Reply
