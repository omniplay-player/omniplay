# qa 報告：TD-REGRESS

- **Issue：** issue #69（合併 `ccd1b3b`）
- **版本：** main 的 `tools/regress.sh`。main 執行檔的 `commit=v0.2.0-rc.1-205-g90b788f`
- **日期：** 2026-12-14
- **執行環境：** 主 tree。3 個指令都經主 tree 的 `headless.sh`，聲音送到 `nfnull`。load average 16～33。
- **結論：** PASS（驗收條件 1～4）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 結果檔 | PASS | r1（main）有 `bin`、`commit`、`load_start=33.15`、`load_end=25.61` 與 16 個比較欄位 |
| 2 比較與結束碼 | PASS | 每項印 PASS 或 DIFF，最後 1 行 `summary`。容許誤差寫在腳本開頭的註解 |
| 3 rc 與 main 比較 | PASS | `--bin ~/.local/bin/nfview-rc --base r1`：`summary pass=16 diff=0`，結束碼 0。rc 的 `commit=unknown`（執行檔不在 repo 內） |
| 3 改壞基準檔 | PASS | 基準檔改成 `play.nonmono=1`：`DIFF play.nonmono base=1 now=0 rule=exact`，`summary pass=15 diff=1`，結束碼 1 |
| 4 無頭執行 | PASS | 腳本只用主 tree 的 `headless.sh` |
| shellcheck | PASS | 沒有警告 |
| core dump | 沒有 | `coredumpctl list --since -10min`：0 筆 |

- 3 次的 `play.p95_err_ms` 是 4.1、1.6、2.0 ms，`play.dropped_pct` 都是 0.00。
- 第 2 次 qa 用 rc 執行檔，不是 main 連跑。platform 已做 main 連跑 2 次（`summary pass=16 diff=0`）。rc 與 main 比較也全部 PASS，所以 rc 可以用 main 的結果當基準。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/regq/`（本機，沒有 commit）。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。
- **日期：** 2026-12-14 23:10～23:12
- **結論：** PASS。

| 項目 | 結果 | 證據 |
|---|---|---|
| 3 rc 與基準比較 | PASS | `tools/regress.sh --bin <rc 的 nfview> --base <main 的結果>`：`summary pass=16 diff=0`，結束碼 0 |
| shellcheck | PASS | tag 的 `tools/regress.sh` 沒有警告，和 main 相同 |
| core dump | 沒有 | 0 |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/docchk/`（本機，沒有 commit）。腳本是上一層的 `docchk.sh`。
