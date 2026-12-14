# 測試報告：DEF-NFVIEW-CTRLC2

- **Issue／PR：** issue #59，PR #60（head `39a5e47`）
- **Review：** PASS（PR #60 留言）
- **合併 commit：** `d7bffe5`（`tools/issue.py merge 60`，父 commit `a56fdb4`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                   |   6 ++-
 src/bin/nfview/commands/play.rs |  28 +++++++----
 src/browse.rs                   |  30 +++++------
 src/interrupt.rs                | 107 ++++++++++++++++++++++++++++++++++++++++
 src/lib.rs                      |   1 +
 5 files changed, 146 insertions(+), 26 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 60`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑 `play --fake` 與 `browse --fake`。
4. 用 scratchpad 的腳本送 SIGINT。腳本給 nfview 一個專用的環境變數，再用它找出自己的 PID，以免送到其他角色同時執行的 nfview。

## 結果

| 項目 | 方法 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 250 passed，1 ignored，另 1 passed，0 failed（合併前 lib 245 個） |
| 合併與 push | `tools/issue.py merge 60` | `MERGED PR #60 (DEF-NFVIEW-CTRLC2) as d7bffe5; pushed main` |
| 驗收條件 1（play） | `play --fake`，播放 5 s 後送 2 次 SIGINT，間隔 10 ms | 結束碼 130。第 2 次印出提示，engine 正常結束 |
| 驗收條件 2（play） | `play --fake`，送 3 次 SIGINT，間隔 3 ms | 結束碼 130。第 3 次強制結束，沒有 `engine finished`。沒有 core dump |
| 驗收條件 1（browse） | `browse --fake`，開始播放 5 s 後送 2 次 SIGINT | 結束碼 130。有 `play end ... via=Ctrl-C license released` |
| browse 首頁（沒有 engine） | 首頁就緒 1 s 後送 2 次 SIGINT | 結束碼 130。`[browse] stopping`，行為不變 |
| 驗收條件 3（play 按 q） | `NFVIEW_UI_SCRIPT="6:key=q" tools/headless.sh ./target/release/nfview play --fake` | exit 0，`engine finished via=exit` |
| 驗收條件 3（browse 按 q） | `NFVIEW_UI_SCRIPT="2:key=enter;4:key=enter;10:key=q;12:key=q"` | exit 0，`play end ... via=Q license released` |
| 文件 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 播放回歸 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=1.6ms`，`nonmono=0` |
| core dump | `coredumpctl list nfview --since -5min` | 沒有項目 |

play，2 次 SIGINT：

```
[nfview] stopping: the license is released first; press Ctrl-C twice more to quit now
[nfview] finishing license release; press Ctrl-C again to quit now
[events] stop position=4 ok
[testcontent] license end (no-auth proxy: no release request)
[play] engine finished via=exit report_ms=0 release_ms=14
interrupted
```

play，3 次 SIGINT：

```
[nfview] stopping: the license is released first; press Ctrl-C twice more to quit now
[nfview] finishing license release; press Ctrl-C again to quit now
[events] stop position=5 ok
[testcontent] license end (no-auth proxy: no release request)
```

browse，2 次 SIGINT：

```
[browse] stopping: the license is released first; press Ctrl-C twice more to quit now
[testcontent] license end (no-auth proxy: no release request)
[browse] finishing license release; press Ctrl-C again to quit now
[browse] t=9.637 play end id=95034000 via=Ctrl-C license released report_ms=0 release_ms=15
[browse] t=9.621 interrupted; closing
```

- 測試內容的 license 只印 `license end`，因為不送 release 請求。Netflix 路徑的 `license released` 由 qa 驗收。

## 交給 qa

- 在租約內用 Netflix 驗收：release 期間按第 2 次 Ctrl-C 後，log 仍有 `license released`，結束碼 130。每次播放都經 `tools/nflease.py run --`。
