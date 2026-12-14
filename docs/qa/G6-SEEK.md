# qa 報告：G6-SEEK

- **Issue／PR：** issue #3，PR #12（合併 commit `4b5af3d`，main `88432bd`）
- **版本：** main `6e0be4b`（含 `4b5af3d`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，加 `NFVIEW_AUDIO_STATS=1`。聲音送 `nfnull`。測試內容從 `storage.googleapis.com` 下載。測試期間 load average 約 27～35（其他 agent 在 build）。
- **結論：** FAIL。條件 1、2 的 `resume_ms` ≤ 1000 沒有達到。條件 3～11 通過。條件 12 還沒量（要等負載降低）。
- **重測結論（12:40，用現行 REQ 的門檻）：** 條件 1 FAIL。條件 2、5 PASS。條件 12 無效（負載高）。見「重測」一節。

## 重測（依 REQ-PLAY-021、023）

- **執行檔：** main `683db11`（含 G6-SEEK-FIX `97b7a65`）。條件 12 用 main `9c5e9df`，對照 `4b5af3d^1`。
- **門檻：** 目標在 fragment 開頭（Sintel 是 4 s 的倍數）時 ≤ 1000 ms，其他 ≤ 3000 ms。暫停中跳轉用 `frame_ms`，門檻相同。
- **負載：** 腳本等 load < 8，最多等 15 分鐘。條件 1 開始時沒有降到 8 以下。
- **低負載再測：** 17:37 完成，見「低負載再測」一節。條件 1 FAIL（fragment 開頭 6 筆中 3 筆 > 1000 ms）。條件 12 的 2 回不一致，等第 3、4 回。pm 以低負載的結果判定。
- **`superseded=1` 的判定（lead 決定 47）：** A 類（`resume_ms` 有數字）計入 `resume_ms` 判定，`sync_p95_2s` 不計入。B 類（`resume_ms=-`）不計入，另查腳本間隔。

| 執行 | 總筆數 | A 類 | B 類 | B 類比例 |
|---|---|---|---|---|
| 條件 1 第 1 次 | 10 | 0 | 0 | 0% |
| 條件 1 第 2 次 | 10 | 1（793.4，3346 ms，超過 3000） | 0 | 0% |
| 條件 2 第 1 次 | 21 | 19（最大 2092 ms） | 0 | 0% |
| 條件 2 第 2 次 | 21 | 18（最大 2233 ms） | 0 | 0% |

- 4 次執行都沒有 B 類，量測成立（B 類 ≤ 20%）。套用決定 47 後，上表的判定不變。
- 條件 2 的 A 類行的 `sync_p95_2s` 不計入。計入的 5 行（非 `superseded`）是 0.1～3.0 ms。

| 條件 | 結果 | 數值 | load（1 分鐘） |
|---|---|---|---|
| 1 fragment 開頭（96、400、716） | FAIL | 第 1 次 802、1018、984。第 2 次 632、1345、1765。6 筆中 3 筆 > 1000 | 16.2～20.8 |
| 1 其他 7 個目標 | FAIL | 14 筆中 13 筆 ≤ 3000（600～2384）。1 筆 > 3000：第 2 次的 793.4，3346 ms（`superseded=1`） | 16.2～20.8 |
| 1 位置與同步 | PASS | `first_pts` 誤差 ≤ 0.025 s。`sync_p95_2s` 0.1～3.0 ms | — |
| 2 `fwd=10`、`back=10` | PASS | 2 次共 42 筆，最大 2233 ms，都 ≤ 3000。`first_pts` 誤差 ≤ 0.042 s | 4.7～12.6 |
| 5 暫停中跳轉到 300 s | PASS | `frame_ms` 720、671（300 s 是 fragment 開頭，門檻 1000） | 12.6～14.2 |
| 12 效能 | 無效 | 改前 CPU 40.8%、42.6%，PSS 259、258 MiB。改後 CPU 40.5%、42.0%，PSS 301、265 MiB。各 30 s | 32～37 |

條件 1 的 `resume_ms`（ms）：

