# 測試報告：G5-FIX

- **分支：** `G5-FIX`（`5e4e9fa`，swe-8）
- **Review：** PASS，見 `handoff/G5-FIX-review.md`
- **合併 commit：** `a5384f8`（`git merge --no-ff G5-FIX`，父 commit `d4f1e25`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/bin/nfview/commands/test_play.rs |  38 +++--
 src/engine.rs                        |  73 +++++++--
 src/mp4.rs                           | 180 +++++++++++++++-----
 src/ui.rs                            | 309 +++++++++++++++++++++++++++++++----
 4 files changed, 503 insertions(+), 97 deletions(-)
```

合併沒有衝突。沒有新增相依套件。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G5-FIX`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。
3. 用 `tools/headless.sh` 在無頭顯示上跑 `nfview test-play 20`。本分支改了 `src/mp4.rs`，所以另外跑 `test-audio` 與 `nfplay test-play`。比對執行前後的 core dump 數。
4. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 45 passed，0 failed（合併前 41 個） |
| 播放冒煙 | `tools/headless.sh ./target/release/nfview test-play 20 --subs tests/fixtures/subs/zh-Hant.vtt` | exit 0，統計如下 |
| G2-AUDIO 迴歸 | `./target/release/nfview test-audio 3` | exit 0，pcm=track=3.0080s |
| CDM 迴歸 | `./target/release/nfplay test-play vo=null ao=null length=2` | exit 0 |
| core dump | `coredumpctl list --no-legend \| wc -l` | 測試前後都是 64，沒有新項目 |

`test-play 20` 的統計行：

```
frames: shown=481 dropped=0 (0.00%) span=20.04s avg_fps=23.96
sync (pts - clock, after 1 s): n=457 mean=-0.7ms p95|err|=0.9ms max|err|=16.2ms; startup max|err|=1.1ms; checkpoints=4 max|err|=0.7ms
clock: audio; output latency=31.9ms (cpal timestamp)
audio: peak sent to device=0.925 (limited to 1.0)
queues max: frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s
cdm: nonmono=0 decode_errors=0
```

字幕：先顯示 `zh-Hant 載入中`，6.0 ms 後載入 14 則。背景字幕清單在 248 ms 讀完。

和驗收條件 6 的門檻比較（條件 6 規定 60 秒，這裡只跑 20 秒）：

| 項目 | 門檻 | 結果 |
|---|---|---|
| 丟棄 | < 1% | 0.00% |
| p95 | < 50 ms | 0.9 ms |
| `frames` | ≤ 8 | 8 |
| `nonmono` | 0 | 0 |

## 交給 qa

- 依 `handoff/G5-FIX.md` 的驗收條件 1～3、5、6 實測。開視窗的指令一律加 `tools/headless.sh` 前綴。
- 這次只跑了 20 秒。驗收條件 6 要求 60 秒，要由 qa 完整跑一次。
- `NFVIEW_UI_SCRIPT` 語法見交接單。review 建議 1、2：極大秒數會 panic；沒有 `:` 的項目不印 `bad item`。拼錯時看不到提示，要注意。
