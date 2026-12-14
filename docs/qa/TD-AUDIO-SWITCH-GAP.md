# qa 報告：TD-AUDIO-SWITCH-GAP

- **Issue：** issue #36（合併 `eb8281d`）
- **版本：** main `e4dfafc`（含 TD-AUDIO-SWITCH-GAP 與 TD-SWITCH-END）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，加 `NFVIEW_AUDIO_STATS=1`。load average 9～32。
- **結論：** PASS（驗收條件 1～6）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 切換 5 次（間隔 6 s） | PASS | 見下表。第 1 次 `gap_ms=608`，有 `audio switch gap 608 ms: the old track's PCM ran out before the new track was ready`。其他 4 次 `gap_ms=0`。`resume_ms` 958～1613，都 ≤ 2000。`sync_p95_2s` 0.1～1.1 ms |
| 2 stats | PASS | 第 2～5 次切換前後每行 `frames` 46592～48128，沒有中斷。第 1 次切換後第 1 行（扣除）是 `frames=20480`，下一行 46592。每次在 1 s 內換成新語言，`rms_src` -26.3～-31.0 dBFS |
| 3 切換後 0.5 s 內跳轉、再切換 | PASS | 見「條件 3」。沒有 panic，最後的音軌是最後一次選的 `it` |
| 4 G6-SEEK 腳本回歸 | PASS | 條件 3（範圍）、6（連續跳轉）、7（音軌）的動作與結果和 G6-SEEK 時相同。`test-play 30`：結束碼 0，`dropped=0 (0.00%)`，`p95|err|=3.3ms`，`nonmono=0`。`test-index video`：`tfdt: 10/10 match`。`test-audio 20`：`diff=+0.00ms` |
| 5 單元測試 | PASS | `audio::tests::switch_at_first_new_sample`（切換點）、`old_pcm_runs_out_first_waits`（舊 PCM 播完時等待）、`switch_cancelled_by_new_generation`（generation 取消），另有 `switch_respects_the_queue_cap`、`switch_drops_new_samples_before_the_clock` |
| 6 `cargo test`、clippy | PASS | `230 passed; 0 failed; 1 ignored`。clippy 的警告在 `audio.rs`（1 個，G6-SEEK 時已有）、`cdm.rs`、`ffdec.rs`、`mp4.rs`、`netflix.rs`、`player.rs`、`test_audio.rs`。`engine.rs` 0 個 |

## 條件 1

```
[track] lang=es clock=2.880 frame_ms=- resume_ms=1613 gap_ms=608 sync_p95_2s=0.1
[track] lang=fr clock=8.280 frame_ms=- resume_ms=960 gap_ms=0 sync_p95_2s=0.1
[track] lang=it clock=14.280 frame_ms=- resume_ms=960 gap_ms=0 sync_p95_2s=0.1
[track] lang=de clock=20.280 frame_ms=- resume_ms=960 gap_ms=0 sync_p95_2s=0.1
[track] lang=en clock=26.280 frame_ms=- resume_ms=958 gap_ms=0 sync_p95_2s=1.1
```

- stats 的位置連續（例如 2.473 → 3.473 → 3.906 → 4.865），切換前後的時間差 < 1 s。
- 整段 `dropped=0 (0.00%)`，`p95|err|=0.1ms`。

## 條件 3

腳本 `5:track=es;5.3:seek=60;12:track=fr;12.3:track=de;20:track=it;20.4:seek=200;27:quit`（Angel One 片長 60 s，`seek=60` 與 `seek=200` 都到片尾）：

- `es` 之後 0.3 s 跳轉：`es` 的事件 `superseded=1`。
- `fr` 之後 0.3 s 再切 `de`：`fr` 的事件 `superseded=1`。`de` 完成，`gap_ms=885`，有 gap 的說明行。
- `it` 之後 0.4 s 跳轉：最後的 stats 是 `track=it`。
- `ended=1 played=59.980`，結束碼 0。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/bset.log` 與同目錄的 `bset/`（本機，沒有 commit）。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。
- **日期：** 2026-12-14 22:52～23:02
- **結論：** PASS（條件 1～4）。條件 5、6 是原始碼項目，rc build log 的 `cargo test` 是 lib 265 passed。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 切換 5 次（間隔 6 s） | PASS | `gap_ms` 21、0、245、0、0，`resume_ms` 960～1259。2 次有 gap 時都有 `audio switch gap` 的說明行 |
| 2 stats | PASS | `frames: shown=800 dropped=0 (0.00%)`，`p95\|err\|=2.2ms` |
| 3 切換後跳轉、再切換 | PASS | t3：前 3 個切換 `superseded=1`，最後的 `de` 有 `resume_ms=1298 gap_ms=1270`。結束碼 0，沒有 panic |
| 4 G6-SEEK 回歸 | PASS | 範圍（c3a、c3b）、連續跳轉（c6 2 次：前 4 個 `superseded=1`，第 5 個有數字）結束碼都是 0，`dropped=0` |
| 4 暫停 60 s 後繼續 | PASS | `test-seek "8:pause;68:play;75:quit"` 2 次，結束碼 0 |

- t1 開始時 load 30.02，t3 是 38.44（同時有 Netflix 的 b3a 與其他角色的 build）。第 1 次切換的 `gap_ms=21`、第 3 次 `245` 只記錄。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
