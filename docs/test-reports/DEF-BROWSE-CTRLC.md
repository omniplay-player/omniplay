# 測試報告：DEF-BROWSE-CTRLC

- **Issue／PR：** issue #61，PR #62（head `95ca18e`）
- **Review：** PASS（PR #62 留言）。nit N1（`interrupt.rs` 的 module doc 把 Failed 畫面列為 not busy，對 play 指令不準確）交給 DEF-BRAND-TEXT（#63）修 doc comment
- **合併 commit：** `1f5778f`（`tools/issue.py merge 62`，父 commit `b48f4f5`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfview/commands/play.rs |  31 +++++++-
 src/browse.rs                   | 168 ++++++++++++++++++++++++++++++++++++++--
 src/interrupt.rs                |  53 ++++++++-----
 3 files changed, 221 insertions(+), 31 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 62`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑 `browse --fake` 與 `play --fake`。
4. SIGINT 用 scratchpad 的腳本送出。腳本用專用的環境變數找出自己的 PID（同 DEF-NFVIEW-CTRLC2）。

## 結果

| 項目 | 方法 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed（合併前 lib 250 個） |
| 合併與 push | `tools/issue.py merge 62` | `MERGED PR #62 (DEF-BROWSE-CTRLC) as 1f5778f; pushed main` |
| 驗收條件 1 | `browse --fake tests/fixtures/browse --fake-delay-ms 0`，`NFVIEW_UI_SCRIPT="2:key=Enter;3:key=Enter"`，`play prepare` 後 0.2 s、0.4 s 各送 1 次 SIGINT | 結束碼 130。取消流程完成，有 `play end ... via=cancel license released` |
| 驗收條件 2 | 同上，送 3 次（間隔 0.2 s） | 結束碼 130。第 3 次強制結束，沒有 `play end`。沒有 core dump |
| 驗收條件 3（browse 播放中 2 次、3 次） | 開始播放 5 s 後送 SIGINT | 都是結束碼 130。2 次時有 `via=Ctrl-C license released` |
| 驗收條件 3（play 播放中 2 次、3 次） | `play --fake`，間隔 1 ms | 都是結束碼 130。2 次時有 `engine finished via=exit` |
| play 啟動中 2 次 | `playing title` 之後立刻送 2 次 | 結束碼 130，`engine finished via=exit`。見下方注意 |
| 驗收條件 3（按 q） | `play --fake` 按 q；`browse --fake` 播放後按 q 兩次 | 都是 exit 0。browse 有 `via=Q license released` |
| 播放回歸 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=2.8ms`，`nonmono=0` |
| core dump | `coredumpctl list nfview --since -5min` | 沒有項目 |

驗收條件 1：

```
[browse] stopping: the playback start is cancelled, its license is released first; press Ctrl-C twice more to quit now
[browse] t=3.344 play cancel id=95034000 via=Ctrl-C
[browse] t=3.344 waiting for a cancelled playback start to end
[browse] finishing license release; press Ctrl-C again to quit now
[browse] t=3.744 play end id=95034000 via=cancel license released report_ms=0 release_ms=252
[browse] t=3.344 interrupted; closing
```

驗收條件 2：

```
[browse] stopping: the playback start is cancelled, its license is released first; press Ctrl-C twice more to quit now
[browse] t=3.277 play cancel id=95034000 via=Ctrl-C
[browse] t=3.277 waiting for a cancelled playback start to end
[browse] finishing license release; press Ctrl-C again to quit now
```

### 注意：play 啟動中的測試

platform 在 `playing title` 這行之後送 SIGINT。這時 engine 已經啟動，所以印出的是播放中的提示（`the license is released first`），不是 PR 的「啟動中」提示（`the start is stopped`）。啟動中的分支由 PR #62 的實測與單元測試 `presses_busy_start_without_engine` 涵蓋。

## 交給 qa

- 用 Netflix 驗收時，要在「準備播放…」期間按 2 次 Ctrl-C，確認 log 有 `license released`，結束碼 130。每次播放都經 `tools/nflease.py run --`。