| 目標 | fragment 開頭 | 門檻 | 第 1 次 | 第 2 次 |
|---|---|---|---|---|
| 309.7 | 否 | 3000 | 1230 | 1174 |
| 96.0 | 是 | 1000 | 802 | 632 |
| 420.1 | 否 | 3000 | 634 | 600 |
| 443.7 | 否 | 3000 | 1936 | 1226 |
| 400.0 | 是 | 1000 | 1018 | 1345 |
| 548.9 | 否 | 3000 | 1216 | 1090 |
| 460.7 | 否 | 3000 | 1888 | 1347 |
| 793.4 | 否 | 3000 | 2384 | 3346 |
| 716.0 | 是 | 1000 | 984 | 1765 |
| 652.4 | 否 | 3000 | 924 | 966 |

- 2 次執行都 rc=0，沒有 panic。`dropped` 0.00%、0.22%，`nonmono=0`。
- 條件 5 暫停期間的 stats 都是 `frames=0`。`play` 後下一行起 `frames` 約 48128，`rms_src` -15.5～-18.8 dBFS。
- 條件 12：負載 32～37 時，改前與改後的差異在量測誤差內，不能判定。等 load < 4 時再量。
- 測試內容從 `storage.googleapis.com` 下載，`resume_ms` 包含下載時間。

## 低負載再測（16:21～17:37）

- **執行檔：** main `ab7a4ea`。條件 12 的對照是 `4b5af3d^1`（另一個 worktree 的 build）。
- **負載：** 每次都經 `tools/lowload.sh --max 4 --hold 30`，6 次都是 `lowload=1`，`load_max` 2.14～3.83。
- 條件 1 的 2 次執行都沒有 `superseded=1`，也沒有 B 類（`resume_ms=-`）。2 次都 rc=0，沒有 panic，`dropped` 0.22%。

| 條件 | 結果 | 數值 |
|---|---|---|
| 1 fragment 開頭（96、400、716） | FAIL | 6 筆中 3 筆 > 1000：第 1 次 716.0 是 1262 ms。第 2 次 96.0 是 1091 ms，716.0 是 1292 ms |
| 1 其他 7 個目標 | PASS | 14 筆都 ≤ 3000，最大 2014 ms（793.4） |
| 1 位置與同步 | PASS | `first_pts` 誤差 ≤ 0.025 s，`sync_p95_2s` 都是 0.1 ms |
| 12 效能 | 第 2 回 PASS，第 1 回超過 | 見下表 |

條件 1 的 `resume_ms`（ms）：

| 目標 | fragment 開頭 | 門檻 | 第 1 次 | 第 2 次 |
|---|---|---|---|---|
| 309.7 | 否 | 3000 | 1388 | 1509 |
| 96.0 | 是 | 1000 | 923 | 1091 |
| 420.1 | 否 | 3000 | 548 | 553 |
| 443.7 | 否 | 3000 | 1717 | 1716 |
| 400.0 | 是 | 1000 | 775 | 887 |
| 548.9 | 否 | 3000 | 1382 | 1304 |
| 460.7 | 否 | 3000 | 1680 | 1555 |
| 793.4 | 否 | 3000 | 2014 | 2009 |
| 716.0 | 是 | 1000 | 1262 | 1292 |
| 652.4 | 否 | 3000 | 1179 | 1137 |

- 測試內容從 `storage.googleapis.com` 下載，`resume_ms` 包含下載時間。716.0 在 2 次都超過 1000 ms。

條件 12（`test-play 50`，第 8 秒起量 30 秒）：

| 回 | 改前 CPU | 改後 CPU | 差 | 改前 PSS | 改後 PSS | 差 | 判定（≤ 2 個百分點、≤ 10 MiB） |
|---|---|---|---|---|---|---|---|
| 1 | 25.5% | 31.0% | +5.5 | 263 MiB | 266 MiB | +3 | CPU 超過 |
| 2 | 25.5% | 25.2% | -0.3 | 305 MiB | 309 MiB | +4 | PASS |

- 4 次都 `partial=0`，`dropped` 0.00%。
- 第 1 回改後的量測在 17:16:59～17:17:29。最後 4 秒和 RC-v0.2.0 第 3 次的 Netflix 啟動（17:17:25 起）重疊。`lowload.sh` 只看 load，不知道有其他播放。
- 2 回結果不一致。Netflix 租約結束後（18:50 之後），qa 加量第 3、4 回，結果補在本節。判定由 pm 決定。

