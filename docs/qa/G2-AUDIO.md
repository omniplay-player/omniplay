# QA 報告：G2-AUDIO

- **判定：** PASS（條件 1 待人耳確認）
- **版本：** main `e38b31b`（合併 commit `a3c267e`）。不是 rc。出 rc 後要用 `nfview-rc` 重測。
- **執行檔：** 主 tree 的 `target/release/nfview`
- **日期：** 2026-12-14
- **Netflix 實測：** 沒有執行。本任務只用 Sintel 公開測試內容。

## 準備

1. 在主 tree 執行 `cargo build --release --bin nfview`。結果：`Finished`，沒有重新編譯。執行檔與 main 一致。

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. `test-audio 20` 聽得到聲音 | 待人耳確認 | qa 不能聽。播放時 PipeWire stream 正常輸出，PCM 不是靜音。見「聲音」 |
| 2. 20 秒的 PCM 與音軌差距小於 1 frame | PASS | `diff=+0.00ms (+0 frames @48k)` |
| 3. 時鐘最大誤差小於 50 ms | PASS | 20 秒：10.6ms。完整播放：14.6ms |
| 4. 完整播放，條件 2 成立 | PASS | `diff=+10.67ms (+512 frames @48k)`。AAC-LC 1 frame 是 1024 樣本 |
| 5. 解密後的音訊不寫檔 | PASS | strace 沒有寫入一般檔案。見「寫檔檢查」 |

## 實測輸出

`./target/release/nfview test-audio 20`：

```
audio: asc=[11, 90, 56, e5, 00] timescale=48000 scheme=cenc
samples=938 pcm=20.0107s track=20.0107s diff=+0.00ms (+0 frames @48k) played=20.0107s
level: peak=0.925 rms=0.0372 (0 = silence)
clock: max |Pcm::clock() - wall| = 10.6ms over 19 samples
rc=0
```

`./target/release/nfview test-audio`（03:24:40 開始，03:39:31 結束）：

```
audio: asc=[11, 90, 56, e5, 00] timescale=48000 scheme=cenc
samples=41628 pcm=888.0640s track=888.0533s diff=+10.67ms (+512 frames @48k) played=888.0640s
level: peak=1.663 rms=0.0855 (0 = silence)
clock: max |Pcm::clock() - wall| = 14.6ms over 888 samples
rc=0
```

## 聲音

播放 20 秒時，執行 `pactl list sink-inputs` 的結果：

- `PipeWire ALSA [nfview]`：`Corked: no`、`Mute: no`、音量 100%。
- 預設 sink `alsa_output.pci-0000_06_00.6.analog-stereo`：`Mute: no`、音量 65%。

RMS 是 0.0372，不是 0。要由使用者用耳朵確認有沒有聲音。

## 寫檔檢查

完整播放時用 strace 記錄 `openat`、`creat`、`rename`、`renameat2`：

```
strace -f -e trace=openat,creat,rename,renameat2 -o full.strace ./target/release/nfview test-audio
```

用寫入旗標（`O_WRONLY`、`O_RDWR`、`O_CREAT`）開啟的路徑只有 2 個：

```
"/proc/self/task/34606/comm"
"/proc/self/task/34607/comm"
```

這 2 個是設定執行緒名稱，不是一般檔案。沒有寫入音訊檔。

## 待處理

- 完整播放的 peak 是 1.663，超過 1.0。`src/audio.rs` 的 callback 沒有限幅，可能削波。由 lead 決定要不要修。
- 完整播放的差距是 512 frames。小於條件的 1024，但尾端沒有修剪。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:23～17:38
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** 條件 2～5 PASS。條件 1 仍待人耳確認。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 20 秒 PCM 與音軌差距 | PASS | `diff=+0.00ms (+0 frames @48k)`，`samples=938` |
| 3 時鐘最大誤差 < 50 ms | PASS | 20 秒：0.7 ms。完整播放：34.2 ms |
| 4 完整播放 | PASS | `diff=+10.67ms (+512 frames @48k)`，小於 1 個 AAC frame（1024 樣本） |
| 5 不寫檔 | PASS | 完整播放的寫入只有 `/dev/null`、`/dev/tty`、`/proc/self/task/N/comm` |

- v0.2.0-rc.1 時（load 約 15）完整播放的時鐘最大誤差是 141.3 ms。rc.2 時 load 較低，是 34.2 ms。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
