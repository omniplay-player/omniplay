# 測試報告：DEF-CATALOG-SITE

- **Issue／PR：** issue #50，PR #52（head `a759499`）
- **Review：** PASS（PR #52 留言）。nit（物件格式預設 https、去掉結尾 `/` 沒有專屬測試）不處理
- **合併 commit：** `a4ca65c`（`tools/issue.py merge 52`，父 commit `5517466`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/catalog.rs |  6 +++-
 src/msl.rs     | 92 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
 2 files changed, 95 insertions(+), 3 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 52`。
3. 在主 tree 跑 PR 的一行試播（`msl::` 測試），以及 `browse --fake` 回歸。不連 Netflix。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 243 passed，1 ignored，另 1 passed，0 failed（合併前 lib 240 個） |
| 合併與 push | `tools/issue.py merge 52` | `MERGED PR #52 (DEF-CATALOG-SITE) as a4ca65c; pushed main` |
| 一行試播 | `cargo test --release --locked --lib msl::`（主 tree） | 8 passed。含 `site_parse_memberapi_object`、`site_parse_memberapi_object_without_hostname`、`site_parse_diag_without_values`、`site_parse_catalog_fields` |
| 回歸 | `NFVIEW_UI_SCRIPT="2:key=down;3:key=right;4:key=enter;6:key=escape;8:key=q" tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse` | exit 0。首頁 → 詳細頁 → 回首頁 → 結束，和 B3 相同 |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

## 交給 qa

- 用真實帳號執行 `nfview catalog home`，確認不再出現 `reactContext without authURL or memberapi`。要經 lead 的租約。
- 如果還有錯誤，訊息後面的括號是 `catalog_diag`，只有型別、長度與 key 名稱，沒有值。物件的 key 依字母順序列出（例如 `object[path,protocol]`）。
