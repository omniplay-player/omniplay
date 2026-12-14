# qa 報告：TD-PSS-BUDGET

- **Issue／PR：** issue #56，PR #101（合併 commit `bf11038`）

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）。工具與文件用 tag `v0.3.0-rc.1` 的檔案（和 main 相同）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。經 `tools/lowload.sh --max 4`。
- **日期：** 2026-12-15 00:35～00:37
- **結論：** PASS（條件 2、4，與腳本在 rc 上可以執行）。條件 1、3 是研究內容，review 已 PASS。量到的 PSS 只記錄。

| 項目 | 結果 | 證據 |
|---|---|---|
| 腳本執行 | PASS | `pss_breakdown.sh "^<rc nfview> test-play" 60 -- tools/headless.sh <rc nfview> test-play 80`：rc=0，`partial=0`，`other_nfview=0` |
| 2 分類加總和 `pss_avg` 相差 < 10% | PASS | 加總 325.6 MiB，`pss_avg=325MiB diff=0.2%` |
| 4 sttc lint | PASS | tag 的 `docs/perf/memory.md`：`0 finding(s)` |
| shellcheck | PASS | tag 的 `tools/perf/pss_breakdown.sh` 沒有警告 |
| core dump | 沒有 | 0 |

分類（MiB）：

| 類別 | PSS | Rss |
|---|---|---|
| `anon` | 107.8 | 107.8 |
| `gpu_nvidia` | 66.4 | 67.4 |
| `cdm_heap` | 50.2 | 50.2 |
| `gpu_mesa` | 35.2 | 45.3 |
| `cdm_so` | 20.5 | 20.5 |
| `heap` | 17.1 | 17.1 |
| `nfview_exe` | 16.1 | 16.1 |
| 其他 7 類 | 12.4 | 31.3 |
| 加總 | 325.6 | 355.6 |

- 量測時 `load_max=4.28`，`lowload=0`。條件 2 是同一次量測內的比較，不受負載影響。PSS 的數值只記錄。
- 前 5 大來源的順序和 `docs/perf/memory.md` 相同：`anon`、`gpu_nvidia`、`cdm_heap`、`gpu_mesa`、`cdm_so`。
- 這次的 `pss_avg` 325 MiB 仍超過 300 MiB。B3-PLAY 的 REQ-BRW-062 也一樣，見 `docs/qa/B3-PLAY.md`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/pss.log`（本機，沒有 commit）。
