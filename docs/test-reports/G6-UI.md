# 測試報告：G6-UI

- **Issue／PR：** issue #14，PR #19（head `5378f4f`）
- **Review：** PASS（PR #19 留言）
- **合併 commit：** `3a96d15`（`tools/issue.py merge 19`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfview/commands/test_play.rs |  26 +++-
 src/ui.rs                            | 270 +++++++++++++++++++++++++++++------
 2 files changed, 246 insertions(+), 50 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 19`。
3. 在主 tree 重新 build。用主 tree 的 `tools/headless.sh` 跑 1 次跳轉冒煙測試與 `test-play 30` 回歸。聲音送到 null sink `nfnull`。
4. platform 只跑冒煙測試，沒有逐條跑驗收條件。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0，17.45 秒 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 107 passed，另 1 passed，0 failed |
| 合併與 push | `tools/issue.py merge 19` | `MERGED PR #19 (G6-UI) as 3a96d15; pushed main` |
| 跳轉冒煙 | 見下方 | exit 0 |
| 回歸 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=3.4ms`，`frames=8/8`，`nonmono=0` |
| core dump | `coredumpctl list --since -15min` | 沒有新項目 |

跳轉冒煙的指令：

```
NFVIEW_UI_SCRIPT="3:seek=300;7:key=right;10:key=left;13:key=space;14:seek=500;16:key=space;19:seek=878;33:key=space;37:key=q" \
  tools/headless.sh ./target/release/nfview test-play 900 --subs tests/fixtures/subs/zh-Hant.vtt
```

輸出（節錄）：

```
[ui] t=6.246 seek done target=300.000 first_pts=300.000 frame_ms=- resume_ms=1205 sync_p95_2s=3.0ms
[ui] t=10.009 seek done target=312.804 first_pts=312.833 frame_ms=- resume_ms=1233 sync_p95_2s=8.6ms superseded
[ui] t=14.009 seek done target=304.573 first_pts=304.583 frame_ms=- resume_ms=1288 sync_p95_2s=2.6ms superseded
[ui] t=14.758 seek frame shown pts=500.000 bar=8:20 pos=500.000 latency=758ms
[ui] t=18.074 seek done target=500.000 first_pts=500.000 frame_ms=- resume_ms=2045 sync_p95_2s=3.2ms
[ui] t=23.108 seek done target=878.000 first_pts=878.000 frame_ms=- resume_ms=2073 sync_p95_2s=4.5ms
[ui] t=31.115 ended (last frame stays; play button = replay) pos=888.043s
[ui] t=33.025 seek via=replay target=0.000 from=888.043
[ui] t=35.322 seek done target=0.000 first_pts=0.000 frame_ms=- resume_ms=259 sync_p95_2s=4.8ms
[ui] t=37.007 quit via=Q
frames: shown=563 dropped=0 (0.00%) span=34.84s avg_fps=16.13
sync (pts - clock, after 1 s): n=411 mean=-1.7ms p95|err|=5.1ms max|err|=13.0ms; startup max|err|=17.3ms; checkpoints=6 max|err|=3.8ms
cdm: nonmono=0 decode_errors=0
```

和驗收條件比對（只跑 1 次，僅供參考）：
- 每次 `resume_ms` ≤ 2073 ms（門檻 ≤ 3000）。
- 跳轉後同步 p95 ≤ 8.6 ms（門檻 < 50 ms）。
- right、left 都是 ±10 s。
- 片尾：畫面停住，程序沒有結束。按 space 從 0 重播。
- 暫停中跳到 500：畫面在 758 ms 更新，保持暫停，直到 t=16 按 space。

## 注意：`test-play <秒數>` 是播放位置上限

第一次冒煙用 `test-play 60` 加 `seek=300`。跳轉後位置超過 60 s，程式印 `playback over; closing`，在 t=4.2 s 結束。這是 `limit_secs` 原本就有的行為：位置超過上限就結束。跳轉測試要把秒數設成大於片長，例如 `test-play 900`。qa 跑驗收條件 1～4 時要注意。

## 交給 qa

- 依 issue #14 的驗收條件 1～9 實測，加主 tree 的 `tools/headless.sh` 與 `NFVIEW_AUDIO_STATS=1`。
- 有跳轉的腳本用 `test-play 900`，原因見上一節。
