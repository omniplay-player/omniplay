**Task ID:** G2-AUDIO
**Assignee:** swe-1
**Worktree:** ~/Projects/netflix-linux-poc/wt/G2-AUDIO-swe-1/netflix-linux-poc（分支 G2-AUDIO）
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
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/audio.rs`、`src/mp4.rs`（`audio_info`、`fragment_samples`、`read_box`）、`src/testcontent.rs`、`src/bench.rs`（串流下載與 CDM 解密的寫法可以照抄）、`src/cdm.rs` 的 `Cdm::decrypt`。
3. 實作 `test_audio::run`：`Cdm::load(DEFAULT_CDM, &storage_dir())` → `testcontent::license` → 用 ureq 串流 `testcontent::AUDIO_EN` → `audio_info(moov)` → 每個 fragment 用 `fragment_samples` 拆樣本 → `decrypt`（scheme 依 TrackCrypto.scheme）→ `AacDecoder::decode` → `Pcm::push`。最後送 `decode(None)` flush，等佇列播完。
4. `cargo build --release --bin nfview`，執行驗收條件 1～4，把輸出貼到 Reply 區。
5. 沒有聲音時，先查 PipeWire：`pactl list sink-inputs`。stream-restore 可能把新的 stream 設成靜音，用 `pactl set-sink-input-mute <id> 0` 解除，並在 Reply 區記錄。
6. commit：`git commit -m "G2-AUDIO: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
7. 通知 lead：`herdr agent prompt w1A:p2 "G2-AUDIO 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G2-AUDIO.md"`。
**一行試播：** `cd ~/Projects/netflix-linux-poc/wt/G2-AUDIO-swe-1/netflix-linux-poc && cargo run --release --bin nfview -- test-audio 20`

## Reply

**狀態：** 完成。commit `864db8e`（分支 G2-AUDIO）。只改 `src/bin/nfview/commands/test_audio.rs`。`src/audio.rs` 與 `src/mp4.rs` 沒有改，跑起來沒有 bug。沒有新增相依套件。

**音軌資訊：** ASC `11 90 56 e5 00` = AAC-LC，48 kHz，2 ch，帶 SBR sync extension 但 sbrPresentFlag=0，所以是 AAC-LC，1 frame = 1024 樣本。timescale 48000，加密 scheme `cenc`。

**實作要點：**
- 音軌長度：`fragment_samples` 沒有回傳 sample duration，所以在 `test_audio.rs` 內自己解析 trun 的 sample_duration（沒有時用 tfhd default）。音軌長度 = 已送出樣本的 duration 加總 ÷ timescale。
- 帶秒數時，樣本 dts ≥ 秒數就停止送樣本，並關閉下載。
- 時鐘誤差：監看執行緒每 1 ms 檢查一次，`Pcm::clock()` 大於 0 時開始計牆鐘。之後每秒取樣 `clock() - wall`，記錄絕對值的最大值。佇列清空後停止取樣。
- 另外印出 PCM 的 peak/RMS，用來確認不是靜音。

**驗收條件 1～3：** `./target/release/nfview test-audio 20`
```
audio: asc=[11, 90, 56, e5, 00] timescale=48000 scheme=cenc
samples=938 pcm=20.0107s track=20.0107s diff=+0.00ms (+0 frames @48k) played=20.0107s
level: peak=0.925 rms=0.0372 (0 = silence)
clock: max |Pcm::clock() - wall| = 10.6ms over 19 samples
```

**驗收條件 4：** `./target/release/nfview test-audio`（02:28:26 開始，02:43:16 結束）
```
audio: asc=[11, 90, 56, e5, 00] timescale=48000 scheme=cenc
samples=41628 pcm=888.0640s track=888.0533s diff=+10.67ms (+512 frames @48k) played=888.0640s
level: peak=1.663 rms=0.0855 (0 = silence)
clock: max |Pcm::clock() - wall| = 10.6ms over 888 samples
rc=0
```
差距 512 frames，小於 1 個 AAC-LC frame（1024）。推測原因：最後一個樣本的 trun duration 比 1024 短，但解碼器仍輸出完整 1024 樣本。沒有修剪尾端。

**聲音：** 我無法親自聽。播放時 `pactl list sink-inputs` 顯示 `PipeWire ALSA [nfview]`：`Corked: no`、`Mute: no`、音量 100%。預設 sink `alsa_output.pci-0000_06_00.6.analog-stereo` 沒有靜音，音量 70%。沒有執行 `set-sink-input-mute`。RMS 不是 0。請 lead 用一行試播確認聽得到聲音。

**驗收條件 5：** 解密後的音訊與 PCM 只放在記憶體（`plain`、`pcm` Vec 與 `Pcm` 佇列），沒有寫檔。

**請 lead 注意：**
1. 完整播放的 peak=1.663，超過 1.0。libavcodec 的 AAC float 輸出本來就可能超過 ±1。`AudioOut` 沒有限幅，所以送到裝置時可能削波。是否在 callback 加 clamp，由 lead 決定（`src/audio.rs`）。
2. 第一次完整播放在中途收到 SIGTERM（exit 143）。log 只有一行 cpal `A buffer underrun or overrun occurred.`。訊號來源不明，不是程式自己結束。重跑一次正常完成。underrun 警告推測是 stream 開始時佇列還沒有資料。
3. 建議之後在 `FragSample` 加 `dur` 欄位（Scope 外，沒有改），`test_audio.rs` 的 trun 解析就可以刪掉。
