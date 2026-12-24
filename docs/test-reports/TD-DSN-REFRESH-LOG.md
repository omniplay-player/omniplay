# 測試報告：TD-DSN-REFRESH-LOG

- **Issue／PR：** issue #568，PR #570（分支 `TD-DSN-REFRESH-LOG`，head `9b9bf7ba`）
- **Review：** PASS（head `9b9bf7ba`）
- **合併 commit：** `cfe3d298`（`tools/issue.py merge 570`）
- **版號線：** v0.19.0 的修正（決定 182）。合併到 main 後 pick 到 `release/v0.19.0`（`a4c51ba6`）
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/disney_auth.rs | 172 ++++++++++++++++++++++++++++++++++++++++++++++++-----
 1 file changed, 157 insertions(+), 15 deletions(-)
```

- Disney+ 自動換新登入失敗時，印 1 行 `[disney] refresh failed: http=<狀態碼> code=<錯誤碼> kind=<種類>`。成功時不印。
- 新的測試模組 `refresh_log_tests` 不限平台，Windows 也執行。

## 檢查程序

1. 合併前確認 PR head 是 `9b9bf7ba`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 目標任務行有 TD-DSN-REFRESH-LOG，`tools/issue.py merge` 依分支名稱字首放行。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 570`。
5. 在合併 log 找本任務的測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-NAV-GENRE-R2 的 regress。
7. v0.19.0-rc.1 出版後，用 `tools/release.py pick 0.19.0 cfe3d298` 揀到 `release/v0.19.0`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 570`（platform-merge） | 都通過。lib passed 1280，bin passed 30，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-570.log` |
| 本任務的測試 | 第 5 步 | `refresh_log_tests` 的 4 個測試都是 `ok`（`network_failure`、`refused_by_the_service`、`response_not_understood`、`success_logs_nothing`） |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| pick | 第 7 步 | `picked cfe3d298 -> a4c51ba6`。release 分支的 build 與 test 在出下一個 rc 時執行 |
| PR 的 Actions | `gh pr checks 570` | `linux` pass（7m11s），`windows` pass（5m54s） |
| 合併與 push | 同 build | `MERGED PR #570` 為 `cfe3d298`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 70.37）。build、test、clippy 仍然通過。
- 假資料不經 Disney+ 的登入換新，沒有執行 `browse --fake` 比對。Disney+ 實測要租約，由 qa 執行。
- home 的任務，主 tree 這邊沒有 worktree。
