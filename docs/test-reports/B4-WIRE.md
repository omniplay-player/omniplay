# 測試報告：B4-WIRE

- **Issue／PR：** issue #43，PR #48（head `93dabeb`）
- **Review：** 第 2 輪 PASS（PR #48 留言）。PR 內文是第 1 輪的內容，第 2 輪的說明以 PR 留言為準（review N7）
- **合併 commit：** `909a19d`（`tools/issue.py merge 48`，父 commit `79ea0c8`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfview/commands/browse.rs |  12 +-
 src/bin/nfview/commands/play.rs   |  56 +++--
 src/browse.rs                     | 130 ++++++++++--
 src/lib.rs                        |   1 +
 src/netflix.rs                    | 120 ++++++++++-
 src/playreport.rs                 | 415 ++++++++++++++++++++++++++++++++++++++
 src/ui.rs                         |  28 +++
 tests/fixtures/browse/gen.py      |   7 +
 tests/fixtures/browse/titles.json |   6 +-
 9 files changed, 731 insertions(+), 44 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 48`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑 PR 第 2 輪留言的試播 A、B，再加 1 次不注入 E123、用 `Esc` 結束的 browse 播放。`--fake` 的 sender 只寫 log，不送到 Netflix。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 239 passed，1 ignored，另 1 passed，0 failed（合併前 lib 230 個） |
| 合併與 push | `tools/issue.py merge 48` | `MERGED PR #48 (B4-WIRE) as 909a19d; pushed main` |
| 試播 A（play 指令） | `NFVIEW_FAKE_E123=1 NFVIEW_UI_SCRIPT='12:key=enter;18:key=space;20:key=arrowright;23:key=q' tools/headless.sh ./target/release/nfview play --fake` | exit 0。E123 那次沒有 `[events]`。重試後送 start，暫停、跳轉各送 engage，`Q` 時送 engage 與 stop |
| 試播 B（browse，bookmark 60） | `NFVIEW_FAKE_E123=1 NFVIEW_UI_SCRIPT='1:click=1,0;3:key=enter;15:key=enter;21:key=space;23:key=arrowright;26:key=q' tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse` | 從 bookmark 60 開始（`first_pts=60.000`），`[events]` 順序和 PR 相同。見下方注意事項 |
| browse，`Esc` 結束 2 次 | `NFVIEW_UI_SCRIPT='1:click=1,0;3:key=enter;12:key=escape;14:key=enter;20:key=escape;22:key=q'` | exit 0。2 次都是新的 `reporting ... start_ms=60000`，各自有 start、engage、stop，然後 `license released` |
| log 檢查（REQ-BRW-070） | `rg -i 'cookie\|https?://\|xid=\|params'`（3 份 log） | 沒有符合的行 |
| 播放回歸 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=1.1ms`，`nonmono=0` |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

試播 A：

```
[play] retry after E123 (attempt 2)
[play] engine finished via=retry report_ms=0 release_ms=4
[events] reporting video_id=0 start_ms=0 (fake, log only)
[events] start position=0 ok
[events] engage position=4 ok
[events] engage position=14 ok
[ui] t=23.002 quit via=Q
[events] engage position=14 ok
[events] stop position=14 ok
[play] engine finished via=exit report_ms=0 release_ms=50
```

試播 B：

```
[browse] t=3.504 play start position id=81014 start_s=60 (bookmark)
[browse] t=15.000 play retry id=81014 attempt=2
[browse] t=15.003 play end id=81014 via=retry license released report_ms=0 release_ms=2
[browse] t=15.551 play start position id=81014 start_s=60 (bookmark)
[events] reporting video_id=81014 start_ms=60000 (fake, log only)
[events] start position=60 ok
[ui] t=3.272 seek done target=60.000 first_pts=60.000 frame_ms=834 resume_ms=1234 sync_p95_2s=4.2ms
[events] engage position=64 ok
[events] engage position=74 ok
[events] engage position=74 ok
[events] stop position=74 ok
[browse] t=26.031 play end id=81014 via=Q license released report_ms=0 release_ms=30
```

- 每個結束路徑都有 `report_ms` 與 `release_ms`。`release_ms` 最大 56 ms，遠低於 3 s。

### 注意：試播 B 的腳本

PR 留言的試播 B 腳本在 26 s 按 `Q`，只結束播放、回到詳細頁，程式不會結束。要結束程式，要再按 1 次 `Q`。platform 第一次跑時沒有加，所以由 platform 對 nfview 送 SIGINT 結束。播放與回報的部分在 SIGINT 之前就已經完成，log 如上。

## 交給 qa

- 用真實帳號驗收網頁版「繼續觀看」的位置（REQ-BRW-023），以及 REQ-BRW-052 的 msl 注入。每次播放都經 `tools/nflease.py run --`。
- 第 2 輪的說明以 PR #48 的留言為準。
