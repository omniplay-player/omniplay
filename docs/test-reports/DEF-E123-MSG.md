# 測試報告：DEF-E123-MSG

- **Issue／PR：** issue #79，PR #80（head `d859c40`）
- **Review：** PASS（PR #80 留言）
- **合併 commit：** `1ed6760`（`tools/issue.py merge 80`，父 commit `52b3ddb`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md  | 2 +-
 src/netflix.rs | 6 +++++-
 2 files changed, 6 insertions(+), 2 deletions(-)
```

`E123_MESSAGE` 改成 lead 定稿的文字。`docs/usage.md` 的引用改成相同文字。`license_messages` 測試加上 2 項檢查：訊息含「再按「重試」」、不含服務名稱，`docs/usage.md` 含相同訊息。按鈕行為沒有改。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 80`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 3。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed |
| 合併與 push | `tools/issue.py merge 80` | `MERGED PR #80 (DEF-E123-MSG) as 1ed6760; pushed main` |
| 一行試播 | `cargo test --release --locked --lib license_messages` | 1 passed |
| 驗收條件 1 | `rg -n 'E123_MESSAGE' src/netflix.rs` | 第 605 行和 issue 的定稿逐字相同 |
| 驗收條件 2 | `rg -n '等 2 分鐘' src docs/usage.md` | 0 筆 |
| 驗收條件 2 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 驗收條件 3（play） | `NFVIEW_FAKE_E123=1 NFVIEW_UI_SCRIPT="3:key=enter;25:key=q" tools/headless.sh ./target/release/nfview play --fake` | exit 0。見下方 log |
| 驗收條件 3（browse） | `NFVIEW_FAKE_E123=1 NFVIEW_UI_SCRIPT="2:key=enter;4:key=enter;8:key=enter;25:key=escape;28:key=q" tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse` | exit 0。見下方 log |
| 驗收條件 4（clippy） | `cargo clippy --release --all-targets` | 只有 `src/engine.rs:2853`，和合併前相同（TD-SEEK-LATENCY 修正） |
| core dump | `coredumpctl list --since -5min` | 沒有項目 |

play 指令模式：

```
[testcontent] license request 1: fake E123 (NFVIEW_FAKE_E123), no request sent
[engine] 同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，再按「重試」。名額可能要幾分鐘才會釋放。仍然顯示這則訊息時，請再按一次「重試」。
[ui] t=3.000 retry via=Enter armed: runs in 5.9s (10 s gap)
[ui] t=8.912 retry via=countdown
[play] retry after E123 (attempt 2)
[play] engine finished via=retry report_ms=0 release_ms=1
[play] playing after retry (attempt 2) start_ms=679
[ui] t=25.001 quit via=Q
[play] engine finished via=exit report_ms=0 release_ms=10
```

browse 嵌入模式：

```
[testcontent] license request 1: fake E123 (NFVIEW_FAKE_E123), no request sent
[engine] 同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，再按「重試」。名額可能要幾分鐘才會釋放。仍然顯示這則訊息時，請再按一次「重試」。
[ui] t=3.218 retry via=Enter armed: runs in 6.0s (10 s gap)
[play] retry after E123 (attempt 2)
[browse] t=14.001 play retry id=95034000 attempt=2
[browse] t=14.003 play end id=95034000 via=retry license released report_ms=0 release_ms=2
[browse] t=14.621 playing id=95034000 title=81034 start_ms=620 attempt=2
[browse] t=25.006 play end id=95034000 via=Esc license released report_ms=0 release_ms=4
[browse] t=28.000 quit via=Q
```

- 重試流程和 G7-RETRY 相同：從 E123 到重試相隔 10 s 以上，舊 engine 結束後新 engine 才開始播放。
- `tools/issue.py merge` 只在 `../wt/platform-merge` build。主 tree 的 `target/release/nfview` 要另外 build，否則仍顯示舊訊息。第 1 次試跑用到舊執行檔，重新 build 後才是上表的結果。

## 交給 qa

- 用主 tree 的執行檔跑上方 2 個指令，確認畫面上的訊息與「重試」按鈕。不需要播 Netflix。
- lead 判斷：`test-play`、`test-seek` 沒有「重試」按鈕，只在設了 `NFVIEW_FAKE_E123` 時出現這則訊息。不處理。
