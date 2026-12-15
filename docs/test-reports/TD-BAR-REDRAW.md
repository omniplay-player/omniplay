# 測試報告：TD-BAR-REDRAW

- **Issue／PR：** issue #164，PR #172（head `0295084`）
- **Review：** PASS（PR #172 留言）
- **合併 commit：** `75f2a77`（`tools/issue.py merge 172`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/player_bar.rs | 41 ++++++++++++++++++++++++++++++++++++++---
 1 file changed, 38 insertions(+), 3 deletions(-)
```

控制列不會隱藏時（暫停、選單開啟、拖曳中、播完），不再每 5 ms 排 1 次重畫（PR #161 review 觀察 1）。

## 檢查程序

1. 合併前，把 D1-LOGIN-BROWSER 合併後（`34f23e6`）的 `omniplay` 當作 base。
2. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 444 s），再執行 `tools/issue.py merge 172`。
3. 合併後，把 platform-merge 的 `omniplay`（`4294564`，程式和 `75f2a77` 相同）複製出來實測。
4. base 與新版的量測和 `browse --fake` 在同一次 `tools/lowload.sh --max 4` 內執行（`lowload=1`，`load_max=3.11`）。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用 Sintel 與 `--fake`。
5. 結束畫面的量測和 PR 相同：`NFVIEW_UI_SCRIPT="3:seek=880;55:key=q" headless.sh omniplay test-play 900`。log 出現 `ended` 後 2 s，執行 `tools/measure.sh '^<執行檔路徑> test-play' 30`。
6. regress 的 base 是 D1-LOGIN-BROWSER 合併後的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 402 passed，2 ignored，0 failed（合併前 401） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 172` | `MERGED PR #172 (TD-BAR-REDRAW) as 75f2a77; pushed main` |
| 條件 2：base | 結束畫面 30 s | `cpu_avg=6.3% cpu_max=7.0% pss_avg=205MiB pss_max=205MiB procs=1 secs=30 samples=30 partial=0` |
| 條件 2：新版 | 結束畫面 30 s | `cpu_avg=1.1% cpu_max=2.0% pss_avg=213MiB pss_max=213MiB procs=1 secs=30 samples=30 partial=0` |
| 條件 3：`browse --fake` | PR 的腳本 `2:key=enter;4:key=enter;9:tap=640,666;16:tap=320,666;22:key=q;24:key=q` | 2 個都 exit 0。`[ui]`、`[browse]` 行 59 對 59，內容相同，只有 2 行的先後不同（非同步）。`bar shown`、`bar hidden` 各 6 行 |
| 條件 3：regress | `tools/regress.sh --base <34f23e6 的結果>` | `summary pass=16 diff=0`，exit 0。`lowload=1`，`load_max=2.69` |

- 2 個版本都在開始後 14 s 內出現 `ended`（新版 `t=11.740 ended ... pos=888.039s`）。
- 結束畫面的 CPU 從 6.3% 降到 1.1%，和 PR 的結果（6.4% → 1.1%）相同。

## 交給 qa

- 照 issue #164 的驗收條件。
