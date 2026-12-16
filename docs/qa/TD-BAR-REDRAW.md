# qa 報告：TD-BAR-REDRAW

- **Issue：** issue #164（合併 commit `75f2a77`）
- **版本：** 改前 `fc260f5`（`75f2a77^1`），改後 `75f2a77`。2 版都用 `git archive` 取出再 build。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令都加主 tree 的 `tools/headless.sh`。只用 `--fake` 與 Sintel。
- **結論：** PASS。

## 結果

| 驗收 | 結果 | 證據 |
|---|---|---|
| 1 單元測試 | PASS | 改後 `player_bar::tests` 的 `bar_hide_wait`、`bar_title_text`、`time_format` ok |
| 2 結束畫面的 CPU | PASS | `test-play 900`，跳到 880 秒，播完後量 30 秒（`tools/measure.sh`）。改前 `cpu_avg=7.4% cpu_max=9.0%`，改後 `cpu_avg=1.1% cpu_max=2.1%`。2 次都是 `procs=1 samples=30 partial=0` |
| 3 regress | PASS | 改後 `--base <改前的結果>`：`summary pass=16 diff=0` |
| 3 `browse --fake` | PASS | 播放 1 集、拖曳進度條 2 次、等控制列隱藏。去掉時間欄位後，2 版都是 59 行，diff 0。控制列顯示與隱藏都是 6 次，時間相差不到 0.04 秒 |
| 4 `cargo test` | PASS | 改前 401 passed，改後 402 passed，0 failed。clippy 依 platform 的結果 |

- 量測與 regress 都經 `tools/lowload.sh --max 99 --hold 1`。`load_max`：量測 26.02，regress 14.89 與 12.53。本機有不屬於本專案的負載，依決定 79 採用。

## 說明

- 驗收以外，qa 也量了暫停畫面。腳本等待的 log 字樣（`paused`）沒有出現，量測開始時程式已依腳本結束（`procs=0 partial=1`）。這組數字不能用，不列入判定。

## 原始資料

- scratchpad 的 `br.sh`、`brm.sh`、`br.log`、`br/`。
