# qa 報告：TD-AUDIO-STATS

- **交接單：** `handoff/TD-AUDIO-STATS.md`（合併 commit `62158f1`）

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:39～17:41
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。load 約 4.3。
- **結論：** PASS（條件 2、3、4）。條件 1、5 是原始碼項目。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 每秒一行 | PASS | 播放 30 s，34 行。暫停那一刻多 2 行 `frames=0` |
| 2 `first sound` | PASS | 啟動後 3.59 s（`launch=1797241169.176`，`first sound unix=1797241172.762`） |
| 2 音量 50% | PASS | 整秒都在 50% 的行：`rms_out − rms_src` 是 −6.0、−6.0、−6.0、−6.0、−6.1 dB |
| 2 靜音 | PASS | `gain=0.00`，`rms_out=-inf`。取消靜音後 `gain=0.50` |
| 2 暫停 | PASS | 暫停中的行 `frames=0 rms_src=-inf rms_out=-inf` |
| 2 恢復 100% | PASS | `gain=1.00`，`rms_out` 和 `rms_src` 相差 0.0～0.1 dB |
| 3 沒設變數 | PASS | `[audio] stats` 0 行。rc=0，`dropped=0 (0.00%)`，`p95\|err\|=1.5ms`，`nonmono=0` |
| 4 效能 | 只記錄 | 有設：`cpu_avg=25.1%`。沒設：`cpu_avg=25.2%`。差 0.1 個百分點（≤ 1） |

- 條件 4 的量測沒有經 `tools/lowload.sh`（決定 53），只記錄。量測時 load 4.35、4.33。
- 原始碼項目：主 tree `1d35ffc` 的 `cargo test` 是 `260 passed; 0 failed; 1 ignored`。
- 原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
