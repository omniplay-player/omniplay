# qa 報告：TD-ISSUE-VIEW-BODY

- **Issue：** #486（在 PR #501 一起修改，TD-WIN-TOOLFIX）
- **合併 commit：** `a65fdac1`（0.13.0）
- **日期：** 2026-12-23
- **方式：** Linux。輸出導向檔案，對真的 issue 執行唯讀的 `tools/issue.py view`，比較合併前 `2249e88e` 與合併後 `a65fdac1`。
- **判定：** PASS

## 結果

| 條件 | 合併前 | 合併後 | 判定 |
|---|---|---|---|
| `view 486 > 檔案` 有 issue 內文 | 沒有。Linux 上也重現（#486 寫「未確認」的部分） | 有，開頭是 `title`、`state`、`author`、`labels`、`number`，接著是內文 | PASS |
| 全部留言 | 有留言，沒有標頭 | 3 個留言，每個前面有 `comment:` 與作者、時間。`gh` 的留言數也是 3 | PASS |
| 另 1 個 issue（#474） | — | 3 個留言，和 `gh` 的數量相同 | PASS |
| 測試 | — | `test_issue.py` 21 個 OK。新的 3 個 `view` 測試在合併前的程式失敗 | PASS |
| 家目錄路徑檢查 | — | `view` 只讀，不送出內容。`comment`、`pr` 的檢查沒有改 | PASS |

## v0.13.0-rc.1

- **版本：** v0.13.0-rc.1（`e17f1cf9`）
- 在 `release/v0.13.0` 的暫時 worktree 執行 `tools/issue.py view 486`，導向檔案：有標頭與內文，留言 7 個（之後新增了留言）。
- 判定：PASS。

## v0.13.0-rc.2

- **版本：** v0.13.0-rc.2（`0c4e0dbc`）
- 在 `release/v0.13.0` 的暫時 worktree 執行 `tools/issue.py view 486`，導向檔案：70 行，有標頭（`title`、`state`、`number`）、內文與 7 個留言。
- 判定：PASS。
