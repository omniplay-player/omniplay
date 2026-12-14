# qa 報告：TD-RENAME-DIRS

- **Issue／PR：** issue #132，PR #133（合併 commit `ac541f1`）
- **版本：** main `0409cea`（含 `ac541f1`）。build 到 scratchpad 的另一個 target 目錄（02:01:08）。主 tree 的 `target/release/nfview` 沒有重新 build，所以不會搬移真的目錄。不是 rc（v0.4.0）。
- **日期：** 2026-12-15 01:59～02:18
- **執行環境：** 每次都用暫時的 `HOME`。假目錄只放假檔案，沒有 `cookies.json`，所以不連 Netflix。regress 另設暫時的 `XDG_CONFIG_HOME`、`XDG_DATA_HOME`，經 `tools/lowload.sh --max 4`。
- **結論：** PASS（驗收條件 1～4）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 全新安裝 | PASS | 沒有舊目錄。沒有 `migrate` 行，沒有建立目錄。`catalog home` 結束碼 1：`Error: read $H/.config/omniplay/netflix/cookies.json (run `omniplay login netflix`)` |
| 1 只有舊目錄 | PASS | `migrate config ok`、`migrate netflix ok`、`migrate data ok`。舊路徑變成連結，指向新目錄。權限 700、600 不變，inode 相同。經舊路徑讀得到假檔案 |
| 1 快取不搬 | PASS | `.cache/nfview` 仍是目錄，檔案不變 |
| 1 第 2 次執行 | PASS | `migrate` 行 0 |
| 1 新舊都存在 | PASS | 3 行 `reason=both-exist` 警告。舊目錄不變，沒有合併 |
| 1 `rename` 失敗 | PASS | 上層目錄權限 555：`reason=rename-failed:PermissionDenied`（config、data），`reason=config-not-moved`（netflix），用舊目錄。恢復權限後再執行 1 次，3 項都 `ok` |
| 1 `--help` 與參數錯誤 | PASS | `--help`、`play`、`catalog`（缺參數）：沒有 `migrate` 行，連結 0 個 |
| 2 `nfpoc` 3 種情況 | PASS | `test-license`：都沒有時建立新的 `omniplay/cdm`。只有舊目錄時用舊的，沒有新目錄，舊目錄沒有變成連結。只有新目錄時用新的。3 次結束碼 0 |
| 3 真的目錄不變 | PASS | 開始前與結束後的 `stat -c '%n %F %Y'` 相同：`~/.config/nfplay`、`~/.local/share/nfplay` 都是 directory，時間不變。`omniplay` 的 2 個目錄不存在 |
| 4 regress | PASS | `--base <v0.3.0-rc.1 的結果>`：`summary pass=16 diff=0`，`load_max=3.35 lowload=1` |

- 條件 4 的 `cargo test` 與 clippy 依 platform 的結果（lib 283 passed，clippy exit 0）。
- regress 第 1 次是 `lowload=0`（load 5.23），不採用，重跑。
- REQ-CLI-055 (5)（經外殼執行）在 TD-ONEBIN-TOOLS 驗收，本任務不測。
- 真的目錄的第 1 次搬移由 lead 決定時機。qa 在那之前不用含 `ac541f1` 的執行檔配真的 `HOME`。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rdirs/` 與 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rdirs.log`（本機，沒有 commit）。腳本是 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rdirs.sh`。
