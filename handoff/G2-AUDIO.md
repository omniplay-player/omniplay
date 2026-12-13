**Task ID:** G2-AUDIO
**Assignee:** swe-1
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/G2-AUDIO-swe-1/netflix-linux-poc（分支 G2-AUDIO）
**Background:** `docs/gui/plan.md` 的 G1 與 G2。lead 已寫好 `src/audio.rs`（AacDecoder：libavcodec AAC 解碼 + libswresample 轉 f32 stereo 48 kHz；AudioOut/Pcm：cpal 輸出與樣本計數時鐘）與 `src/mp4.rs` 的 `audio_info`（從 esds 取 AudioSpecificConfig）。這兩段已能編譯，但還沒實際跑過。
**Scope:**
- 主要：`src/bin/nfview/commands/test_audio.rs`
- 有 bug 時可以修：`src/audio.rs`、`src/mp4.rs` 的 `audio_info` 與 `desc_len`
**Acceptance Criteria:**
1. `nfview test-audio 20` 播出 20 秒 Sintel 英文音軌，聽得到聲音。
2. 結束時印出一行統計：解碼後的 PCM 長度（秒）、音軌長度（秒，由 trun 樣本時長加總 ÷ timescale）、兩者差距。差距小於 1 個 AAC frame（HE-AAC 2048 樣本、AAC-LC 1024 樣本）。
3. 結束時印出時鐘誤差：`Pcm::clock()` 與牆鐘（從第一個樣本送進 cpal 起算）的差距，每秒取樣一次，印出最大值。最大值小於 50 ms。
4. `nfview test-audio`（不帶秒數）播完整條音軌，條件 2 同樣成立。
5. 解密後的音訊不寫檔。
**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/audio.rs`、`src/mp4.rs`（`audio_info`、`fragment_samples`、`read_box`）、`src/testcontent.rs`、`src/bench.rs`（串流下載與 CDM 解密的寫法可以照抄）、`src/cdm.rs` 的 `Cdm::decrypt`。
3. 實作 `test_audio::run`：`Cdm::load(DEFAULT_CDM, &storage_dir())` → `testcontent::license` → 用 ureq 串流 `testcontent::AUDIO_EN` → `audio_info(moov)` → 每個 fragment 用 `fragment_samples` 拆樣本 → `decrypt`（scheme 依 TrackCrypto.scheme）→ `AacDecoder::decode` → `Pcm::push`。最後送 `decode(None)` flush，等佇列播完。
4. `cargo build --release --bin nfview`，執行驗收條件 1～4，把輸出貼到 Reply 區。
5. 沒有聲音時，先查 PipeWire：`pactl list sink-inputs`。stream-restore 可能把新的 stream 設成靜音，用 `pactl set-sink-input-mute <id> 0` 解除，並在 Reply 區記錄。
6. commit：`git commit -m "G2-AUDIO: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
7. 通知 lead：`herdr agent prompt w1A:p2 "G2-AUDIO 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G2-AUDIO.md"`。
**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/G2-AUDIO-swe-1/netflix-linux-poc && cargo run --release --bin nfview -- test-audio 20`

## Reply
