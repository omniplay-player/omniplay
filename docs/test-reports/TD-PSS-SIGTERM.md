# 測試報告：TD-PSS-SIGTERM

- **Issue／PR：** issue #176，PR #179（head `0b9ed68`）
- **Review：** 第 2 輪 PASS（PR #179 留言）
- **合併 commit：** `98dd8b2`（`tools/issue.py merge 179`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 tools/perf/pss_breakdown.sh | 19 ++++++++++++++-----
 1 file changed, 14 insertions(+), 5 deletions(-)
```

`pss_breakdown.sh` 結束時改送 SIGTERM 給啟動的指令。指令 5 s 內沒有結束，再送 SIGKILL。非互動的 bash 用 `&` 啟動的指令會忽略 SIGINT，所以舊版要等指令自己結束。只改 `tools/perf/`，沒有改 Rust 程式。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 944 s），再執行 `tools/issue.py merge 179`。
2. 合併後，在主 tree 經 `tools/lowload.sh --max 4` 執行 `pss_breakdown.sh`（`lowload=1`，`load_max=3.49`）。用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
3. 量測對象是 M1 合併後的 `omniplay`，指令是 `PSS_WARMUP=5 tools/perf/pss_breakdown.sh "^<執行檔> test-play" 20 -- tools/headless.sh <執行檔> test-play 60`。內容是 Sintel。
4. 每行輸出加上時間戳記。腳本結束後，用 `pgrep -fc` 計算還在執行的 `test-play`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 417 passed，2 ignored，0 failed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 179` | `MERGED PR #179 (TD-PSS-SIGTERM) as 98dd8b2; pushed main` |
| 量測 | `pss_breakdown.sh`，20 s | `cpu_avg=25.4% cpu_max=36.5% pss_avg=223MiB pss_max=224MiB procs=1 secs=20 elapsed=20.1 samples=20 partial=0`，`sum 223.6`，`diff=0.3%` |
| 結束時間 | 最後 1 行（`pss_avg=223MiB diff=0.3%`）到腳本結束 | 0.087 s |
| 結束時間 | 最後 1 行到 `lowload.sh` 結束 | 0.142 s |
| 留下的程序 | `pgrep -fc "^<執行檔> test-play"` | `remaining=0` |

- PR 的結果是 0.003 s 與 0.110 s，修正前是 36 s。這次的結果和 PR 相同等級。
- 播放指定 60 s，量測在約 26 s 結束。所以腳本有停止還在播放的指令，不是等它自己結束。

## 沒有驗證的項目

- 指令 5 s 內沒有結束時改送 SIGKILL：這次指令收到 SIGTERM 就結束。以 PR 的測試與 review 為準。

## 交給 qa

- 照 issue #176 的驗收條件。
