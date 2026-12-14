# 測試報告：DEF-SEARCH

- **Issue／PR：** issue #81，PR #82（head `97fda50`）
- **Review：** PASS（PR #82 留言）
- **合併 commit：** `4cfaa09`（`tools/issue.py merge 82`，父 commit `cd5f551`）
- **版號線：** v0.3.0（0.3.0 任務的缺陷，範圍凍結的例外）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md |  81 +++++++++++++---
 src/catalog.rs      | 270 +++++++++++++++++++++++++++++++++++++++++++---------
 src/catalog_gql.rs  | 195 +++++++++++++++++++++++++++++++++++++
 src/lib.rs          |   1 +
 4 files changed, 489 insertions(+), 58 deletions(-)
```

搜尋改用 GraphQL `SearchPageQueryResults` 取 id，再用 Falcor `videos` 取片名與海報。舊的 Falcor `search.byTerm` 已移除。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 82`。
3. 在主 tree 重新 build，跑搜尋相關的單元測試與 clippy。
4. 用 `browse --fake` 確認 browse 沒有受影響。不連 Netflix。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 260 passed，1 ignored，另 1 passed，0 failed（合併前 255 passed） |
| 合併與 push | `tools/issue.py merge 82` | `MERGED PR #82 (DEF-SEARCH) as 4cfaa09; pushed main` |
| 主 tree build | `cargo build --release --locked --bins` | exit 0 |
| 搜尋測試 | `cargo test --release --locked --lib search` | 5 passed（`search_graphql_*` 4 個、`search_debounce` 1 個） |
| clippy | `cargo clippy --release --all-targets` | 只有 `src/engine.rs:2853`，和合併前相同（TD-SEEK-LATENCY 修正） |
| browse 回歸 | `NFVIEW_UI_SCRIPT="2:key=q" tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse` | exit 0。`page=home ready ms=516 rows=8 min_items=20` |
| core dump | `coredumpctl list --since -3min` | 沒有項目 |

## 沒有驗證的項目

- 真實帳號的搜尋與季數（triage 方案第 4 節第 2、4 條）。lead 安排 qa 在租約內驗收，最早 17:00:11 後。platform 不連 Netflix。
- `SEARCH_QUERY_ID`（`src/catalog_gql.rs:18`）是網頁版的 persisted query 常數。網頁改版後會失效，錯誤是 `GraphQL error: PERSISTED_QUERY_NOT_FOUND`。

## 已知的行為改變（PR 內文）

- `nfview catalog search <字> <from>` 的 `from` 不是 0 時回空頁面，印 `no results`。browse 只用 0。
- `docs/catalog/api.md` 第 53 行與第 664 行仍寫搜尋走 shakti。這 2 行在 Scope 外，由 lead 決定是否另外處理。

## 交給 qa

- 真實帳號：`catalog search` 中文與特殊字元字詞，以及 3 季以上影集的 `seasons`。指令照 triage 方案第 4 節，在租約內執行。
- 執行檔用主 tree 的 `target/release/nfview`（已在 `4cfaa09` 重新 build）。
