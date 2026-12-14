# 測試報告：G6-SEEK-FIX2

- **Issue／PR：** issue #107，PR #126（head `968b6cd`）
- **Review：** PASS（PR #126 留言）
- **合併 commit：** `a84161e`（`tools/issue.py merge 126`，父 commit `d5f34c8`）
- **版號線：** v0.4.0。v0.3.1 走 hotfix（`docs/workflow/release.md` 第 6 節），等 qa 判定 Done 後執行
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/perf/seek.md       |  77 ++++++++
 src/engine.rs           | 510 ++++++++++++++++++++++++++++++++++++++++++------
 src/seek_index.rs       |  19 +-
 src/testcontent.rs      |  18 ++
 tools/perf/conn-curl.sh |  21 +-
 5 files changed, 579 insertions(+), 66 deletions(-)
```

lead 決定 64：跳轉後第 1 個片段用低碼率軌（方案 A），片段請求在輔助執行緒開啟（方案 C）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 277 passed，1 ignored，0 failed |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 126` | `MERGED PR #126 (G6-SEEK-FIX2) as a84161e; pushed main` |
| 功能檢查 | `NFVIEW_SEEK_TRACE=1 tools/headless.sh ./target/release/nfview test-seek '3:seek=400;8:seek=716;13:quit'` | exit 0。見下表 |
| 一行試播 | `NFVIEW_SEEK_TRACE=1 tools/lowload.sh --max 4 --wait 1800 -- <主 tree>/tools/headless.sh ./target/release/nfview test-seek '3:seek=716;8:seek=96;13:quit'` | exit 124：`timeout waited=1800 load=7.76`。1800 秒內 load 沒有降到 4 以下，指令沒有執行 |
| regress | `tools/lowload.sh --max 4 --wait 1800 -- tools/regress.sh --base <v0.3.0-rc.1 的結果>` | `summary pass=16 diff=0`，但 `lowload=0`（load 2.89～6.38） |
| core dump | `coredumpctl list --since -3min` | 沒有項目 |

功能檢查（不經 lowload，只看行為，不當驗收數值）：

| 跳轉目標 | 第 1 個片段 `v_bytes`（TD-SEEK-LATENCY 合併時） | `v_bytes`（本次） | `resume_ms` |
|---|---|---|---|
| 400 秒 | 1719426 | 347045 | 477 |
| 716 秒 | 2039372 | 465421 | 676 |

- 第 1 個片段變小約 80%，表示改用低碼率軌。
- 一行試播與 regress 都沒有得到 `lowload=1` 的結果。依決定 53，延遲數值不能用本報告判定。延遲的驗收數值以 PR #126 內文與 qa 為準。

## 交給 qa

- 照 lead 的 review 註記：方案 C 讓所有內容（含 Netflix）的片段請求都在輔助執行緒開啟。Netflix 實測要確認一般播放與跳轉沒有退步（播放順暢、跳轉後恢復、license 釋放）。
- 暫停中跳轉時，畫面停在 480p，繼續播放才回到 1080p。這是已知行為，不算失敗。
- 延遲量測要在 load < 4 時經 `tools/lowload.sh --max 4` 執行。
