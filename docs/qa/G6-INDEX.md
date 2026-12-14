# qa 報告：G6-INDEX

- **合併 commit：** `540c042`（main）
- **版本：** main `a471b3d`（含 G6-INDEX）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。`test-index` 不開視窗、不出聲，直接執行。
- **結論：** PASS（驗收條件 1～5 全部通過）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 `test-index video`／`audio` | PASS | 見下方。video 222 個 fragment，總長 888.000 s，和 movie 相差 0.000 s。audio 223 個 fragment，總長 888.053 s，相差 0.000 s。兩者都是 `tfdt: 10/10 match; range requests: 11 (all 206)` |
| 2 單元測試 | PASS | `test result: ok. 78 passed; 0 failed`。含 `parse_sidx_v0`、`parse_sidx_v1`、`parse_sidx_errors`、`locate_cases`、`read_box_bad_sizes`、`children_bad_sizes`、`boxes_bad_sizes`、`box_fields_out_of_bounds`、`fragment_fields_out_of_bounds` |
| 3 `test-audio 20` 和改前比對 | PASS | 改前（v0.1.0-rc.1，`051611e`，沒有 G6-INDEX）與改後都是 `samples=938 pcm=20.0107s track=20.0107s diff=+0.00ms (+0 frames @48k)` |
| 4 `test-play 30` 回歸 | PASS | 結束碼 0。`dropped=0 (0.00%)`，`p95|err|=2.4ms`，`frames=8/8`，`nonmono=0` |
| 5 clippy | PASS | 本任務的檔案只有 `src/mp4.rs:136` 1 個 `collapsible_if`。swe 在交接單說明它是 main 原有的（main 的 `src/mp4.rs:121`），qa 用 `git blame` 確認這一行來自 G6-INDEX 之前的 commit `63c956f` |
| core dump | 沒有 | 測試前 0，測試後 0 |

## 條件 1 輸出（節錄）

```
video: init=1245 bytes timescale=12288 fragments=222 total=888.000s load=517ms
duration: index=888.000s movie=888.000s diff=0.000s max_fragment=4.000s ok
tfdt: 10/10 match; range requests: 11 (all 206)
audio: init=1079 bytes timescale=48000 fragments=223 total=888.053s load=493ms
duration: index=888.053s movie=888.053s diff=0.000s max_fragment=4.011s ok
tfdt: 10/10 match; range requests: 11 (all 206)
```

## 條件 3 輸出

改前（`nfview-rc test-audio 20`）：

```
samples=938 pcm=20.0107s track=20.0107s diff=+0.00ms (+0 frames @48k) played=19.9894s
```

改後（main `test-audio 20`）：

```
samples=938 pcm=20.0107s track=20.0107s diff=+0.00ms (+0 frames @48k) played=19.9895s
level: peak=0.925 rms=0.0372 (0 = silence)
clock: max |Pcm::clock() - wall| = 0.1ms over 19 samples
```

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/main1.log` 與 `rc2.log`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:38、17:44
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。不開視窗。
- **結論：** PASS（條件 1～5）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 影片索引 | PASS | `fragments=222 total=888.000s`，`duration ... diff=0.000s ok`，`tfdt: 10/10 match`，`range requests: 11 (all 206)` |
| 音訊索引 | PASS | `fragments=223 total=888.053s`，`diff=0.000s ok`，`tfdt: 10/10 match`，`range requests: 11 (all 206)` |
| 回歸工具 | PASS | `tools/regress.sh --bin ~/.local/bin/nfview-rc`：`summary pass=16 diff=0` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
