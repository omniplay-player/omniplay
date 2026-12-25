# 測試報告：UX-CARD-ART

- **Issue／PR：** issue #552，PR #556（head `6ab4253a`）
- **Review：** PASS（PR #556，head `6ab4253a`）
- **合併 commit：** `aeb596fe`（`tools/issue.py merge 556`）
- **日期：** 2026-12-24

## 改動檔案

```
 docs/design/UX-CARD-ART.md               |  83 ++++++++++++++++++++++++++++++++++++++++++++
 docs/design/UX-CARD-ART/disney-home.png  | Bin 0 -> 75277 bytes
 docs/design/UX-CARD-ART/netflix-home.png | Bin 0 -> 68796 bytes
 src/browse.rs                            |  85 ++++++++++++++++++++++++++++++++++++++-------
 src/browse_home.rs                       |  80 ++++++++++++++++++++++++++++++++++++++++++-
 src/browse_notify.rs                     |   2 +-
 src/browse_similar.rs                    |   2 +-
 src/catalog.rs                           |  30 ++++++++++++++++
 src/catalog_cache.rs                     |   3 +-
 src/catalog_gql.rs                       |   2 +-
 src/catalog_pinot.rs                     |  14 ++++++++
 src/disney_catalog.rs                    |   1 +
 src/netdelay.rs                          |   2 +-
 src/netflix_lang.rs                      |   2 +-
 ...
18 files changed, 386 insertions(+), 21 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `6ab4253a`） | linux SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1370 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-556.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #556 (UX-CARD-ART) as aeb596fe; pushed main` |
