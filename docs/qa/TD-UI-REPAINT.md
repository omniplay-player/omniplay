# qa 報告：TD-UI-REPAINT

- **交接單：** `handoff/TD-UI-REPAINT.md`（合併 commit `35e26cd`）

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:19～17:21、18:20
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** PASS（條件 2、3）。條件 1 只記錄。條件 4 是原始碼項目。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 控制列顯示與隱藏 | 只記錄 | 顯示：`cpu_avg=31.2%`，`pss_avg=265MiB`。隱藏：`cpu_avg=30.5%`，`pss_avg=298MiB`。CPU 差 0.7 個百分點（目標 ≤ 3） |
| 2 行為回歸 | PASS | 暫停、播放、音量 90%、靜音、取消靜音、字幕選單、選 en（233.9 ms 顯示）、全螢幕（8.4 ms）、Esc（9.6 ms）、q 都有對應的 log 行。rc=0，`dropped=0 (0.00%)`，`p95\|err\|=2.8ms`，`nonmono=0` |
| 3 不正確的腳本項目 | PASS | 印 2 行：`bad item 1e30:key=q`、`bad item x`。`t=3.001 quit via=Q`，rc=0，沒有 panic |

- 條件 1 的量測時 load 約 11～13，沒有經 `tools/lowload.sh`（決定 53）。只記錄，不判定。
- 原始碼項目：主 tree `1d35ffc` 的 `cargo test` 是 `260 passed; 0 failed; 1 ignored`。
- 原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
