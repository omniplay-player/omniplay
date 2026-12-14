# 測試報告：DEF-SUB-BG

- **Issue／PR：** issue #85，PR #87（head `963eef5`）
- **Review：** PASS（PR #87 留言）
- **合併 commit：** `6b354b7`（`tools/issue.py merge 87`，父 commit `70839c4`）
- **版號線：** v0.3.0（需求 REQ-PLAY-056，凍結的例外）。不 pick 進 `release/v0.2.0`
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                        |  32 ++++++++-
 src/bin/nfview/commands/browse.rs    |  32 +++++----
 src/bin/nfview/commands/play.rs      |  68 +++++++++++++-----
 src/bin/nfview/commands/test_play.rs |  10 ++-
 src/browse.rs                        |  32 ++++-----
 src/subs_render.rs                   | 134 +++++++++++++++++++++++++++++++++--
 src/ui.rs                            |  68 +++++++++++++++++-
 tools/perf/sub_bg_cpu.sh             |  23 ++++++
 tools/perf/sub_bg_measure.py         | 109 ++++++++++++++++++++++++++++
 9 files changed, 447 insertions(+), 61 deletions(-)
```

字幕底框預設不畫（不透明度 0），每行白字加 1 層黑色陰影。`--sub-bg-opacity <0-100>` 與 `NFVIEW_SUB_BG_OPACITY` 設定底框的不透明度。`NFVIEW_UI_SCRIPT` 新增 `shot=<檔案.png>`，只在公開測試內容時截圖。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 87`。第 1 次 `gh pr view` 回 GitHub GraphQL 錯誤，沒有合併。重跑 1 次後成功。
3. 在主 tree 重新 build，跑 clippy、sttc lint、單元測試。
4. 用主 tree 的 `tools/headless.sh` 跑一行試播、截圖量測、不合法值的警告。截圖只用 Sintel，存在 scratchpad。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 263 passed，1 ignored，另 1 passed，0 failed（合併前 260） |
| 合併與 push | `tools/issue.py merge 87` | `MERGED PR #87 (DEF-SUB-BG) as 6b354b7; pushed main` |
| 主 tree build | `cargo build --release --locked --bins` | exit 0 |
| 單元測試 | `cargo test --release --locked --lib` | `opacity_priority`、`opacity_values`、`shot_only_for_test_content` 都 ok |
| clippy | `cargo clippy --release --all-targets` | 只有 `src/engine.rs:2853`，和合併前相同 |
| 文件 | `sttc_lint docs/usage.md` | `0 finding(s)` |
| 一行試播（不透明度 0） | `NFVIEW_SUB_BOX_LOG=1 NFVIEW_UI_SCRIPT='2:key=space;3:seek=11;6:shot=<ref>;7:key=c;9:shot=<base>;10:key=q' tools/headless.sh ./target/release/nfview test-play 30 --subs tests/fixtures/subs/zh-Hant.vtt` | exit 0。2 張截圖 1280x720 |
| 同上，不透明度 60 | 同上，加 `--sub-bg-opacity 60` | exit 0 |
| REQ-PLAY-056 (1) | `python3 tools/perf/sub_bg_measure.py --base base.png --ref ref.png --shot ref.png --log r0.log --expect none` | `base=206.68 shot=206.68 diff=+0.00` → PASS |
| REQ-PLAY-056 (2) | `python3 tools/perf/sub_bg_measure.py --base base.png --ref ref.png --shot s60.png --log r60.log --expect ratio:0.4` | `shot=82.83 ratio=0.4008`，`target=82.67 err=+0.16` → PASS |
| 不合法值（參數） | `--sub-bg-opacity 150`、`--sub-bg-opacity abc` | 各印 1 行 `warning: --sub-bg-opacity "<值>" is not an integer from 0 to 100; the subtitle box opacity is 0`，exit 0 |
| 不合法值（環境變數） | `NFVIEW_SUB_BG_OPACITY=xyz` | `warning: NFVIEW_SUB_BG_OPACITY "xyz" is not an integer from 0 to 100; ...`，exit 0 |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

- 量測區：底框 16800 px，扣掉字形 11422 px，剩 5378 px。
- `sub_bg_measure.py` 要用 numpy 與 Pillow。`python3 -I` 不讀使用者的 site-packages，會找不到 `PIL`。所以用 `python3` 執行。
- 沒有做 CPU 比較（issue 寫明只記錄，不判定）。數值見 PR #87 內文。

## 交給 qa

- 驗收照 REQ-PLAY-056 (1)～(6)。上表的指令可以直接用，執行檔用主 tree 的 `target/release/nfview`（已在 `6b354b7` 重新 build）。
- 本任務是 v0.3.0，不在 v0.2.0-rc.2 內。rc.2 沒有這個改動。
