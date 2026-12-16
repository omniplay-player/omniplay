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

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:33～00:52
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令都加主 tree 的 `tools/headless.sh`。只用 `--fake`（`526e24b` 的假資料）與 Sintel。CPU 量測經 `tools/lowload.sh --max 99 --hold 1`，一次只量 1 個。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 單元測試 | — | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 2 結束畫面的 CPU | PASS | `test-play 899`，跳到 879 秒，`ended ... pos=887.959s` 後量 30 秒（`tools/measure.sh`）。`cpu_avg=0.6% cpu_max=2.0%`，`procs=1 samples=30 partial=0`。main 驗收：改前 7.4%，改後 1.1%。`lowload: load_start=20.20 load_end=16.05 load_max=20.28 lowload=1` |
| 3 `browse --fake` | PASS | 播放 1 集、拖曳進度條 2 次、等控制列隱藏。exit 0，72 行。控制列顯示與隱藏共 6 次（main 驗收也是 6 次）：shown 1.527、hidden 3.036、shown 4.184、hidden 7.223、shown 11.173、hidden 14.210。拖曳 2 次都有 `seek done`。`play end ... license released` |
| 3 regress | — | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 4 `cargo test` | — | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

- 量測用 `test-play 899`（不是 900），讓 `measure.sh` 的搜尋式只對到這次的程序。結果 `procs=1`。
- REQ-MSV-061 的 2 個搜尋式：2 個 log，0 個檔案。

### 沒有重測的項目

- 改前與改後的比較：rc 只有 1 個執行檔。數值和 main 驗收的改後（1.1%）同一個等級，低於改前（7.4%）。
- 用真實帳號的播放：main 驗收也沒有做。

### 原始資料

- qa-2 scratchpad 的 `D2/barm.sh`、`D2/misc.sh`、`D2/misc.txt`、`D2/bar/`。
