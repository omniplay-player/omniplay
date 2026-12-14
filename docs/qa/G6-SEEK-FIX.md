# qa 報告：G6-SEEK-FIX

- **Issue：** issue #15（合併 `4426e6d`，測試報告 `97b7a65`）
- **版本：** 條件 2 用 main `683db11`。條件 3、4 用 11:07 的 main 執行檔（`cd751bc` 之前，含 `4426e6d`）。條件 1、5 用 main `e4dfafc`。
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，加 `NFVIEW_AUDIO_STATS=1`。網路錯誤只用 `NFVIEW_INJECT_NET_ERR`。不播 Netflix。load average 4.7～21。
- **結論：** 條件 1、2、4、5 PASS。條件 3 的注入部分 PASS。條件 3 的「暫停 60 s 後第一次續傳不等 1 s」在實測中觀察不到，只有單元測試佐證，請 pm 判定。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 單元測試 | PASS | 項目 1 `partial_reads_still_reach_net_error`。項目 2 `dropped_connection_reconnects_at_once_then_waits_1s`、`connect_failure_waits_from_the_first_retry`。項目 3 `fragment_size_over_limit`。項目 4 `old_generation_frames_not_counted_after_reset`。項目 5 `play_limit_counts_wall_play_time`。項目 6 `pssh_only_from_widevine`。都 ok |
| 2 `test-seek` 回歸 | PASS | G6-SEEK 的腳本重跑，結果見 `docs/qa/G6-SEEK.md` 的「重測」。條件 1 的 `resume_ms` 超過門檻屬於 G6-SEEK 的效能項目，pm 以低負載重跑判定 |
| 2 最後動作是跳轉 | PASS | 見「pending」。`seek=100` 後 0.5 s quit，有 `pending=1` 那一行 |
| 2 每個動作都有報告 | PASS | G6-SEEK 條件 2 的腳本 21 個動作，2 次執行各 21 行 `target=`。`back=10` 也有自己的行 |
| 3 網路注入 | PASS | 見「網路注入」。audio 與 video 各重試 3 次後暫停，顯示網路錯誤。52 s 按播放，`resume_ms=933`（≤ 5000） |
| 3 暫停 60 s 後播放 | 無法觀察 | 見「暫停 60 s」 |
| 4 `test-play 30` | PASS | 結束碼 0，`dropped=1 (0.14%)`，`p95|err|=7.0ms`，`nonmono=0` |
| 5 `cargo test`、clippy | PASS | `230 passed; 0 failed; 1 ignored`。`audio.rs` 的警告 1 個（G6-SEEK 時已有）。`engine.rs`、`testcontent.rs`、`test_seek.rs` 0 個 |
| core dump | 沒有 | — |

## pending

```
[seek] t=3.036 action=seek=300 pos=0.542
[seek] t=8.021 action=seek=100 pos=303.917
[seek] t=8.522 action=quit pos=100.000
[seek] target=300.000 clamped=300.000 first_pts=300.000 frame_ms=503 resume_ms=1050 sync_p95_2s=1.1 from=0.542
[seek] target=100.000 clamped=100.000 first_pts=- frame_ms=- resume_ms=- sync_p95_2s=- from=303.917 pending=1
```

## 網路注入

`NFVIEW_INJECT_NET_ERR=20:30:media`，腳本 `52:play;62:quit`：

```
[netinject] network errors from 20.0 s for 30.0 s, scope media
[engine] download audio retry 1/3: injected network error (media)
[engine] download video retry 1/3: injected network error (media)
...
[engine] download audio failed after 3 retries: injected network error (media); paused (network error)
[engine] paused: 網路中斷，已暫停播放。請檢查網路後按播放繼續。
[engine] download video failed after 3 retries: injected network error (media); paused (network error)
[engine] resume after the network error: reconnecting at 25.678s
[seek] target=25.678 clamped=25.678 first_pts=25.708 frame_ms=881 resume_ms=933 sync_p95_2s=0.1 from=25.678
```

- 結束碼 0，`dropped=0 (0.00%)`，`p95|err|=1.1ms`，`nonmono=0`。

## 暫停 60 s

- 腳本 `3:pause;63:play;70:quit`。做了 2 次：開播前暫停 1 次，播放中暫停 1 次。
- 2 次都沒有 reconnect 行。暫停 60 s 期間，測試伺服器沒有中斷連線，所以沒有續傳的動作可以量。
- 播放後 0.2 s 就有音訊 stats（`frames=11264`），下一行起 `frames=48128`，沒有等待。結束碼 0，`dropped=0 (0.00%)`。
- 斷線後立刻重連、第二次等 1 s 的行為，只有單元測試 `dropped_connection_reconnects_at_once_then_waits_1s` 佐證。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/fix2.log` 與同目錄的 `fix2/`、`bset/test.log`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:59～18:02
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。load 約 3～5。
- **結論：** 條件 2、3、4 的重測項目 PASS。「暫停 60 s 後第一次續傳」仍觀察不到。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 最後動作是跳轉 | PASS | `seek=100` 後 0.5 s quit，有 `pending=1` 那一行 |
| 3 網路注入 | PASS | 重試後暫停，52 s 按播放，在 25.675 s 重連，`resume_ms=1299`（≤ 5000） |
| 3 暫停 60 s 後播放 | 觀察不到 | 暫停 60 s 後播放，7 s 內前進 6.953 s。沒有網路中斷，所以看不到續傳的等待 |
| 4 `test-play 30` | PASS | rc=0，`dropped=0 (0.00%)`，`p95|err|=0.6ms`，`nonmono=0` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
