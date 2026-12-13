# 測試報告：G2-AUDIO

- **分支：** `G2-AUDIO`（`864db8e`，swe-1）
- **Review：** PASS，見 `handoff/G2-AUDIO-review.md`
- **合併 commit：** `a3c267e`（`git merge --no-ff G2-AUDIO`，父 commit `afd82f8`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/bin/nfview/commands/test_audio.rs | 185 +++++++++++++++++++++++++++++++++-
 1 file changed, 182 insertions(+), 3 deletions(-)
```

合併沒有衝突。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G2-AUDIO`。
2. 執行 `cargo build --release` 與 `cargo test`。
3. 兩項都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release` | exit 0。有 2 個既有警告，在 `src/player.rs`，與本分支無關 |
| test | `cargo test` | exit 0。lib 25 passed，0 failed。本分支沒有新增單元測試 |
| 冒煙測試 | `./target/release/nfview test-audio 3` | exit 0，輸出如下 |

```
audio: asc=[11, 90, 56, e5, 00] timescale=48000 scheme=cenc
samples=141 pcm=3.0080s track=3.0080s diff=+0.00ms (+0 frames @48k) played=3.0080s
level: peak=0.925 rms=0.0751 (0 = silence)
clock: max |Pcm::clock() - wall| = 5.3ms over 2 samples
```

冒煙測試只跑 3 秒，用來確認執行檔能跑完。完整長度與 20 秒試播交給 qa。

## 交給 qa

- 依 `handoff/G2-AUDIO.md` 的驗收條件實測。一行試播改用主 tree：`./target/release/nfview test-audio 20`。
- 條件 1（聽得到聲音）只能由人耳確認。
- review 的建議項目不擋合併。其中 `audio.rs` callback 沒有限幅（完整播放 peak=1.663）屬於 Scope 外，由 lead 決定。
