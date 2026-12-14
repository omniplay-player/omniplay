# 測試報告：G7-PLAY

- **Issue／PR：** issue #21，PR #26（head `bc2ac80`，第 3 輪）
- **Review：** PASS（PR #26 留言，沒有建議）
- **合併 commit：** `cd751bc`（`tools/issue.py merge 26`，父 commit `00f13e3`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfview/commands/play.rs      | 149 +++++++++++++++++++++-
 src/bin/nfview/commands/test_play.rs |   2 +-
 src/bin/nfview/commands/test_seek.rs |   2 +-
 src/engine.rs                        | 234 ++++++++++++++++++++++++++++++-----
 src/msl.rs                           |   3 +
 src/netflix.rs                       | 170 ++++++++++++++++++++++---
 src/nfsource.rs                      | 105 ++++++++++++++++
 src/seek_index.rs                    |  76 +++++++++++-
 src/testcontent.rs                   |  28 ++++-
 src/ui.rs                            |  13 +-
 10 files changed, 720 insertions(+), 62 deletions(-)
```

PR 頁面另外列出的 docs、handoff、backlog 檔案不屬於本任務，原因是當時 origin/main 落後。沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 26`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 2、3。聲音送到 null sink `nfnull`。
4. 不碰 Netflix。驗收條件 3 用沒有 cookie 的暫存 HOME，不會送出 license 請求。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 127 passed，另 1 passed，0 failed（合併前 lib 116 個） |
| 合併與 push | `tools/issue.py merge 26` | `MERGED PR #26 (G7-PLAY) as cd751bc; pushed main` |
| 驗收條件 2 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=2.1ms`，`frames=8/8`，`nonmono=0` |
| 驗收條件 2 | `tools/headless.sh ./target/release/nfview test-seek "<G6-SEEK 腳本>"` | exit 0。`ended=1 played=888.041 duration=888.000`，`dropped=0`，`nonmono=0` |
| 驗收條件 2 | `NFVIEW_UI_SCRIPT="4:track=de;8:track=fr;12:key=q" tools/headless.sh ./target/release/nfview test-play 30 --content angel` | exit 0。切到 de、fr 都完成 |
| 驗收條件 3 | `HOME=<暫存目錄> tools/headless.sh ./target/release/nfview play 81205851` | exit 1，印出需要登入的訊息，沒有 panic |
| core dump | `coredumpctl list --since -15min` | 沒有新項目 |

`test-seek` 輸出：

```
[seek] target=300.000 clamped=300.000 first_pts=300.000 frame_ms=690 resume_ms=1109 sync_p95_2s=2.4 from=- superseded=1
[seek] target=291.875 clamped=291.875 first_pts=291.917 frame_ms=2218 resume_ms=2267 sync_p95_2s=0.5 from=301.875 superseded=1
[seek] target=302.583 clamped=302.583 first_pts=302.625 frame_ms=1886 resume_ms=1938 sync_p95_2s=0.1 from=292.583 superseded=1
[seek] target=600.000 clamped=600.000 first_pts=600.000 frame_ms=418 resume_ms=- sync_p95_2s=- from=302.669
[seek] target=878.000 clamped=878.000 first_pts=878.000 frame_ms=1046 resume_ms=1098 sync_p95_2s=1.1 from=602.917
frames: shown=377 dropped=0 (0.00%) span=25.25s avg_fps=14.89
cdm: nonmono=0 decode_errors=0
ended=1 played=888.041 duration=888.000
```

Angel One 音軌切換：

```
[ui] t=6.779 audio switch done track=de at=2.622 resume_ms=762 sync_p95_2s=0.7ms
[ui] t=10.704 audio switch done track=fr at=5.862 resume_ms=689 sync_p95_2s=0.5ms
```

`nfview play`（沒有 cookie）：

```
[play] read <暫存目錄>/.config/nfplay/cookies.json (run `nfplay login`): No such file or directory (os error 2)
Error: 需要登入：找不到 Netflix 登入資料。請先執行 nfplay login，再重新播放。
```

### 觀察（只跑 1 次）

`test-seek` 的 `resume_ms` 有 4 次超過 1000 ms：1109、2267、1938、1098。最大是 2267 ms，比 G6-SEEK（1184）與 G6-SEEK-FIX（1174）合併時高。原因可能是網路，也可能是本任務對 engine 的改動。只跑 1 次不能判定。

另外，第 1 行是 `from=-`。之前的版本在這裡印出跳轉前的位置。

驗收條件 2 要求「`test-seek` 的 G6-SEEK 腳本結果相同」，這兩點請 qa 多跑幾次比對。

## 交給 qa

- 真實 Netflix 驗收依 PR #26 內文的步驟。REQ-PLAY-001、080、084、090～092、114 都要驗。
- 每次播放都要經 `tools/nflease.py run --`。
- 依上一節的觀察，比對 `test-seek` 的 `resume_ms` 與 `from=` 欄位。
