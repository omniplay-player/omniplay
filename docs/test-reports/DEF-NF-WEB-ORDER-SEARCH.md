# 測試報告：DEF-NF-WEB-ORDER-SEARCH

- **Issue／PR：** issue #280，PR #285（head `e21816e`）
- **Review：** PASS（issue #280 lead 留言）
- **合併 commit：** `6636518`（`tools/issue.py merge 285`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md |  22 +-
 src/catalog.rs      |  64 ++++-
 src/catalog_gql.rs  | 815 +++++++++++++++++++++++++++++++++++++++++++++++-----
```

Netflix 搜尋請求的 query id 與 `variables` 改成網頁版 2026-12-17 的值。`options.session.id` 在同一個程序中只產生 1 次。搜尋結果的 Episode、Season、Supplemental 用 Falcor 的種類判斷，只留下電影與影集。

## 檢查程序

1. 合併前確認 PR head 是 `e21816e`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 285`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 在合併的 log 中確認 PR #285 驗收 1 到 3 的單元測試。
5. 用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。前次執行檔（DEF-PLAY-END-MOVIE 合併後）與新執行檔跑同一個腳本，比較 log。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果。

platform 沒有送 Netflix 的請求，也沒有讀登入狀態。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 285`（platform-merge） | 都通過。lib 725 passed，4 ignored，0 failed（前次 720）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-285.log` |
| 合併與 push | 同上 | `MERGED PR #285 (DEF-NF-WEB-ORDER-SEARCH) as 6636518; pushed main` |
| 驗收 1：本文和網頁版相同 | `catalog_gql::tests::body_matches_web_ui` | ok |
| 驗收 2：其他種類 | `catalog::tests::search_graphql_other_video_kinds`、`catalog_gql::tests::parse_keeps_video_kinds_in_order`、`keep_titles_by_falcor_kind` | 都是 ok |
| 驗收 3：`session.id` | `catalog_gql::tests::session_id_same_for_all_searches` | ok |
| 其他搜尋測試 | `search_graphql_*` 的其他 4 個、`errors_are_short_and_clean`、`uuid_v4_format` | 都是 ok |
| fake 搜尋頁 | `2:key=enter;4:key=slash;…;8:key=escape;9:key=q` | `page=search open`，`quit via=Q`，結束碼 0。前次與新執行檔的 log 正規化後相同。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 13.71 |
| 執行檔大小 | `ls -l` | 前次 30784960 bytes，改後 30775320 bytes，少 9640 bytes |

- fake 搜尋頁的腳本只開啟搜尋頁。腳本的 `key=` 不會輸入文字，所以沒有送出搜尋。`--fake` 的搜尋流程這次沒有改動。

## 沒有驗證的項目

- 驗收 5（真實帳號搜尋「愛情」與「love」，和網頁版比較前 5 筆）：由 qa 執行，只開搜尋，不播放。
