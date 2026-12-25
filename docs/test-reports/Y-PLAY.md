# 測試報告：Y-PLAY

- **Issue／PR：** issue #702，PR #708（head `57d2bdb6`）
- **Review：** PASS（PR #708，head `57d2bdb6`）
- **合併 commit：** `c0922a8b`（`tools/issue.py merge 708`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/usage.md                                 |   44 ++
 src/bin/omniplay-ytbg/main.rs                 |   98 +++-
 src/bin/omniplay/commands/mod.rs              |    4 +-
 src/bin/omniplay/commands/yt_play.rs          |  100 ++++
 src/lib.rs                                    |    1 +
 src/youtube_bg.rs                             |  298 +++++++++---
 src/youtube_play.rs                           | 1158 +++++++++++++++++++++++++++++++++++++++++++++
 tests/fixtures/youtube/bgproto_fake_helper.sh |    9 +
 tests/fixtures/youtube/bgproto_ok.json        |    2 +-
9 files changed, 1627 insertions(+), 87 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `57d2bdb6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1496 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-708.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #708 (Y-PLAY) as c0922a8b; pushed main` |
