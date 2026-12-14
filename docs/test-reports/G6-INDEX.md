# 測試報告：G6-INDEX

- **分支：** `G6-INDEX`（`138f8cf`，swe-9）
- **Review：** PASS，見 `handoff/G6-INDEX-review.md`。lead 決定 28 在 `handoff/KICKOFF-lead.md`
- **合併 commit：** `fd7456b`（`git merge --no-ff G6-INDEX`，父 commit `da1a7b6`）
- **版號線：** v0.2.0 目標任務。v0.1.0 已切線，本合併不在 `release/v0.1.0` 上
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/bin/nfview/commands/test_audio.rs |  59 +-----
 src/bin/nfview/commands/test_index.rs |  78 +++++++-
 src/mp4.rs                            | 357 +++++++++++++++++++++++++++-------
 src/seek_index.rs                     | 355 +++++++++++++++++++++++++++++++++
 4 files changed, 714 insertions(+), 135 deletions(-)
```

合併沒有衝突。沒有新增相依套件。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G6-INDEX`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。
3. 執行 `test-index`。本分支改了 `src/mp4.rs` 與 `test_audio.rs`，所以另外跑 `test-audio`、`test-play`、`nfplay test-play`。
4. 會出聲或開視窗的指令都用主 tree 的 `tools/headless.sh` 執行，聲音送到 null sink `nfnull`。`nfplay` 用 `vo=null ao=null`。
5. 比對執行前後的 core dump 數。
6. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 54 passed，0 failed（合併前 45 個） |
| 索引（影片） | `tools/headless.sh ./target/release/nfview test-index video` | exit 0。`tfdt: 10/10 match; range requests: 11 (all 206)` |
| 索引（音訊） | `tools/headless.sh ./target/release/nfview test-index audio` | exit 0。`tfdt: 10/10 match; range requests: 11 (all 206)` |
| G2-AUDIO 迴歸 | `tools/headless.sh ./target/release/nfview test-audio 3` | exit 0。pcm=track=3.0080s，diff=+0.00ms |
| 播放迴歸 | `tools/headless.sh ./target/release/nfview test-play 20` | exit 0，統計如下 |
| CDM 迴歸 | `./target/release/nfplay test-play vo=null ao=null length=2` | exit 0 |
| core dump | `coredumpctl list --no-legend \| wc -l` | 測試前後都是 96，沒有新項目 |

`test-play 20` 的統計行：

```
frames: shown=481 dropped=0 (0.00%) span=20.03s avg_fps=23.97
sync (pts - clock, after 1 s): n=457 mean=-0.9ms p95|err|=1.7ms max|err|=23.5ms; startup max|err|=1.9ms; checkpoints=4 max|err|=1.0ms
queues max: frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s
cdm: nonmono=0 decode_errors=0
```

## 交給 qa

- 依 `handoff/G6-INDEX.md` 的驗收條件實測。一行試播改用主 tree：`tools/headless.sh ./target/release/nfview test-index video`。
- review 建議 1～5 依 lead 決定 28 併入 G6-SEEK。建議 6 併入 G7。建議 7 不處理。
