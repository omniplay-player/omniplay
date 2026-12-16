# qa 報告：TD-PSS-SIGTERM

- **Issue／PR：** issue #176，PR #179（合併 commit `98dd8b2`）
- **版本：** 改前 `cae7916`（合併 commit 的第 1 個 parent），改後 `98dd8b2`。2 個版本的 `tools/` 都用 `git archive` 取出，各自執行。不是 rc。只改工具，qa 沒有 build。
- **日期：** 2026-12-15 17:10～17:32
- **執行環境：** 播放器用 v0.3.1-rc.1 的 `nfview`，複製到 scratchpad，路徑只有 qa 使用。暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。每次都經 `tools/lowload.sh --max 4 --lock nfperf.lock`，播放加主 tree 的 `tools/headless.sh` 字首。只用 Sintel。
- **結論：** PASS（驗收 1～4）。

## 測法

- 指令：`PSS_WARMUP=5 pss_breakdown.sh "^<nfview> test-play" 20 -- tools/headless.sh <nfview> test-play 60`。量測約在播放第 26 秒結束，播放還沒有結束。
- 每行輸出加上時間戳記。比較 3 個時間：最後 1 行結果（`pss_avg=... diff=`）、`pss_breakdown.sh` 結束、`lowload.sh` 印出最後 1 行並結束（lock 釋放）。
- 之後用 `pgrep -fc` 數還在執行的 `test-play`。

## 結果

| 條件 | 情境 | 改前 | 改後 |
|---|---|---|---|
| 1 | 結果到腳本結束 | 36.587 s | 0.056 s |
| 1 | 結果到 `lowload.sh` 結束 | 36.600 s | 0.061 s |
| 1 | 整次執行（含 lowload 的等待後） | 62.5 s | 26.2 s |
| 1 | 結束後的 `test-play` | 0 | 0 |
| 3 | pattern 找不到程序：錯誤訊息到腳本結束 | 27.146 s | 0.104 s |
| 3 | 錯誤路徑的結束碼 | 1 | 1 |
| 3 | 錯誤路徑，結束後 2 秒的 `test-play` | 0 | 0 |

- 改前：`test-play 60` 收不到 SIGINT，腳本等它播完。播放 log 有 `queues max:` 與 `cdm:` 結尾行，是正常播完才有的行。
- 改後：播放 log 停在 `sync t=20.0s`（量測）與 `sync t=30.0s`（錯誤路徑），沒有結尾行。腳本在量測結束後停止播放。
- 條件 3 的訊息：`no process matches after start: ^qa-no-such-process`。2 版都在等 30 秒後失敗。
- 改前的「結束後 0 個」是因為腳本一直等到播放結束。改後是腳本主動停止播放。

SIGKILL 的路徑（改後，platform 報告沒有驗證的項目）：

| 指令 | 結果到腳本結束 | 結束後的程序 |
|---|---|---|
| `bash -c 'trap "" TERM INT; while :; do sleep 1; done'` | 5.055 s | 0 |

- 指令忽略 TERM，腳本等 5 秒後送 SIGKILL，結束碼 0。

## 其他條件

| 條件 | 結果 | 證據 |
|---|---|---|
| 2 格式 | PASS | 改前與改後輸出的欄位名稱與分類名稱相同（`cpu_avg`、`pss_avg`、`partial`、`sum`、`diff` 與 `gpu_mesa`、`heap` 等分類）。量測值：改前 `cpu_avg=25.3% pss_avg=232MiB diff=-0.0%`，改後 `cpu_avg=25.8% pss_avg=225MiB diff=0.2%`，都是 `samples=20 partial=0` |
| 4 lowload 與 headless | PASS | 5 次都經 `tools/lowload.sh`。`lowload=1` 4 次，改後的量測 1 次是 `lowload=0`（`load_max=8.56`）。條件 1 是結束的時間，不是 CPU 的比較，依決定 79 採用 |

- `lock_after`：qa 在每次結束後用 `flock -n` 檢查 lock，5 次都是 `held`。原因是 qa 的佇列中下一個工作（v0.3.1-rc.1 實測）在等同一個 lock，lock 一釋放，它就取得 lock。所以 lock 釋放的時間用 `lowload.sh` 結束的時間計算。

## 原始資料

- 記錄：scratchpad 的 `psig.out`、`psig/*.log`（有時間戳記）、`psig/*.play.log`、`psig/keys-old`、`psig/keys-new`。
- 腳本：scratchpad 的 `psig.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:40～00:51
- **執行環境：** `tools/perf/pss_breakdown.sh` 用 `526e24b` 的版本（`git archive` 取出，和主 tree 相同）。播放器是 scratchpad 的 `D1/bin/omniplay`（rc 執行檔的複本，sha256 開頭 `7948add908d8798e`，相同）。用複本的原因：pss_breakdown 的 pattern 只比對 qa-2 自己的程序，不比對其他人同時執行的 rc。暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。每次都經 `tools/lowload.sh --max 99 --hold 1`，播放加主 tree 的 `tools/headless.sh` 字首。只用 Sintel。
- **文件比對：** `git diff 98dd8b2 526e24b -- tools/perf/pss_breakdown.sh | wc -l` 是 0（相同）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 量測結束後停止播放 | PASS | `PSS_WARMUP=5 pss_breakdown.sh "^<rc> test-play" 20 -- headless.sh <rc> test-play 60`：最後 1 行結果到腳本結束 0.077 s，到 `lowload.sh` 的最後 1 行 0.085 s。結束後的 `test-play` 0 個。播放 log 停在 `sync t=20.0s`，沒有 `queues max:` 與 `cdm:` 結尾行。結束碼 0。`lowload: load_max=23.22 lowload=1` |
| 2 格式 | PASS | 輸出欄位有 `cpu_avg`、`cpu_max`、`pss_avg`、`pss_max`、`partial`、`samples`、`diff` 與 `cdm_heap`、`cdm_so` 等分類。`cpu_avg=35.5% pss_avg=200MiB diff=0.5%`，`samples=20 partial=0` |
| 3 pattern 找不到程序 | PASS | 訊息 `no process matches after start: ^qa-no-such-process` 到腳本結束 0.106 s。結束碼 1。結束後 2 秒的 `test-play` 0 個。`lowload: load_max=23.20 lowload=1` |
| SIGKILL 的路徑 | PASS | `bash -c 'trap "" TERM INT; while :; do sleep 1; done'`：結果到腳本結束 5.138 s，結束後的程序 0 個，結束碼 0。`lowload: load_max=22.07 lowload=1` |
| 4 lowload 與 headless | PASS | 3 次都經 `tools/lowload.sh`，播放經 `tools/headless.sh` |

- 本任務的驗收是結束的時間，不是 CPU 的比較。load 在 19.88～23.22 之間，時間仍在 0.11 s 內（SIGKILL 路徑是設計上的 5 秒）。

原始資料：scratchpad 的 `D1/perf.sh`、`D1/perf.log`、`D1/perf/sig-*.log`（有時間戳記）、`D1/perf/sig-*.play.log`（本機，沒有 commit）。
