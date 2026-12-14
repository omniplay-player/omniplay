# 測試報告：G6-SEEK

- **Issue／PR：** issue #3，PR #12（head `151214a`，swe-14）
- **Review：** PASS（PR #12 留言）
- **合併 commit：** `4b5af3d`（`tools/issue.py merge 12`，父 commit `d9a218b`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 cdm/shim.cpp                         |    5 +
 src/audio.rs                         |  253 +++-
 src/bin/nfview/commands/test_play.rs |    4 +-
 src/bin/nfview/commands/test_seek.rs |  206 +++-
 src/cdm.rs                           |   14 +
 src/engine.rs                        | 1489 ++++++++++++++++------
 src/mp4.rs                           |   99 +-
 src/netinject.rs                     |  143 +++
 src/seek_index.rs                    |   20 +-
 src/testcontent.rs                   |  116 ++-
 10 files changed, 2055 insertions(+), 342 deletions(-)
```

數字取自 PR #12 的檔案清單與合併 commit 的 `--stat`。沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 12`。
3. 在主 tree 重新 build。用主 tree 的 `tools/headless.sh` 跑 1 次 `test-seek` 冒煙測試，並跑驗收條件 10 的回歸。聲音送到 null sink `nfnull`。
4. platform 只跑冒煙測試，沒有逐條跑驗收條件 1～9、12。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0，15.36 秒 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 102 passed，另 1 passed，0 failed |
| 合併與 push | `tools/issue.py merge 12` | `MERGED PR #12 (G6-SEEK) as 4b5af3d; pushed main` |
| 跳轉冒煙 | `tools/headless.sh ./target/release/nfview test-seek "3:seek=300;6:back=10;9:fwd=10;11:pause;12:seek=600;14:play;17:seek=878;30:quit"` | exit 0，輸出如下 |
| 回歸 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=2.9ms`，`frames=8/8`，`nonmono=0` |
| 回歸 | `tools/headless.sh ./target/release/nfview test-index video` | exit 0。`tfdt: 10/10 match; range requests: 11 (all 206)` |
| 回歸 | `tools/headless.sh ./target/release/nfview test-audio 3` | exit 0。pcm=track=3.0080s，diff=+0.00ms |
| core dump | `coredumpctl list --since -15min` | 沒有新項目 |

`test-seek` 輸出：

```
[seek] t=3.030 action=seek=300 pos=0.917
[seek] t=6.033 action=back=10 pos=302.000
[seek] target=300.000 clamped=300.000 first_pts=300.000 resume_ms=984 sync_p95_2s=0.2 from=0.917 superseded=1
[seek] t=9.033 action=fwd=10 pos=293.875
[seek] target=292.000 clamped=292.000 first_pts=292.042 resume_ms=1078 sync_p95_2s=0.4 from=302.000 superseded=1
[seek] t=11.037 action=pause pos=303.875
[seek] t=12.002 action=seek=600 pos=303.875
[seek] target=303.875 clamped=303.875 first_pts=303.917 resume_ms=- sync_p95_2s=- from=293.875 superseded=1
[seek] t=14.019 action=play pos=600.000
[seek] target=600.000 clamped=600.000 first_pts=600.000 resume_ms=2069 sync_p95_2s=0.2 from=303.875
[seek] t=17.008 action=seek=878 pos=602.917
[seek] target=878.000 clamped=878.000 first_pts=878.000 resume_ms=1184 sync_p95_2s=1.8 from=602.917
[seek] t=30.023 action=quit pos=888.043
frames: shown=429 dropped=0 (0.00%) span=26.59s avg_fps=16.10
sync (pts - clock, after 1 s): n=310 mean=-0.4ms p95|err|=2.0ms max|err|=8.8ms; startup max|err|=17.0ms; checkpoints=5 max|err|=0.8ms
queues max: frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=1.000s/1s
cdm: nonmono=0 decode_errors=0
ended=1 played=888.043 duration=888.000
```

### 和驗收條件比對（只跑 1 次，僅供參考）

- 每次跳轉的 `first_pts` 和目標相差 ≤ 0.042 s（門檻 < 0.1 s）。`sync_p95_2s` ≤ 1.8 ms（門檻 < 50 ms）。
- 片尾：`ended=1`，`|played − duration|` = 0.043 s（門檻 < 1 s）。程序在腳本的 `quit` 才結束，結束碼 0。
- **`resume_ms` 有 2 次超過 1000**：
  - `fwd=10` 是 1078 ms。
  - `seek=878` 是 1184 ms。
  - 驗收條件 1、2 要求每次 ≤ 1000 ms。這次 Sintel 是從網路下載，數字受網路影響，只跑 1 次不足以判定。
- 暫停中 `seek=600` 後按 `play` 的那筆是 `resume_ms=2069`。我判斷它是從跳轉的時間點算起，包含暫停的 2 秒，但沒有查證。

## 交給 qa

- 依 issue #3 的驗收條件 1～12 實測，加主 tree 的 `tools/headless.sh` 與 `NFVIEW_AUDIO_STATS=1`。
- 驗收條件 1、2 請跑完整的 10 次。上面有 2 次 `resume_ms` 超過 1000。
- review 的 7 項建議依 lead 分配：1～4、6、7 另開 G6-SEEK-FIX，5 併入 G6-UI。
