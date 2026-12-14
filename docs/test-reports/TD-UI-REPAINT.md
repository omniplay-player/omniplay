# 測試報告：TD-UI-REPAINT

- **分支：** `TD-UI-REPAINT`（`abf0eed`，swe-10）
- **Review：** PASS，見 `handoff/TD-UI-REPAINT-review.md`
- **合併 commit：** `35e26cd`（`git merge --no-ff TD-UI-REPAINT`，父 commit `c1df1ce`）
- **版號線：** v0.2.0 目標任務（舊交接單流程）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/ui.rs | 79 ++++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 1 file changed, 68 insertions(+), 11 deletions(-)
```

合併沒有衝突。沒有新增相依套件。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit TD-UI-REPAINT`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。
3. 用主 tree 的 `tools/headless.sh` 跑驗收條件 2、3 的 `NFVIEW_UI_SCRIPT`。聲音送到 null sink `nfnull`。
4. 比對執行前後的 core dump。
5. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 61 passed，0 failed（合併前 58 個） |
| 驗收條件 3 | `NFVIEW_UI_SCRIPT="1e30:key=q;x;3.0:key=q" tools/headless.sh ./target/release/nfview test-play 20` | exit 0。印 2 行 `bad item`，沒有 panic |
| 驗收條件 2 | 交接單的 10 個動作腳本，`test-play 20` | exit 0。每個動作都有對應 log，統計如下 |
| core dump | `coredumpctl list` | 沒有 nfview、nfplay 的新項目。見下方「其他觀察」 |

驗收條件 3 的輸出：

```
[ui] NFVIEW_UI_SCRIPT: bad item 1e30:key=q
[ui] NFVIEW_UI_SCRIPT: bad item x
frames: shown=21 dropped=0 (0.00%) span=0.86s avg_fps=23.18
```

`span=0.86s` 是畫面統計的長度，不是程序執行時間。程序在腳本的 3.0 秒結束。

驗收條件 2 的輸出（節錄）：

```
[ui] t=2.001 pause via=space pos=0.329s latency=0.0ms
[ui] t=4.000 play via=space pos=0.332s latency=0.0ms
[ui] t=5.004 volume=90% muted=false output=90% via=down
[ui] t=6.001 volume=90% muted=true output=0% via=M
[ui] t=7.001 volume=90% muted=false output=90% via=M
[ui] t=8.503 subtitles=en via=script
[ui] t=8.503 subtitles=en shown (cached) latency=0.0ms
[ui] t=15.001 quit via=Q
frames: shown=273 dropped=0 (0.00%) span=13.38s avg_fps=20.34
sync (pts - clock, after 1 s): n=249 mean=-1.7ms p95|err|=6.9ms max|err|=23.5ms; startup max|err|=2.8ms; checkpoints=2 max|err|=0.7ms
cdm: nonmono=0 decode_errors=0
```

丟棄 0.00%（門檻 < 1%）。p95 6.9 ms（門檻 < 50 ms）。`nonmono=0`。`avg_fps=20.34` 偏低，原因是中間暫停了 2 秒。

platform 只跑了 1 次，沒有和改前的版本比對 log。驗收條件 1（60 秒 CPU 量測與 perf 熱點）也沒有重跑。

## 其他觀察

測試期間（09:07）出現 45 筆 `/usr/lib/xdg-desktop-portal-kde` 與 3 筆 `/usr/bin/ksecretd` 的 core dump，都不是 nfview。時間和 `tools/headless.sh` 啟動無頭 KWin 的時間吻合。可能是 portal 在無頭 KWin 的 D-Bus session 裡被啟動後反覆崩潰。這個問題已轉給 lead。

## 交給 qa

- 依 `handoff/TD-UI-REPAINT.md` 的驗收條件 1～4 實測。開視窗的指令一律加主 tree 的 `tools/headless.sh` 前綴。
- review 建議 1、2（單元測試 `list_thread_panic_is_seen` 涵蓋不足、一行無作用的程式碼）不擋合併。
