# 測試報告：TD-AUDIO-SWITCH-GAP

- **Issue／PR：** issue #36，PR #39（head `3a03c4b`）
- **Review：** PASS（PR #39 留言）
- **合併 commit：** `eb8281d`（`tools/issue.py merge 39`，父 commit `a323d02`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/audio.rs                         | 456 +++++++++++++++++++++++++++++++----
 src/bin/nfview/commands/test_seek.rs |   3 +-
 src/engine.rs                        | 111 +++++++--
 3 files changed, 496 insertions(+), 74 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 39`（B4 合併後）。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 1～4。聲音送到 null sink `nfnull`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 217 passed，1 ignored，另 1 passed，0 failed（合併前 lib 210 個） |
| 合併與 push | `tools/issue.py merge 39` | `MERGED PR #39 (TD-AUDIO-SWITCH-GAP) as eb8281d; pushed main` |
| 驗收條件 1、2 | `NFVIEW_AUDIO_STATS=1 tools/headless.sh ./target/release/nfview test-seek "5:track=es;11:track=fr;17:track=de;23:track=it;29:track=en;35:quit" --content angel` | exit 0。見下表 |
| 驗收條件 3 | `NFVIEW_AUDIO_STATS=1 tools/headless.sh ./target/release/nfview test-seek "5:track=es;5.3:seek=30;10:track=fr;10.3:track=de;18:quit" --content angel` | exit 0。沒有 panic，最後的音軌是 `de` |
| 驗收條件 4（跳轉回歸） | `tools/headless.sh ./target/release/nfview test-seek "3:seek=300;6:back=10;9:fwd=10;11:pause;12:seek=600;14:play;17:seek=878;30:quit"` | exit 0。`first_pts` 與目標差 ≤ 0.042 s，`sync_p95_2s` ≤ 0.6 ms，`ended=1`，`dropped=0 (0.00%)` |
| 驗收條件 4（播放回歸） | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=2.5ms`，`frames=8/8`，`nonmono=0` |
| core dump | `coredumpctl list --since -15min` | 沒有項目 |

驗收條件 1：切換 5 次，間隔 6 s。

| 音軌 | `resume_ms` | `gap_ms` | `sync_p95_2s` |
|---|---|---|---|
| es | 960 | 0 | 1.8 |
| fr | 960 | 0 | 0.2 |
| de | 960 | 0 | 0.7 |
| it | 1089 | 85 | 1.8 |
| en | 960 | 0 | 0.1 |

- `it` 那次印出 `audio switch gap 85 ms: the old track's PCM ran out before the new track was ready`，符合驗收條件 1 的「印出原因」。
- `resume_ms` 都 ≤ 2000。全程 `dropped=0 (0.00%)`，`nonmono=0`。
- 驗收條件 2：每次切換後，下一行 `track=` 就換成新語言。`rms_src` 在 -23.8～-38.5 dBFS。切換期間以外，每秒 `frames` 是 47616～48128。

驗收條件 3：

```
[seek] t=5.030 action=track=es pos=2.520
[seek] t=5.310 action=seek=30 pos=2.800
[track] lang=es clock=2.520 ... superseded=1
[seek] target=30.000 clamped=30.000 first_pts=30.000 frame_ms=751 resume_ms=798 sync_p95_2s=1.6 from=2.800
[seek] t=10.006 action=track=fr pos=33.880
[seek] t=10.326 action=track=de pos=34.200
[track] lang=fr clock=33.880 ... superseded=1
[engine] audio switch gap 336 ms: the old track's PCM ran out before the new track was ready
[engine] audio switch done at 34.957s: new track heard 1040 ms after the call
[track] lang=de clock=34.200 frame_ms=- resume_ms=1040 gap_ms=336 sync_p95_2s=0.5
```

`[audio] stats` 的 `track=` 直接從 `es` 換成 `de`，沒有播出 `fr`。

### 注意：Angel One 長約 60 s

第一次跑驗收條件 3 時用 `seek=60`，結果被限制在 59.5 s，播到片尾就停了，位置一直是 59.980。這不是卡住。改用 `seek=30` 重跑，結果在上方。qa 驗收時跳轉目標要小於 59 s。

## 交給 qa

- 依 issue #36 的驗收條件 1～4 實測，加主 tree 的 `tools/headless.sh`。
- 不播 Netflix。
