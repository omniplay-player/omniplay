# 測試報告：TD-NF-HOME-PINOT

- **Issue／PR：** issue #350，PR #351（head `26d31052`）
- **Review：** 第 2 次 PASS（issue #350 lead 留言）
- **合併 commit：** `4c267925`（`tools/issue.py merge 351 --force`）
- **版號線：** 條件式任務。不在 0.6.0 的目標任務，lead 同意用 `--force` 合併。pm 會把它加進 0.6.0 的目標任務
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                  | 125 +++++-
 src/browse_home.rs                   |   1 +
 src/catalog.rs                       | 712 +++++++++++++++++++++++++++++++++--
 src/catalog_gql.rs                   |   1 +
 src/catalog_pinot.rs                 | 451 ++++++++++++++++++++++
 src/lib.rs                           |   1 +
 src/msl.rs                           |  16 +-
 tests/fixtures/pinot/browse.html     |   5 +
 tests/fixtures/pinot/fetch-more.json | 109 ++++++
```

Netflix 首頁改用網頁版的 GraphQL Pinot 頁面取排。Pinot 失敗時改用 `loco`，log 印 1 行 `[catalog] pinot failed: <種類>; using loco`。設計見 `docs/catalog/api.md` 2.1 節。快取與回應的結構是推測，要等 qa 的觀察 O6 確認。

## 檢查程序

1. 合併前確認 PR head 是 `26d31052`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再執行 `tools/issue.py merge 351 --force`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行一行試播。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。腳本是 `2:key=enter;4:key=down;5:key=right;6:key=down;8:key=q`。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-SMOOTH-SCROLL 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 排、順序、片名 id、主打區 | `cargo test` | `pinot_home_rows_order_billboard`、`embedded_cache_sections`、`fetch_more_answer_sections` 都是 ok |
| 2. `FetchMoreSections` 與改用 `loco` | `cargo test` | `pinot_failures_use_loco`、`pinot_fetch_more_limit`、`pinot_fetch_more_cursor_stuck` 都是 ok |
| 3. 整排分頁與 `StaleRow` | `cargo test` | `pinot_row_paging_cursor`、`pinot_continue_watching_after_play` 都是 ok |
| 4. `browse --fake` 的流程不變 | 第 5 步 | 結束碼 0。`switched #1`，`page=home ready ms=501 rows=10 min_items=5`，`billboard service=netflix id=81005`，焦點照腳本移動，`quit via=Q`。log 沒有 `pinot`（`--fake` 不經過 `Catalog`），`panic` 0 行 |
| 5. build、test、clippy | `tools/issue.py merge 351 --force`（platform-merge） | 都通過。lib 838 passed，4 ignored，0 failed（前次 824）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-351.log` |
| 5. regress | 第 6 步 | `summary pass=16 diff=0`。`load_max` 是 16.35 |
| 5. PR 的 Actions | `gh pr checks 351` | `linux` pass（2m59s），`windows` pass（1m36s） |
| 6. Netflix 帳號實測 | qa | 合併後由 qa 用租約做 |
| 合併與 push | 同條件 5 | `MERGED PR #351 (TD-NF-HOME-PINOT) as 4c267925; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31184264 bytes，改後 31228040 bytes |

PR 內文的 835 個是第 1 個 commit `393db197` 的數字。第 2 次 review 的修正 `26d31052` 加了測試，所以是 838 個。

## qa 實測時注意

照 PR #351 的「[不確定] 與待確認」：

- log 是否出現 `pinot failed`。出現時記下種類。
- 「我的清單」頁是否有片子。
- `catalog home 10 1` 印出的「繼續觀看」、排名排、我的清單的 `context`。

## 其他

- swe-178 的 worktree 已刪除（分支保留）。它的 scratchpad 有 `target/`（約 1.6 GB），platform 已刪除。
