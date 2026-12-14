# qa 報告：DEF-CATALOG-SITE

- **Issue／PR：** issue #50，PR #52（合併 commit `a4ca65c`）

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** `RC-v0.3.0` 租約內（22:49:07～23:45:47），經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`。
- **日期：** 2026-12-14 22:49:12～22:52:34（nfb，0 次 license）
- **結論：** PASS。真實帳號的 `catalog` 不再出現 `reactContext without authURL or memberapi`。

| 項目 | 結果 | 證據 |
|---|---|---|
| `nfview catalog home` | PASS | 5 次都結束碼 0，`site=` 3078～3662 ms |
| 其他 `catalog` 指令 | PASS | `continue`、`details`、`seasons`、`search` 22 次都結束碼 0 |
| 錯誤訊息 | PASS | log 的 `reactContext` 錯誤 0 筆，`http_err=0` |
| 不洩漏 | PASS | `authURL` 的值、cookie 0 筆（`secret_hits=0`） |
| 瀏覽 | PASS | 2 次結束碼 0，首頁 `ready ms=1060`、`1063` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30/` 與 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30.log`（本機，沒有 commit）。租約紀錄見 `handoff/RC-v0.3.0-qa.md`。
