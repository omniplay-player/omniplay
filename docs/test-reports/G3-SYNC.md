# 測試報告：G3-SYNC

- **分支：** `G3-SYNC`（`24b7feb`，swe-5）
- **Review：** PASS，見 `handoff/G3-SYNC-review.md`
- **合併 commit：** `622323e`（`git merge --no-ff G3-SYNC`，父 commit `43a8a5c`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/audio.rs                         | 158 ++++--
 src/bin/nfview/commands/test_play.rs | 123 ++++-
 src/engine.rs                        | 898 +++++++++++++++++++++++++++++++++++
 3 files changed, 1145 insertions(+), 34 deletions(-)
```

合併沒有衝突。沒有新增相依套件。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G3-SYNC`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。
3. 本分支改了 `src/audio.rs`，所以另外跑 G2-AUDIO 的 `test-audio 3`，確認沒有退步。比對執行前後的 core dump 數。
4. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 32 passed，0 failed。本分支沒有新增單元測試 |
| G2-AUDIO 迴歸 | `./target/release/nfview test-audio 3` | exit 0，輸出如下 |
| core dump | `coredumpctl list --no-legend \| wc -l` | 測試前後都是 32，沒有新項目 |
| 播放冒煙測試 | — | 沒有執行。`test-play` 會開視窗，platform 不開視窗 |

```
audio: asc=[11, 90, 56, e5, 00] timescale=48000 scheme=cenc
samples=141 pcm=3.0080s track=3.0080s diff=+0.00ms (+0 frames @48k) played=2.9761s
level: peak=0.925 rms=0.0751 (0 = silence)
clock: max |Pcm::clock() - wall| = 0.7ms over 2 samples
```

和 G2-AUDIO 合併時的結果比較：

| 欄位 | G2-AUDIO 合併時 | 本次 |
|---|---|---|
| `played` | 3.0080s | 2.9761s |
| clock 誤差 | 5.3ms | 0.7ms |

`played` 少了 31.9 ms，clock 誤差從 5.3 ms 降到 0.7 ms。本分支的 `Pcm` 時鐘改為扣掉輸出延遲，兩項變化都和這個改動一致。pcm 與 track 長度不變。

## 交給 qa

- 依 `handoff/G3-SYNC.md` 的驗收條件實測。一行試播改用主 tree：`./target/release/nfview test-play 60`。
- review 指出：程式量到的 `pts − clock` 只反映重畫延遲，量不到原點錯誤（例如 AAC priming 約 21～44 ms）。影音是否對齊要用耳朵與眼睛確認。
- review 建議另開任務（Scope 外）：`testcontent::license` 加 connect 與 read 逾時。G4-RENDER 與 G3-VIDEO 的 review 也提過同一問題。
