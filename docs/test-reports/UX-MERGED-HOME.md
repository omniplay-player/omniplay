# 測試報告：UX-MERGED-HOME

- **Issue／PR：** issue #614，PR #665（head `ee145206`）
- **Review：** PASS（PR #665，head `ee145206`）
- **合併 commit：** `2d9b193c`（`tools/issue.py merge 665`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/design/UX-MERGED-HOME.md          |  65 +++++++++++
 docs/usage.md                          |  23 +++-
 src/browse.rs                          | 306 +++++++++++++++++++++++++++++++++++++++++++++------
 src/browse_details.rs                  |   3 +-
 src/browse_feed.rs                     |   2 +-
 src/browse_home.rs                     | 313 ++++++++++++++++++++++++++++++++++++++++++++++++++++-
 src/browse_links.rs                    |   2 +-
 src/browse_nav.rs                      |   2 +-
 src/netflix_lang.rs                    |   1 +
 tests/fixtures/browse/disney-home.json |  29 +++++
 tests/fixtures/browse/gen-disney.py    |   5 +
11 files changed, 714 insertions(+), 37 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ee145206`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1436 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-665.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #665 (UX-MERGED-HOME) as 2d9b193c; pushed main` |
