# qa 報告：TD-LOADGATE

- **Issue：** issue #73（合併 `b502547`）
- **版本：** main 的 `tools/lowload.sh`（`b502547`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree。load average 24～30，所以執行的流程用 `--max 1000` 驗證。
- **結論：** PASS。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 逾時 | PASS | `--max 1 --hold 2 --wait 5`：`timeout waited=5 load=29.60`，結束碼 124，指令沒有執行 |
| 回傳結束碼 | PASS | `--max 1000 --hold 2 --no-lock -- sh -c 'exit 5'`：`lowload: ... lowload=1 waited=2`，結束碼 5 |
| 包 `measure.sh` | PASS | `yes` 在背景：`cpu_avg=98.4% ... elapsed=5.1 samples=5 partial=0`，之後 `lowload: load_start=27.95 load_end=26.27 load_max=27.95 lowload=1`，結束碼 0 |
| TERM 轉送 | PASS | 背景執行 `-- sleep 30`，4 s 後送 TERM 給 lowload.sh：結束碼 143，沒有殘留的 `sleep 30` |
| 清理 | PASS | 測完沒有殘留的 `yes` |
| shellcheck | PASS | 沒有警告 |

- 開頭的註解有用法、預設值、逾時、鎖檔與訊號的行為。
- 之後 qa 的效能量測改用 `tools/lowload.sh` 包 `measure.sh` 與 `regress.sh`（lead 決定 51）。`lowload=0` 的結果不用。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **檢查對象：** tag `v0.3.0-rc.1` 的檔案（`git show v0.3.0-rc.1:<檔案>`）。rc 執行檔在 `/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`
- **日期：** 2026-12-14 23:12～23:50
- **結論：** PASS。rc 的判定量測都經 `tools/lowload.sh --max 4`。

| 項目 | 結果 | 證據 |
|---|---|---|
| shellcheck | PASS | tag 的 `tools/lowload.sh` 沒有警告，和 main 相同 |
| 高負載時不採用 | PASS | tsl 第 2 次：`load_max=5.55 lowload=0`，判定為無效，重跑後 `lowload=1` |
| 低負載時執行 | PASS | sbgcpu 不透明度 0：`load_max=3.37 lowload=1 waited=320` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/docchk/`（本機，沒有 commit）。腳本是上一層的 `docchk.sh`。
