# qa 報告：TD-WIN-CI-IMPL

- **Issue：** #498（PR #499）
- **合併 commit：** `e6e720b9`（0.13.0）。測試報告 commit `cb6fe42d`。
- **日期：** 2026-12-23
- **方式：** 讀 `.github/workflows/build.yml` 的差異。用唯讀的 `gh pr checks`、`gh run view --log` 看 PR #499 的 CI。在 Linux 模擬迴圈的失敗。
- **判定：** PASS

## 結果

| 條件 | 結果 | 判定 |
|---|---|---|
| linux job 跑全部 Python 測試 | 新步驟「Python tool tests」跑 `tools/test_*.py` 與 `tools/hooks/test_*.py`。PR #499 的 CI（run 51350401538）：7 個檔都 OK，`Ran` 15、19、48、23、27、65、15 | PASS |
| windows job 跑 Python 測試與 `cargo test` | 同一個 run 的 windows job：`cargo test --release --locked` 有 `1041 passed`、`30 passed`，0 failed。Python 6 個檔都 OK，`test_nflease.py` 是 `OK (skipped=34)` | PASS |
| windows 排除 `test_release.py` | 迴圈中只跳過 `tools/test_release.py`，windows 的 log 沒有這個檔 | PASS |
| 測試失敗時 job 失敗 | 用同樣的 bash 迴圈與 3 個假測試檔（1 個結束碼 1）：其他檔仍然執行，最後結束碼 1，印出 `::error::tools/test_a.py failed` | PASS |
| windows job 仍不擋合併 | 檔頭寫明 windows job 不擋合併。`tools/issue.py` 不在這次的改動內 | PASS |
| 沒有 secrets、服務請求、開視窗 | 新步驟只跑 `cargo test` 與 Python 測試。`permissions` 沒有改 | PASS |

## 備註

- 使用 `bash` 迴圈，不是 PowerShell，所以每個檔的結束碼都有檢查。
- windows job 的 `cargo test` 在上傳 exe 之後執行，測試失敗時仍然留下 exe。
- PR #501（TD-WIN-TOOLFIX）的分支早於本任務，它的 CI 沒有這 2 個新步驟。2 個 PR 合併後的 main CI 在寫報告時還在跑。

## v0.13.0-rc.1

- **版本：** v0.13.0-rc.1（`e17f1cf9`）
- `release/v0.13.0` 的 `build.yml`：linux job 有 2 次 `cargo test` 與「Python tool tests」，windows job 有 `cargo test --release --locked` 與「Python tool tests」。
- main CI（run 51375040181，`e17f1cf9`，success）：
  - linux：`cargo test` 1132 passed（release 與 debug 各 1 次），Python 8 個檔都 OK。
  - windows：`cargo test` 1048 passed，Python 7 個檔都 OK，沒有 `test_release.py`。
- 判定：PASS。

## v0.13.0-rc.2

- **版本：** v0.13.0-rc.2（`0c4e0dbc`）
- rc.1 到 rc.2 之間，`tools/` 與 `.github/` 沒有變更（`git diff --stat e17f1cf9 0c4e0dbc` 沒有輸出）。
- main CI（run 51385257710，`ec48c62a`，rc.2 的 2 個修正都在內，success）：
  - linux：`cargo test` 1140＋30 passed，Python 8 個檔都 OK。
  - windows：`cargo test --release --locked` 與 Python 7 個檔都 OK。
- 判定：PASS。