## 結果（第 1 次測試）

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 跳轉 10 個目標 | FAIL | `first_pts` 誤差 ≤ 0.025 s，PASS。`sync_p95_2s` 1.3～12.1 ms，PASS。`resume_ms` 2 次執行共 19 筆，全部 > 1000（1097～3670） |
| 2 `fwd=10`、`back=10` 各 10 次 | FAIL | 時鐘變化（`clamped − from`）都是 10.000 s，PASS。`resume_ms` 19 筆中只有 2 筆 ≤ 1000（974、763），其餘 1007～2439。1 筆沒有 `resume_ms`（`superseded=1`） |
| 3 範圍 | PASS | 2.125 s 時 `back=10`：`target=-7.875 clamped=0.000 first_pts=0.000`。878 s 後 `fwd=10`：`ended=1 played=888.041` |
| 4 片尾 | PASS | 2 次都 `ended=1 played=888.039 duration=888.000`（差 0.039 s）。程序在腳本 `quit`（t=20）結束，結束碼 0，沒有錯誤訊息 |
| 5 暫停中跳轉 | PASS（計時見附註） | `first_pts=300.000`。暫停期間跳轉後的 4 行 stats 都是 `frames=0 rms_src=-inf`。`play` 後 `rms_src` -15.5～-18.6 dBFS，正常播放 |
| 6 連續跳轉 | PASS | 2 次執行，0.2 秒間隔 5 次 `seek`。前 4 次 `superseded=1`，只有 `seek=500` 生效（`first_pts=500.000`）。之後 p95 0.1 ms，沒有 panic |
| 7 切換音軌 | PASS | 見「條件 7」 |
| 8 網路 | PASS | 見「條件 8」 |
| 9 長時間暫停 | PASS | 暫停 120 秒後 `play`。下一行 stats 已有 `frames=24576`。7 秒後位置從 0.922 到 7.875 |
| 10 回歸 | PASS | `test-play 30`：結束碼 0，`dropped=1 (0.14%)`，p95 5.1 ms，`frames=8/8`，`nonmono=0`。`test-index video`：`tfdt: 10/10 match; range requests: 11 (all 206)`。`test-audio 20`：`diff=+0.00ms (+0 frames @48k)`。兩者和 G6-SEEK 前的 main（a471b3d）相同 |
| 11 單元測試、clippy | PASS | `test result: ok. 102 passed; 0 failed`。含 `set_clock_forward`、`set_clock_backward`、`view_drops_old_generation`、`stale_generation_dropped`、`sample_total_limited_over_trafs`、`dts_overflow_is_an_error`、`trex_default_duration_used`。clippy 警告的檔案和 a471b3d 相同，只有行號移動 |
| 12 效能 | 未測 | load average 約 30 時量到的值不能比較。負載降低後再量 |
| core dump | 沒有 | 測試前 0，測試後 0 |

## 條件 1、2 的 resume_ms

條件 1（同一組 10 個目標，固定種子 20261214，跑 2 次）：

| 目標 | 第 1 次 | 第 2 次 |
|---|---|---|
| 83.7 | -（`superseded=1`） | 2945 |
| 297.5 | 1528 | 1734 |
| 758.7 | 1227 | 1352 |
| 209.0 | 1813 | 1395 |
| 825.1 | 2519 | 2475 |
| 591.0 | 2926 | 1892 |
| 260.9 | 1440 | 1764 |
| 479.2 | 3670 | 2279 |
| 562.1 | 2109 | 2032 |
| 26.5 | 1635 | 1723 |

- 第 1 次的第 1 個目標在 5 秒後的下一次 `seek` 前還沒恢復，所以沒有 `resume_ms`。
- swe 在 PR #12 也報告條件 1、2「部分未達」（1012～2773 ms，瓶頸是網路）。platform 冒煙測試有 2 筆超過 1000。
- qa 的測試期間負載高、從網路下載，數字可能偏高。但 3 個來源都超過門檻，qa 判定 FAIL，是否接受由 pm 與 lead 決定。

## 條件 5 附註

