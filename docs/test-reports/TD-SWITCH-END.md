# 測試報告：TD-SWITCH-END

- **Issue／PR：** issue #40，PR #45（head `d50ef1f`）
- **Review：** PASS（PR #45 留言）
- **合併 commit：** `e389f8a`（`tools/issue.py merge 45`，父 commit `553e6fb`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/audio.rs  | 100 +++++++++++++++++++++++++++++++++++++++++++++++-----
 src/engine.rs | 111 +++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 2 files changed, 199 insertions(+), 12 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 45`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 2、3。聲音送到 null sink `nfnull`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 225 passed，1 ignored，另 1 passed，0 failed（合併前 lib 222 個） |
| 合併與 push | `tools/issue.py merge 45` | `MERGED PR #45 (TD-SWITCH-END) as e389f8a; pushed main` |
| 驗收條件 2（片尾後切換） | `NFVIEW_AUDIO_STATS=1 tools/headless.sh ./target/release/nfview test-seek "3:seek=57;58:track=es;65:seek=10;70:quit" --content angel` | exit 0。見下方 |
| 驗收條件 2（片尾前切換） | 同上，腳本 `"3:seek=57;5:track=es;12:seek=10;18:quit"` | exit 0。見下方 |
| 驗收條件 3（TD-AUDIO-SWITCH-GAP 驗收 1） | 切換 5 次，間隔 6 s | exit 0。5 次都是 `resume_ms=960 gap_ms=0`，`sync_p95_2s` ≤ 1.6 ms，`dropped=0 (0.00%)` |
| 驗收條件 3（TD-AUDIO-SWITCH-GAP 驗收 3） | `"5:track=es;5.3:seek=30;10:track=fr;10.3:track=de;18:quit"` | exit 0。沒有 panic，最後 `track=de` |
| 驗收條件 3（播放回歸） | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=2.4ms`，`nonmono=0` |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

驗收條件 2，片尾後切換（issue 的一行試播）：

```
[engine] audio ended at 59.989s; the monotonic clock goes on from there
[seek] t=58.027 action=track=es pos=59.989
[track] lang=es clock=59.989 frame_ms=- resume_ms=807 gap_ms=807 sync_p95_2s=-
[seek] target=10.000 clamped=10.000 first_pts=10.000 frame_ms=843 resume_ms=889 sync_p95_2s=1.4 from=59.990
[audio] stats t=10.877 frames=43520 rms_src=-25.5 rms_out=-25.5 gain=1.00 track=es
```

驗收條件 2，片尾前 1.5 s 切換：

```
[engine] audio switch done at 58.520s: new track heard 961 ms after the call
[engine] audio ended at 59.989s; the monotonic clock goes on from there
[track] lang=es clock=57.520 frame_ms=- resume_ms=961 gap_ms=0 sync_p95_2s=1.6
[seek] target=10.000 clamped=10.000 first_pts=10.000 frame_ms=799 resume_ms=849 sync_p95_2s=2.7 from=59.989
[audio] stats t=10.719 frames=35840 rms_src=-25.4 rms_out=-25.4 gain=1.00 track=es
```

- 2 種情況的切換事件都有 `resume_ms`，片尾都有 `audio ended`，跳回 10 s 後都是 `track=es`。
- 最後一行 `ended=0` 是因為跳回 10 s 後繼續播放。PR #45 內文的說明相同。

### 注意：issue 的一行試播

issue #40 的一行試播沒有加 `tools/headless.sh` 字首，會在使用者桌面開視窗、從喇叭出聲。platform 加上字首後執行。qa 執行時也要加。

## 交給 qa

- 依 issue #40 的驗收條件 2、3 實測，加主 tree 的 `tools/headless.sh`。
- 不播 Netflix。
