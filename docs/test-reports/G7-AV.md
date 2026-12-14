# 測試報告：G7-AV

- **Issue／PR：** issue #31，PR #34（head `c60d188`）
- **Review：** PASS（PR #34 留言）
- **合併 commit：** `9c5e9df`（`tools/issue.py merge 34`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/engine.rs | 161 ++++++++++++++++++++++++++++++++++++++++++++++++-------
 src/mp4.rs    | 167 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 310 insertions(+), 18 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 34`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 2。聲音送到 null sink `nfnull`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 135 passed，1 ignored，另 1 passed，0 failed（合併前 lib 130 個） |
| 合併與 push | `tools/issue.py merge 34` | `MERGED PR #34 (G7-AV) as 9c5e9df; pushed main` |
| 驗收條件 2（Sintel） | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=3.4ms`，`frames=8/8`，`nonmono=0` |
| 驗收條件 2（Angel One） | `NFVIEW_UI_SCRIPT="8:key=q" tools/headless.sh ./target/release/nfview test-play 30 --content angel` | exit 0。`dropped=0 (0.00%)`，`p95|err|=8.2ms`，`nonmono=0` |
| 驗收條件 2（跳轉） | `tools/headless.sh ./target/release/nfview test-seek "<G6-SEEK 腳本>"` | exit 0。`first_pts` 與目標差 ≤ 0.042 s（門檻 < 2 s），`sync_p95_2s` ≤ 4.0 ms（門檻 < 50 ms），`ended=1` |
| core dump | `coredumpctl list --since -10min` | 沒有新項目 |

`edit list` 行：

```
Sintel:
[engine] edit list audio none
[engine] edit list video none
Angel One:
[engine] edit list audio media_time=0.021333 empty=0.000000
[engine] edit list video none
```

Angel One 的音訊 `media_time=0.021333` 是 1024 / 48000，也就是 1 個 AAC frame 的 priming。Sintel 沒有 `elst`。

`test-seek` 輸出：

```
[seek] target=300.000 clamped=300.000 first_pts=300.000 frame_ms=628 resume_ms=1136 sync_p95_2s=4.0 from=- superseded=1
[seek] target=291.875 clamped=291.875 first_pts=291.917 frame_ms=2431 resume_ms=2478 sync_p95_2s=2.1 from=301.875 superseded=1
[seek] target=302.377 clamped=302.377 first_pts=302.417 frame_ms=1342 resume_ms=1389 sync_p95_2s=0.4 from=292.377 superseded=1
[seek] target=600.000 clamped=600.000 first_pts=600.000 frame_ms=461 resume_ms=- sync_p95_2s=- from=303.006
[seek] target=878.000 clamped=878.000 first_pts=878.000 frame_ms=1300 resume_ms=1352 sync_p95_2s=0.7 from=602.958
frames: shown=386 dropped=0 (0.00%) span=25.36s avg_fps=15.18
cdm: nonmono=0 decode_errors=0
ended=1 played=888.039 duration=888.000
```

`resume_ms` 最大 2478 ms，和 G7-PLAY 合併時（最大 2267 ms）相近。本任務的驗收門檻只看 `first_pts` 與 `sync_p95_2s`。

## 交給 qa

- 依 PR #34 內文的 qa 驗收步驟實測：
  - Netflix 1080p 效能 REQ-PLAY-101。
  - 每條串流的 fragment 數與 PSS。
  - 播放時的 `edit list` 行。
- 每次播放都要經 `tools/nflease.py run --`。
