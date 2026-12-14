# 測試報告：G7-SUBS

- **Issue／PR：** issue #29，PR #30（head `17d34b7`，第 2 輪）
- **Review：** PASS（PR #30 留言）
- **合併 commit：** `8665514`（`tools/issue.py merge 30`，父 commit `cc66440`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/ui.rs | 182 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++------
 1 file changed, 165 insertions(+), 17 deletions(-)
```

PR 頁面另外列出的 docs、handoff、backlog 檔案不屬於本任務，原因是當時 origin/main 落後。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 30`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 2、3。聲音送到 null sink `nfnull`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 130 passed，另 1 passed，0 failed（合併前 lib 127 個） |
| 合併與 push | `tools/issue.py merge 30` | `MERGED PR #30 (G7-SUBS) as 8665514; pushed main` |
| 驗收條件 2 | 12 個 `--subs`（`zh-Hant.vtt` 複製成 `aa`～`ll`，放在 scratchpad），腳本依序選 `aa`～`jj` 共 10 種，每 2 秒 1 次 | exit 0。10 次都換成該語言，latency 4.4～11.5 ms。選第 9 種（`ii`）時 `evict aa`，第 10 種時 `evict bb` |
| 驗收條件 3（字幕回歸） | `--subs tests/fixtures/subs/zh-Hant.vtt`，選 `en`、關閉、`zh-Hant` | exit 0。預設 `zh-Hant`，`en` 在 47.3 ms 顯示，`zh-Hant` 從 cache 取（`shown (cached)`） |
| 驗收條件 3（回歸） | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=3.3ms`，`frames=8/8`，`nonmono=0` |
| core dump | `coredumpctl list --since -10min` | 沒有新項目 |

驗收條件 2 的 log（節錄）：

```
[ui] subtitles: prefetch (none)
[ui] t=3.303 subtitles=aa via=script
[ui] t=3.309 subtitles=aa shown cues=14 latency=6.6ms
...
[ui] t=19.301 subtitles=ii via=script
[ui] subtitles: evict aa
[ui] t=19.312 subtitles=ii shown cues=14 latency=11.5ms
[ui] t=21.301 subtitles=jj via=script
[ui] subtitles: evict bb
[ui] t=21.306 subtitles=jj shown cues=14 latency=5.7ms
frames: shown=529 dropped=0 (0.00%) span=22.54s avg_fps=23.43
```

字幕回歸的 log：

```
[ui] t=0.000 subtitles=zh-Hant via=default
[ui] t=0.075 subtitle menu: 關閉 nl en fr de it pl pt ru es vi zh-Hant
[ui] subtitles: prefetch vi,zh-Hant
[ui] t=5.558 subtitles=en shown cues=26 latency=47.3ms
[ui] t=8.502 subtitles=關閉 via=script
[ui] t=11.501 subtitles=zh-Hant shown (cached) latency=0.0ms
```

### 觀察

- 驗收條件 2 的 12 個檔都不是預設語言（`zh-Hant`），所以 `prefetch (none)`。驗收條件 2 要求「prefetch 只列出設計決定 1 的語言」。platform 沒有對照設計決定 1，交給 qa 判定。
- 字幕回歸時是 `prefetch vi,zh-Hant`。`zh-Hant` 是預設，`vi` 是清單中 `zh-Hant` 前面的一條。這是否符合設計決定 1，請 qa 對照 issue #29。

## 交給 qa

- 依 issue #29 的驗收條件 2、3 實測，加主 tree 的 `tools/headless.sh`。
- 依 issue #29 的設計決定 1，判定上一節的兩行 prefetch 是否正確。
