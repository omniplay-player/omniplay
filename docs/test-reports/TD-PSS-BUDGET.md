# 測試報告：TD-PSS-BUDGET

- **Issue／PR：** issue #56，PR #101（head `12145bb`）
- **Review：** 第 2 次 PASS（PR #101 留言）
- **合併 commit：** `bf11038`（`tools/issue.py merge 101`，父 commit `fce3cac`）
- **版號線：** v0.3.0（最後 1 個目標任務）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/perf/memory.md         | 242 ++++++++++++++++++++++++++++++++++++++++++++
 tools/perf/pss_breakdown.sh | 132 ++++++++++++++++++++++++
 2 files changed, 374 insertions(+)
```

`tools/perf/pss_breakdown.sh` 把 PSS 依對應的來源分類加總。`docs/perf/memory.md` 寫量測結果、前 5 大來源與減量做法。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 101`。這是第 1 個經 clippy 關卡（lead 決定 50）合併的 PR。
3. 跑 sttc lint 與 shellcheck。
4. 用主 tree 的 `tools/headless.sh` 跑 1 次 `pss_breakdown.sh`，確認腳本可以執行。這是功能檢查，不判定記憶體，所以不經 `lowload.sh`，只量 15 秒。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 265 passed，1 ignored，另 1 passed，0 failed |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 101` | `MERGED PR #101 (TD-PSS-BUDGET) as bf11038; pushed main` |
| 驗收條件 4 | `sttc_lint docs/perf/memory.md` | `0 finding(s)` |
| shellcheck | `shellcheck tools/perf/pss_breakdown.sh` | 沒有警告 |
| 腳本功能 | `tools/perf/pss_breakdown.sh "^$PWD/target/release/nfview test-play" 15 -- tools/headless.sh "$PWD/target/release/nfview" test-play 40` | exit 0。`samples=15 partial=0`，分類加總 321.2 MiB，`pss_avg=321MiB diff=0.1%` |
| core dump | `coredumpctl list --since -3min` | 沒有項目 |

- 功能檢查的 load 是 2.08～2.32。量測時間只有 15 秒，數值不能當成驗收結果。
- 驗收條件 1～3（2 種情境各 2 次、加總差 < 10%、前 5 大來源）的數值在 `docs/perf/memory.md`。platform 沒有重量。

## 交給 qa

- 研究與量測工具任務，播放行為沒有改。驗收數值以 `docs/perf/memory.md` 為準。是否需要 qa 核對，由 pm 判定。
