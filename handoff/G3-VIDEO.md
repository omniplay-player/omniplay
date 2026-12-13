**Task ID:** G3-VIDEO
**Assignee:** swe-2
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G3-VIDEO-swe-2/netflix-linux-poc（分支 G3-VIDEO）
**Background:** `docs/gui/plan.md` 的 G3 前半：先把 CDM 解碼的畫面用 wgpu 顯示出來，依系統單調時鐘照 fps 播放。和音訊時鐘同步是下一個任務（G3-SYNC），本任務不做。設計見 `docs/gui/spec.md`「畫面輸出」。
**Scope:**
- `Cargo.toml`、`Cargo.lock`（加 `eframe`，用 wgpu 後端；需要時加 `egui-wgpu`、`wgpu`、`bytemuck`）
- `src/video_out.rs`：三張 R8 貼圖（Y 全尺寸，U、V 一半）、`queue.write_texture` 上傳、WGSL shader 用 BT.709 limited range（16–235）轉 RGB、依視窗等比例縮放、空白處黑色。用 `egui_wgpu` 的 paint callback 畫在 egui 底層。
- `src/bin/nfview/commands/test_video.rs`
**Acceptance Criteria:**
1. `nfview test-video 60` 開一個視窗，播 60 秒 Sintel 1080p（內容 1920x818），畫面流暢、顏色正確（膚色與天空正常，不偏綠或偏紫）。
2. 結束時印出：顯示張數、丟棄張數、平均 fps。平均 fps 與串流 fps（24）差距小於 1。
3. 只在有新畫面時重畫（用 `request_repaint_after`），不要每個 vsync 都重畫。
4. 效能：播放中執行 `tools/measure.sh '^\./target/release/nfview test-video' 30`，貼出 CPU 與 PSS。目標 CPU 35% 以下、PSS 250 MiB 以下。量測時不要讓其他視窗蓋住播放視窗。KWin 會把蓋住的視窗降到約 16 fps。超標時寫下你查到的原因。
5. 解碼後的畫面不寫檔。驗證顏色可以截一張 Sintel 視窗的圖自己看，看完立刻刪除。
**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/bench.rs`（CDM 解碼、Annex B 轉換、補 SPS/PPS 的寫法可以照抄）、`src/cdm.rs`（`init_video_h264`、`decode`、`VideoFrame` 是 packed I420）、`src/player.rs` 的 `decode_video_stream`（重排緩衝 8 張）、`src/testcontent.rs`。
3. 解碼執行緒：整個 `Cdm` 留在這個執行緒（CDM 物件不跨執行緒）。`Cdm::load` → `testcontent::license` → 串流 `testcontent::VIDEO_1080P` → `video_info` → `init_video_h264(w, h, &[], false)` → 解碼 → 依 pts 重排 → `sync_channel(8)` 送給 UI。
4. UI：eframe 視窗，依單調時鐘與 pts（÷ timescale）決定顯示哪一張；比時鐘舊的畫面丟棄並計數。
5. `cargo build --release --bin nfview`，執行驗收條件 1～4，輸出貼到 Reply 區。在 Reply 區列出新增套件與版本。
6. commit：`git commit -m "G3-VIDEO: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
7. 通知 lead：`herdr agent prompt w1A:p2 "G3-VIDEO 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G3-VIDEO.md"`。
**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G3-VIDEO-swe-2/netflix-linux-poc && cargo run --release --bin nfview -- test-video 60`

## Reply
