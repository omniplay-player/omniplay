# 測試報告：TD-CLIPPY

- **Issue／PR：** issue #65，PR #66（head `a9da4aa`）
- **Review：** PASS（PR #66 留言）
- **合併 commit：** `f39a56d`（`tools/issue.py merge 66`，父 commit `40f1682`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/audio.rs                          |  4 ++--
 src/bin/nfview/commands/test_audio.rs |  5 ++---
 src/catalog.rs                        |  2 +-
 src/cdm.rs                            |  2 +-
 src/ffdec.rs                          |  2 +-
 src/mp4.rs                            | 27 +++++++++++++--------------
 src/netflix.rs                        |  2 +-
 src/player.rs                         | 11 +++++------
 8 files changed, 26 insertions(+), 29 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 66`。
3. 在主 tree 跑 `cargo clippy --release --all-targets`，以及 Sintel 回歸。開視窗或出聲的指令加主 tree 的 `tools/headless.sh`。
4. `test-index video` 和改動前的執行檔（`~/.local/opt/nfplay/v0.2.0-rc.1/nfview`）比對輸出。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 66` | `MERGED PR #66 (TD-CLIPPY) as f39a56d; pushed main` |
| 驗收條件 1（一行試播） | `cargo clippy --release --all-targets` | 只剩 1 個警告：`src/engine.rs:2853`（casting to the same type is unnecessary，`i64` -> `i64`）。依 issue 除外，由 TD-SEEK-LATENCY 修正 |
| 驗收條件 3 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=3.7ms`，`nonmono=0` |
| 驗收條件 3 | `tools/headless.sh ./target/release/nfview test-audio 20` | exit 0。`diff=+0.00ms`，`peak=0.925 rms=0.0372`，`max |Pcm::clock() - wall| = 0.4ms` |
| 驗收條件 3 | `./target/release/nfview test-index video`，和改動前的執行檔比對 | exit 0。18 行中只有第 1 行的 `load=` 耗時不同（428 ms 與 555 ms），其他相同。`tfdt: 10/10 match; range requests: 11 (all 206)` |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

## 後續

- lead 決定 50：TD-SEEK-LATENCY（#57，含 `engine.rs:2853` 的修正）合併後，platform 在 `tools/issue.py merge` 加上 `cargo clippy --release --all-targets -- -D warnings`。

## 交給 qa

- 機械式修正，沒有行為改變。是否需要 qa 核對，由 pm 判定。
