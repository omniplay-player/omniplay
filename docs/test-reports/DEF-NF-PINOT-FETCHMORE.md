# 測試報告：DEF-NF-PINOT-FETCHMORE

- **Issue／PR：** issue #369，PR #372（head `19332287`）
- **Review：** PASS（issue #369 lead 留言）
- **合併 commit：** `7b97578a`（`tools/issue.py merge 372`）
- **版號線：** v0.6.0（條件式任務，pm 在 `f72f749e` 加進目標任務）
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md  |  36 ++++++--
 src/catalog.rs       |  99 ++++++++++++++++++---
 src/catalog_pinot.rs | 239 +++++++++++++++++++++++++++++++++++++++++++--------
```

`FetchMoreSections` 的變數改成網頁版常數，來源是 qa 報告：29 個 `imageParamsFor*`、8 個開關與 `pageSize`。不再從搜尋請求借用。首頁第 1 次的 cursor 不送 null。回應有 `errors` 時，在 `pinot failed` 之前印 1 行 `[catalog] pinot errors: ...`，只有種類與路徑，沒有訊息全文、id 與 cursor。

## 檢查程序

1. 合併前確認 PR head 是 `19332287`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務。pm 的 `f72f749e`（21:28:45）早於合併（21:31:32）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 372`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用新執行檔執行 `browse --fake`。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數。假資料是 `tests/fixtures/browse`，腳本是 `2:key=enter;4:key=down;5:key=right;6:key=down;8:key=q`。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（TD-LOADER-STALE 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 變數和 qa 報告相同 | `cargo test` | `fetch_more_request` 是 ok |
| 1. 第 1 次的 cursor 不是 null | `cargo test` | `pinot_first_fetch_more_cursor`、`pinot_home_rows_order_billboard` 都是 ok |
| 2. `errors` 的診斷行 | `cargo test` | `errors_diag_format`、`pinot_errors_logged` 都是 ok |
| `browse --fake` | 第 6 步 | 結束碼 0。`page=home ready ms=501 rows=11 min_items=5`，`billboard service=netflix id=81005`，`quit via=Q`。log 沒有 `pinot`，`panic` 0 行 |
| 3. build、test、clippy | `tools/issue.py merge 372`（platform-merge） | 都通過。lib 883 passed，4 ignored，0 failed（前次 879）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-372.log` |
| 3. regress | 第 7 步 | `summary pass=16 diff=0`。`load_max` 是 15.79 |
| 3. PR 的 Actions | `gh pr checks 372` | `linux` pass（3m18s），`windows` pass（1m54s） |
| 4. Netflix 帳號實測 | qa | 下一次租約重做 TD-NF-HOME-PINOT 驗收 6，同一次做 NF-OBS-NEXT 第 34 項 |
| 合併與 push | 同條件 3 | `MERGED PR #372 (DEF-NF-PINOT-FETCHMORE) as 7b97578a; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31300600 bytes，改後 31317336 bytes |

## qa 實測時注意

- 仍失敗時，記下 `[catalog] pinot errors:` 那一行的 `kinds` 與 `paths`。
- review 的 N1：第 1 個區塊是「繼續觀看」時，播放後不重新取。目前的資料不會發生，實測看到時另開任務。

## 其他

- review 的 N2（測試讀 qa 報告到檔尾）：之後改 `catalog_pinot` 的任務順手修正。
- swe-188 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
