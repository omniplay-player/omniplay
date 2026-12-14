# 測試報告：TD-AUDIO-STATS

- **分支：** `TD-AUDIO-STATS`（`36c265a`，swe-12）
- **Review：** PASS，見 `handoff/TD-AUDIO-STATS-review.md`
- **合併 commit：** `62158f1`（`git merge --no-ff TD-AUDIO-STATS`，父 commit `e65e63e`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/audio.rs | 184 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 1 file changed, 176 insertions(+), 8 deletions(-)
```

合併沒有衝突。沒有新增相依套件。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit TD-AUDIO-STATS`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。
3. 用主 tree 的 `tools/headless.sh` 跑 `test-play`，有設與沒設 `NFVIEW_AUDIO_STATS=1` 各 1 次。聲音送到 null sink `nfnull`。
4. 本分支改了 `src/audio.rs`，所以另外跑 `test-audio 3`。
5. 比對執行前後的 core dump 數。
6. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 58 passed，0 failed（合併前 54 個） |
| 有 stats | `NFVIEW_AUDIO_STATS=1 tools/headless.sh ./target/release/nfview test-play 20` | exit 0。`[audio]` 共 23 行，含 `first sound` |
| 沒有 stats | `tools/headless.sh ./target/release/nfview test-play 10` | exit 0。`[audio]` 0 行 |
| G2-AUDIO 迴歸 | `tools/headless.sh ./target/release/nfview test-audio 3` | exit 0 |
| core dump | `coredumpctl list --no-legend \| wc -l` | 測試前後都是 96，沒有新項目 |

有 stats 時的輸出（節錄）：

```
[audio] stats t=0.561 frames=28160 rms_src=-91.4 rms_out=-91.4 gain=1.00 track=-
[audio] stats t=1.561 frames=48128 rms_src=-18.9 rms_out=-18.9 gain=1.00 track=-
[audio] first sound unix=1797210194.401 t=1.561
frames: shown=480 dropped=1 (0.21%) span=20.03s avg_fps=23.91
sync (pts - clock, after 1 s): n=456 mean=-3.2ms p95|err|=11.9ms max|err|=24.6ms; startup max|err|=4.8ms; checkpoints=4 max|err|=4.8ms
cdm: nonmono=0 decode_errors=0
```

開頭有 2 行 `t=0.000 frames=0`，是第一個 callback 之前的輸出。開 stats 時丟棄 1 張（0.21%），p95 是 11.9 ms，都在 G5-FIX 驗收門檻內（丟棄 < 1%、p95 < 50 ms）。

## 交給 qa

- 依 `handoff/TD-AUDIO-STATS.md` 的驗收條件實測。一行試播改用主 tree：`NFVIEW_AUDIO_STATS=1 tools/headless.sh ./target/release/nfview test-play 20 2>&1 | rg '^\[audio\]'`。
- review 建議 1～4 屬於文件與 qa 判定規則，要 lead 與 sa 處理：
  - lead 決定 27 的格式表與交接單不一致，qa 照決定 27 判定會失敗。
  - 每個 `[ui]` 事件之後，第一行 stats 是混合值，要略過。
  - `first sound` 比實際出聲晚 0～1 秒。
