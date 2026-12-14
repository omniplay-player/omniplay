# 測試報告：B4-FIX

- **Issue／PR：** issue #53，PR #58（head `e5e8d38`）
- **Review：** PASS（PR #58 留言）。nit（重播時，沒有程式等待舊 Reporter 的 finish 執行緒結束）不處理
- **合併 commit：** `37412eb`（`tools/issue.py merge 58`，父 commit `4847576`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                     |  19 ++++--
 src/browse.rs                     |  23 +++++--
 src/catalog.rs                    |  14 ++--
 src/playreport.rs                 | 139 ++++++++++++++++++++++++++++++++++----
 src/ui.rs                         |   3 +
 tests/fixtures/browse/gen.py      |  12 +++-
 tests/fixtures/browse/titles.json |   2 +-
 7 files changed, 181 insertions(+), 31 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 58`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑 PR 的試播 1、2。PR 的腳本最後按的 `q` 只回到詳細頁，所以 platform 在最後多加 1 個 `key=q`，讓程式結束。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 245 passed，1 ignored，另 1 passed，0 failed（合併前 lib 243 個） |
| 合併與 push | `tools/issue.py merge 58` | `MERGED PR #58 (B4-FIX) as 37412eb; pushed main` |
| 驗收條件 1（試播 1） | `NFVIEW_UI_SCRIPT='1:click=0,0;3:key=enter;7:key=q;10:key=down;11:key=enter;15:key=q;18:key=down;19:key=enter;23:key=q;26:key=down;27:key=enter;31:key=q;34:key=q' tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse` | exit 0。4 集的起點是 60、0、0、600，和 PR 的表相同 |
| 驗收條件 2、5（試播 2） | `NFVIEW_UI_SCRIPT='1:click=0,3;3:key=enter;7:key=space;10:key=space;11:key=arrowright;12:key=space;14:key=q;17:key=q'`，同上指令 | exit 0。見下方 log |
| 文件 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 播放回歸 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=4.3ms`，`nonmono=0` |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

試播 1（單集看完門檻）：

| 集 | bookmark | 門檻（PR） | 起點（log） |
|---|---|---|---|
| 1 | 60 | 3243 | `start position=60` |
| 2 | 3300 | 3272.5 | `start position=0` |
| 3 | 3200 | 3132 | `start position=0` |
| 4 | 600 | 3159 | `start position=600` |

試播 2（片尾後重播）：

```
[browse] t=3.549 play start position id=81065 start_s=1140 (bookmark)
[browse] t=3.549 playing id=81065 title=81065 start_ms=548 attempt=1
[events] start position=887 ok
[ui] t=1.669 ended (last frame stays; play button = replay) pos=888.040s
[events] engage position=888 ok
[events] stop position=888 ok
[ui] t=3.449 seek via=replay target=0.000 from=888.040
[events] replay from 0: new session at the next tick
[events] reporting video_id=81065 start_ms=0 (fake, log only)
[events] start position=0 ok
[events] engage position=2 ok
[events] engage position=12 ok
[events] engage position=13 ok
[events] stop position=13 ok
[testcontent] license end (no-auth proxy: no release request)
[browse] t=14.165 play end id=81065 via=Q license released report_ms=0 release_ms=163
```

- 片尾送 1 次 engage 與 stop。重播後是新的 session（`start_ms=0`）與新的 start。
- 暫停、跳轉、再按 1 次空白鍵，各送 1 筆 engage。按 `Q` 結束時送 engage 與 stop。
- 舊 session 沒有送第 2 次 stop。
- 整段只有 1 次播放（`attempt=1`），license end 與 release 各 1 次。重播沒有重新取得 license。

## 交給 qa

- 用真實帳號確認「繼續觀看」的單集起點，以及片尾後重播的回報。每次播放都經 `tools/nflease.py run --`。
