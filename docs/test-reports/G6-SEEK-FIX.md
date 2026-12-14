# 測試報告：G6-SEEK-FIX

- **Issue／PR：** issue #15，PR #22（head `4be16a2`）
- **Review：** PASS（PR #22 留言）
- **合併 commit：** `4426e6d`（`tools/issue.py merge 22`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/audio.rs                         |  59 +++-
 src/bin/nfview/commands/test_seek.rs |  28 +-
 src/engine.rs                        | 561 ++++++++++++++++++++++++++++++-----
 src/testcontent.rs                   |  41 ++-
 4 files changed, 599 insertions(+), 90 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 22`。
3. 在主 tree 重新 build。用主 tree 的 `tools/headless.sh` 跑 `test-seek` 冒煙與 `test-play 30`。聲音送到 null sink `nfnull`。
4. platform 只跑冒煙測試。驗收條件 3（網路注入、暫停 60 s）沒有跑。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 116 passed，另 1 passed，0 failed（合併前 lib 107 個） |
| 合併與 push | `tools/issue.py merge 22` | `MERGED PR #22 (G6-SEEK-FIX) as 4426e6d; pushed main` |
| 驗收條件 2（冒煙） | `tools/headless.sh ./target/release/nfview test-seek "3:seek=300;6:back=10;9:fwd=10;11:pause;12:seek=600;14:play;17:seek=878;30:seek=100;30.5:quit"` | exit 0。最後一行有 `pending=1` |
| 驗收條件 4 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=0.8ms`，`frames=8/8`，`nonmono=0` |
| core dump | `coredumpctl list --since -10min` | 沒有新項目 |

`test-seek` 輸出：

```
[seek] t=3.037 action=seek=300 pos=0.750
[seek] target=300.000 clamped=300.000 first_pts=300.000 frame_ms=626 resume_ms=915 sync_p95_2s=0.1 from=0.750
[seek] t=6.014 action=back=10 pos=302.042
[seek] t=9.038 action=fwd=10 pos=293.875
[seek] target=292.042 clamped=292.042 first_pts=292.083 frame_ms=1127 resume_ms=1174 sync_p95_2s=0.1 from=302.042 superseded=1
[seek] t=11.000 action=pause pos=303.875
[seek] target=303.875 clamped=303.875 first_pts=303.917 frame_ms=2087 resume_ms=- sync_p95_2s=- from=293.875
[seek] t=12.002 action=seek=600 pos=303.875
[seek] target=600.000 clamped=600.000 first_pts=600.000 frame_ms=292 resume_ms=- sync_p95_2s=- from=303.875
[seek] t=14.006 action=play pos=600.000
[seek] t=17.032 action=seek=878 pos=602.958
[seek] target=878.000 clamped=878.000 first_pts=878.000 frame_ms=1086 resume_ms=1143 sync_p95_2s=0.1 from=602.958
[seek] t=30.027 action=seek=100 pos=888.039
[seek] t=30.528 action=quit pos=100.000
[seek] target=100.000 clamped=100.000 first_pts=- frame_ms=- resume_ms=- sync_p95_2s=- from=888.039 pending=1
frames: shown=426 dropped=0 (0.00%) span=26.39s avg_fps=16.10
sync (pts - clock, after 1 s): n=311 mean=-0.1ms p95|err|=0.1ms max|err|=1.3ms; startup max|err|=0.3ms; checkpoints=3 max|err|=0.1ms
cdm: nonmono=0 decode_errors=0
ended=0 played=100.000 duration=888.000
```

### 觀察（只跑 1 次，僅供參考）

- `resume_ms` 有 2 次超過 1000：`fwd=10` 是 1174 ms，`seek=878` 是 1143 ms。G6-SEEK 驗收條件 1、2 的門檻是 ≤ 1000。G6-SEEK 合併時也看到同樣的情況（1078、1184 ms）。受網路影響，要由 qa 跑 10 次判定。
- `back=10`（t=6.014）沒有自己的 `target=` 行。下一行 `target=292.042 ... from=302.042` 是 `back=10` 的結果（302 − 10 = 292），所以 `fwd=10` 的結果沒有單獨一行。我判斷 `fwd=10` 的那一行在暫停時以 `target=303.875` 的形式印出，但這是推測，沒有查證。請 qa 確認每個動作都有一行報告。
- `ended=0 played=100.000`：最後一個動作是跳到 100 s。這是驗收條件 2 要求的情境（最後一個動作是跳轉、0.5 s 後 quit），不是片尾錯誤。

## 交給 qa

- 依 issue #15 的驗收條件 2～4 實測，加主 tree 的 `tools/headless.sh`。
- platform 沒有跑驗收條件 3（`NFVIEW_INJECT_NET_ERR=20:30:media`、暫停 60 s 後續傳），要由 qa 跑。
