# 測試報告：Y-UI-WATCH

- **Issue／PR：** issue #721，PR #723（head `a08de89a`）
- **Review：** PASS（PR #723，head `a08de89a`）
- **合併 commit：** `c75411cd`（`tools/issue.py merge 723`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/design/Y-UI-WATCH.md                        |  153 +++++
 src/browse.rs                                    |   25 +
 src/browse_youtube.rs                            |  158 +++++-
 src/browse_youtube_watch.rs                      | 1294 ++++++++++++++++++++++++++++++++++++++++++
 src/lib.rs                                       |    1 +
 src/theme.rs                                     |   36 ++
 tests/fixtures/browse/gen-youtube.py             |   47 ++
 tests/fixtures/browse/youtube-comments-c1.json   |   49 ++
 tests/fixtures/browse/youtube-comments-c2.json   |   31 +
 tests/fixtures/browse/youtube-comments-c3.json   |   26 +
 tests/fixtures/browse/youtube-watch-default.json |   77 +++
 tests/fixtures/browse/youtube-watch-vid-001.json |  112 ++++
 tests/fixtures/browse/youtube-watch-vid-002.json |   60 ++
13 files changed, 2060 insertions(+), 9 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a08de89a`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1588 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-723.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #723 (Y-UI-WATCH) as c75411cd; pushed main` |