`test-seek` 的輸出沒有「暫停中第一張畫面出現的時間」。`first_pts=300.000` 有印出，但 `resume_ms=4061` 是從跳轉算到 `play` 之後恢復，包含 4 秒暫停。「1 秒內」無法從輸出確認。

## 條件 7

音軌清單：`[seek] audio tracks: en es fr it de`。MPD（`angel-one-widevine/dash.mpd`）的音軌 AdaptationSet 語言也是 en、es、fr、it、de（每個語言 2 個 AdaptationSet）。

| 切換 | 切換時位置 | 下一行 stats | `rms_src` |
|---|---|---|---|
| es | 1.640 | `t=2.528 track=es` | -30.4 |
| fr | 4.800 | `t=5.774 track=fr` | -28.0 |
| it | 8.040 | `t=8.960 track=it` | -33.8 |
| de | 11.240 | `t=11.936 track=de` | -23.7 |
| en | 14.240 | `t=14.555 track=en` | -25.4 |
| de | 17.840 | `t=18.219 track=de` | -29.0 |
| en | 21.520 | `t=22.091 track=en` | -29.3 |

- 7 次都在 1 秒內換成該語言，`rms_src` 都 > -60 dBFS。
- stats 的位置連續，沒有跳動（時鐘差 < 1 s）。整段 `p95|err|=0.1ms`，`dropped=0`。

## 條件 8

```
[netinject] network errors from 10.0 s for 20.0 s, scope media,msl,catalog
[engine] download audio retry 1/3 ... retry 3/3
[engine] download video retry 1/3 ... retry 3/3
[engine] paused: 網路中斷，已暫停播放。請檢查網路後按播放繼續。
[engine] resume after the network error: reconnecting at 17.680s
[seek] target=17.680 clamped=17.680 first_pts=17.708 resume_ms=1341 sync_p95_2s=0.1 from=17.680
```

audio 與 video 各重試 3 次後暫停。32 秒時 `play`，1.341 秒後恢復，位置差 0.028 s。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/seek.log` 與同目錄的 `seek/`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）。第 5 次用 `nfview-rc` 播 Netflix
- **日期：** 2026-12-14 17:46～18:02
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。load 約 3～5。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **結論：** 條件 1 的 fragment 開頭項目未達門檻（和 main 的低負載再測相同）。其他重測項目 PASS。條件 12 見上方「低負載再測」。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 進度條 10 個位置（第 1 組） | PASS | 目標都不在 fragment 開頭（門檻 3000）。2 次共 20 筆，最大 2217 ms |
| 1 進度條 10 個位置（第 2 組，含 96、400、716） | 未達門檻 | fragment 開頭 6 筆：720、548、923；678、511、1118 ms。716.0 有 1 筆 > 1000 ms。其他 14 筆最大 1847 ms |
| 2 `fwd=10`、`back=10` | PASS | 3 次共 63 筆，`resume_ms` 最大 2385 ms，都 ≤ 3000 |
| 3 片頭與片尾 | PASS | 0:02 按 `back=10`：`clamped=0.000`。片尾前 `fwd=10`：`clamped=887.500`，`ended=1` |
| 4 片尾 | PASS | `seek=878` 2 次都 `ended=1 played=888.039` |
| 5 暫停中跳轉 | PASS | `frame_ms=586`，`resume_ms=-`（保持暫停） |
| 6 連續跳轉 | PASS | 2 次都是前 4 筆 `superseded=1`、`first_pts=-`，最後 1 筆 `resume_ms` 1046、1054 |
| 7 音軌切換 | PASS | 5 種音軌切換 7 次，rc=0，`dropped=0` |
| 8 網路錯誤 | PASS | 注入後暫停並顯示中文訊息，按播放後在 17.675 s 重連，`resume_ms=1095` |
| 9 長時間暫停 | PASS | 暫停 120 s 後播放，7 s 內前進 6.954 s |
| REQ-PLAY-021 Netflix 片尾 | PASS | 第 5 次（17:46:22）：`seek=4411`，`frame_ms=248 resume_ms=272`，`end of stream at 4431.296s; the last frame stays`，`license released` |

- 所有執行都 rc=0，`panic=0`，core 數在測試前後都是 0。
- 條件 1 的 `resume_ms` 包含從 `storage.googleapis.com` 下載的時間。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
