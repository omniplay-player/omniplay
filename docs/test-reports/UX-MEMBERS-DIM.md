# 測試報告：UX-MEMBERS-DIM

- **Issue／PR：** issue #1081，PR #1087（head `003677dd`）
- **Review：** PASS（PR #1087，head `003677dd`）
- **合併 commit：** `0dd00f3c`（`tools/issue.py merge 1087`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/design/UX-MEMBERS-DIM.md                      |  77 ++++++++++++++
 docs/design/UX-MEMBERS-DIM/channel.png             | Bin 0 -> 372432 bytes
 docs/design/UX-MEMBERS-DIM/home-notice.png         | Bin 0 -> 383393 bytes
 docs/design/UX-MEMBERS-DIM/search.png              | Bin 0 -> 310021 bytes
 docs/design/UX-MEMBERS-DIM/settings.png            | Bin 0 -> 87716 bytes
 docs/design/UX-MEMBERS-DIM/watch-notice.png        | Bin 0 -> 487109 bytes
 docs/usage.md                                      |   7 +-
 src/browse.rs                                      |  64 +++++++++++-
 src/browse_settings.rs                             | 230 ++++++++++++++++++++++++++++++++++-------
 src/browse_youtube.rs                              | 140 +++++++++++++++++++++----
 src/browse_youtube_watch.rs                        |  21 ++--
 src/theme.rs                                       |   6 ++
 tests/fixtures/browse/gen-youtube.py               |  14 ++-
 tests/fixtures/browse/youtube-channel-videos0.json |   9 ++
 ...
17 files changed, 530 insertions(+), 71 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `003677dd`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2208 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1087.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1087 (UX-MEMBERS-DIM) as 0dd00f3c; pushed main` |
