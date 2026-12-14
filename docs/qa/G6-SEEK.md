# qa 報告：G6-SEEK

- **Issue／PR：** issue #3，PR #12（合併 commit `4b5af3d`，main `88432bd`）
- **版本：** main `6e0be4b`（含 `4b5af3d`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，加 `NFVIEW_AUDIO_STATS=1`。聲音送 `nfnull`。測試內容從 `storage.googleapis.com` 下載。測試期間 load average 約 27～35（其他 agent 在 build）。
- **結論：** FAIL。條件 1、2 的 `resume_ms` ≤ 1000 沒有達到。條件 3～11 通過。條件 12 還沒量（要等負載降低）。

## 結果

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
