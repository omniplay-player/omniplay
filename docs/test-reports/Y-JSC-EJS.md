# 測試報告：Y-JSC-EJS

- **Issue／PR：** issue #722，PR #724（head `3a6d2691`）
- **Review：** PASS（PR #724，head `3a6d2691`）
- **合併 commit：** `ad4902b4`（`tools/issue.py merge 724`）
- **日期：** 2026-12-25

## 改動檔案

```
 Cargo.toml                                      |    3 +
 src/youtube_jsc.rs                              | 1256 +++++++++++++++----------------------------
 src/youtube_play.rs                             |   15 +-
 tests/fixtures/youtube/synthetic_a_base.js      |   34 +-
 tests/fixtures/youtube/synthetic_b_base.js      |   16 -
 tests/fixtures/youtube/synthetic_limits_base.js |   25 +-
 vendor/yt-dlp-ejs/LICENSE                       |   24 +
 vendor/yt-dlp-ejs/README.md                     |   17 +
 vendor/yt-dlp-ejs/VERSION                       |    1 +
 vendor/yt-dlp-ejs/yt.solver.core.min.js         |   78 +++
 vendor/yt-dlp-ejs/yt.solver.lib.min.js          |   59 ++
11 files changed, 664 insertions(+), 864 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `3a6d2691`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1589 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-724.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #724 (Y-JSC-EJS) as ad4902b4; pushed main` |
