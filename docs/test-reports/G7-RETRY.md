# 測試報告：G7-RETRY

- **Issue／PR：** issue #42，PR #44（head `3223804`）
- **Review：** 第 2 輪 PASS（PR #44 留言）
- **合併 commit：** `c3a9470`（`tools/issue.py merge 44`，父 commit `c335497`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfview/commands/play.rs | 118 ++++++++--
 src/browse.rs                   | 192 +++++++++++++++-
 src/netflix.rs                  |  14 +-
 src/testcontent.rs              |  33 +++
 src/ui.rs                       | 469 +++++++++++++++++++++++++++++++++++++++-
 5 files changed, 787 insertions(+), 39 deletions(-)
```

沒有新增相依套件。分支 merge 的 main 不含 TD-SWITCH-END（`e389f8a`）。`issue.py merge` 在最新 main 上 build、test，結果通過。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 44`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 2、3、4。`browse` 一律加 `--fake`。E123 用 `NFVIEW_FAKE_E123=1` 注入，不送請求。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 230 passed，1 ignored，另 1 passed，0 failed（合併前 lib 225 個） |
| 合併與 push | `tools/issue.py merge 44` | `MERGED PR #44 (G7-RETRY) as c3a9470; pushed main` |
| 驗收條件 2（play 指令） | `NFVIEW_FAKE_E123=1 NFVIEW_UI_SCRIPT="3:key=enter;25:key=q" tools/headless.sh ./target/release/nfview play --fake` | exit 0。見下方 log |
| 驗收條件 2（browse 嵌入） | `NFVIEW_FAKE_E123=1 NFVIEW_UI_SCRIPT="2:key=enter;4:key=enter;8:key=enter;25:key=escape;28:key=q" tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse` | exit 0。見下方 log |
| 驗收條件 3（網路中斷） | `NFVIEW_INJECT_NET_ERR=3:120:media NFVIEW_UI_SCRIPT="40:key=enter;45:key=q" tools/headless.sh ./target/release/nfview play --fake` | exit 0。顯示 `網路中斷，按播放鍵重試`。40 s 按 `Enter` 沒有 `retry via=`，畫面行為和原本相同 |
| 驗收條件 4（B3-PLAY 驗收 1、2） | B3-PLAY 報告的同一個腳本 | exit 0。2 次播放都有 `playing`、`license released`、`page=details ready` |
| 驗收條件 4（播放回歸） | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=5.7ms`，`nonmono=0` |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

play 指令模式：

```
[testcontent] license request 1: fake E123 (NFVIEW_FAKE_E123), no request sent
[engine] 同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，等 2 分鐘後再重新播放。
[ui] t=3.000 retry via=Enter armed: runs in 5.9s (10 s gap)
[ui] t=8.923 retry via=countdown
[play] retry after E123 (attempt 2)
[play] engine finished via=retry
[play] playing after retry (attempt 2) start_ms=592
[ui] t=25.021 quit via=Q
[play] engine finished via=exit
```

browse 嵌入模式：

```
[browse] t=4.674 playing id=95034000 title=81034 start_ms=673 attempt=1
[testcontent] license request 1: fake E123 (NFVIEW_FAKE_E123), no request sent
[ui] t=3.315 retry via=Enter armed: runs in 6.0s (10 s gap)
[play] retry after E123 (attempt 2)
[browse] t=14.000 play retry id=95034000 attempt=2
[browse] t=14.003 play end id=95034000 via=retry license released
[browse] t=14.519 playing id=95034000 title=81034 start_ms=518 attempt=2
[browse] t=25.066 play end id=95034000 via=Esc license released
[browse] t=25.571 page=details ready ms=505 id=81034
```

- 舊 engine 結束（`via=retry`）之後，新 engine 才開始播放。
- 從 E123 到重試相隔 10 s 以上（`10 s gap`）。

## 交給 qa

- 依 PR #44 內文的 REQ-PLAY-085 驗收步驟：使用者用網頁版占名額，播放經 `tools/nflease.py run --`。
- 計算重試次數用 `[play] retry after E123 (attempt n)`，不用 `retry via=`（lead 留言）。
