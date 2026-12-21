# 測試報告：TD-NF-FETCHMORE-ID

- **Issue／PR：** issue #376，PR #377（head `7760dd33`）
- **Review：** PASS（issue #376 lead 留言）
- **合併 commit：** `ec4df2e1`（`tools/issue.py merge 377`）
- **版號線：** v0.6.0（條件式任務，pm 在 `a544783d` 加進目標任務）
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md  |  2 +-
 src/catalog_pinot.rs | 34 +++++++++++++++++++++++++++-------
```

`FetchMoreSections` 的 persisted query id 改成網頁版的值，來源是 qa 的觀察。版本仍是 102（lead 決定 123）。測試讀 qa 報告時，讀到下一個 `## ` 標題為止（review 的 N2）。

## 檢查程序

1. 合併前確認 PR head 是 `7760dd33`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`a544783d`）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 377`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用新執行檔執行 `browse --fake`。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數。假資料是 `tests/fixtures/browse`，腳本是 `2:key=enter;4:key=down;5:key=right;6:key=down;8:key=q`。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-NF-PINOT-FETCHMORE 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. `persistedQuery` 是新的 id 與 102 | `cargo test` | `fetch_more_request` 是 ok |
| 2. N2 | `cargo test` | `report_section_ends_at_next_heading` 是 ok |
| `browse --fake` | 第 6 步 | 結束碼 0。`page=home ready ms=501 rows=11 min_items=5`，`quit via=Q`。log 沒有 `pinot`，`panic` 0 行 |
| 3. build、test、clippy | `tools/issue.py merge 377`（platform-merge） | 都通過。lib 884 passed，4 ignored，0 failed（前次 883）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-377.log` |
| 3. regress | 第 7 步 | `summary pass=16 diff=0`。`load_max` 是 4.21 |
| 3. PR 的 Actions | `gh pr checks 377` | `linux` pass（3m10s），`windows` pass（2m38s） |
| 4. 帳號實測 | qa | 不需要。qa 下次有 Netflix 租約時，順便確認 `pinot errors` 是 0 行 |
| 合併與 push | 同條件 3 | `MERGED PR #377 (TD-NF-FETCHMORE-ID) as ec4df2e1; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31317336 bytes，改後 31317240 bytes |

## 其他

- swe-191 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
