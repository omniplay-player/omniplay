# 測試報告：UX-DETAIL-DSN

- **Issue／PR：** issue #686，PR #697（head `a741e089`）
- **Review：** PASS（PR #697，head `a741e089`）
- **合併 commit：** `fb24451b`（`tools/issue.py merge 697`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/design/UX-DETAIL-DSN.md             |  49 +++++++++++
 src/browse.rs                            |  11 +++
 src/browse_details.rs                    | 236 ++++++++++++++++++++++++++++++++++++++++-----------
 src/catalog.rs                           |  11 +++
 src/disney_catalog.rs                    | 178 ++++++++++++++++++++++++++++++++++++--
 src/trailer.rs                           |   7 +-
 tests/fixtures/browse/disney-titles.json |  84 +++++++++++++++++-
 tests/fixtures/browse/gen-disney.py      |  19 +++++
8 files changed, 532 insertions(+), 63 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a741e089`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1608 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-697.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #697 (UX-DETAIL-DSN) as fb24451b; pushed main` |
