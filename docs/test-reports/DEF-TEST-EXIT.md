# 測試報告：DEF-TEST-EXIT

- **Issue／PR：** issue #142，PR #144（head `99e0eb0`）
- **Review：** PASS（PR #144 留言）
- **合併 commit：** `58846d6`（`tools/issue.py merge 144`，父 commit `b32181a`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/play.rs       |   3 +-
 src/bin/omniplay/commands/test_hls.rs   |  15 ++++-
 src/bin/omniplay/commands/test_play.rs  |   4 ++
 src/bin/omniplay/commands/test_video.rs |  85 ++++++++++++++++++++---
 src/ui.rs                               | 116 ++++++++++++++++++++++++++++++--
 5 files changed, 207 insertions(+), 16 deletions(-)
```

開視窗的 `test-*` 指令播放失敗時，3 秒後自己結束，結束碼 1（REQ-PLAY-087）。`play`、`browse` 的行為不變。

## 檢查程序

1. `nfperf.lock` 有量測在用。合併經 `tools/lowload.sh --max 99` 取得鎖後才執行（等待 584 s）。
2. 執行 `tools/issue.py merge 144`。
3. 實測用 `../wt/platform-merge` 的 `omniplay`，它的程式和 `58846d6` 相同。
4. 全部經 `tools/lowload.sh --max 4` 執行（`load_max=2.90`，`lowload=1`）。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
5. regress 的 base 是 D1-HLS 合併後（`072b4a4`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 310 passed，1 ignored，0 failed（合併前 309） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 144` | `MERGED PR #144 (DEF-TEST-EXIT) as 58846d6; pushed main` |
| (1) | `NFVIEW_INJECT_DECODE_ERR=5,6,7 timeout -s TERM 90 headless.sh omniplay test-play 60` | exit 1。`[ui] t=16.178 playback error shown; closing in 3 s`，`t=19.178 closing after the playback error`。有 `license end`。stderr 有 `Error: playback stopped: 影片連續 3 個片段解碼失敗…` |
| (2) | 同一個變數，`test-hls cenc 60` | exit 1。`t=16.505` 顯示錯誤，`t=19.505` 關閉。有 `license end`，stderr 訊息相同 |
| (3) | `headless.sh omniplay test-play 20` | exit 0。`frames: shown=480 dropped=0 (0.00%)` |
| (4) | `NFVIEW_FAKE_E123=99 NFVIEW_UI_SCRIPT="35:key=Q" headless.sh omniplay play --fake` | 顯示 E123 訊息後沒有自己結束。`t=35.000 quit via=Q` 才結束。沒有 `exit_on_error` 的 log。exit 1 是改前的既有行為（PR 內文） |
| (5) | `tools/regress.sh --base <072b4a4 的結果>` | `summary pass=16 diff=0`，exit 0 |

- (1)、(2) 從錯誤畫面到關閉都是 3.000 s（`[ui]` 的 `t=`）。到程序結束的時間沒有另外記錄：我加在 log 前的時間戳沒有作用（都是 `0.000`）。PR 內文記錄 3.062～3.076 s。
- (2) 只測了 `test-play` 與 `test-hls`。`test-video` 以 PR 內文為準。

## 交給 qa

- 照 REQ-PLAY-087 (1)～(5)。
