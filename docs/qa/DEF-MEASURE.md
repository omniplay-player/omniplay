# qa 報告：DEF-MEASURE

- **Issue：** issue #67（合併 `28881f5`）
- **版本：** main 的 `tools/measure.sh`（`28881f5`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree。量測對象是 `yes > /dev/null`。13:41 的 load average 48.05、35.91、28.53。
- **結論：** 條件 1、2、4 PASS。條件 3 的 `elapsed` 與中途結束 PASS。`cpu_avg` 是 78.8%，低於 95%。原因是 CPU 滿載，`yes` 分不到整顆核心，不是工具的錯誤。低負載重量 `cpu_avg` 99.9%，條件 3 PASS，見下方。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 量測中程序結束 | PASS | 第 5 s 結束 `yes`：`cpu_avg=65.1% cpu_max=70.7% ... procs=0 secs=10 elapsed=10.3 samples=4 partial=1`。沒有負值 |
| 2 輸出欄位 | PASS | 原有欄位的名稱與順序不變，後面加上 `elapsed`、`samples`、`partial` |
| 3 量 10 s | 見結論 | `cpu_avg=78.8% cpu_max=89.5% pss_avg=0MiB pss_max=0MiB procs=1 secs=10 elapsed=10.1 samples=10 partial=0`。`elapsed` 在 9.5～10.5 之內 |
| 4 用法 | PASS | 用法註解不變。不加參數時的錯誤（`$1: unbound variable`）和改動前相同 |
| shellcheck | PASS | 沒有警告 |
| 清理 | PASS | 測完 `pgrep -fa '^yes'` 沒有結果 |

- 中途結束時 `samples=4`。第 5 s 結束前的完整取樣是 4 次，和 platform 的結果相同。條件寫「約 5」，判定符合。

## 低負載重量

- 17:42 經 `tools/lowload.sh --max 4 --hold 30` 量 10 s，`lowload=1`，`load_max` 3.48。執行檔是 main `ab7a4ea` 的 `tools/measure.sh`。
- 結果：PASS。`cpu_avg` 99.9%，≥ 95%。

```
cpu_avg=99.9% cpu_max=100.6% pss_avg=0MiB pss_max=0MiB procs=1 secs=10 elapsed=10.1 samples=10 partial=0
no yes left
```

- 高負載時的 78.8% 是 CPU 不足造成，不是工具的錯誤。條件 3 改判 PASS。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **檢查對象：** tag `v0.3.0-rc.1` 的檔案（`git show v0.3.0-rc.1:<檔案>`）。rc 執行檔在 `/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`
- **日期：** 2026-12-14 23:12～23:50
- **結論：** PASS。tag 的 `tools/measure.sh` 和 main 相同。

| 項目 | 結果 | 證據 |
|---|---|---|
| shellcheck | PASS | tag 的 `tools/measure.sh` 沒有警告 |
| 輸出欄位 | PASS | rc 的量測都有 `elapsed`、`samples`、`partial`。例如 sbgcpu：`secs=60 elapsed=60.1 samples=60 partial=0` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/docchk/`（本機，沒有 commit）。腳本是上一層的 `docchk.sh`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
