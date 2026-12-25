# 測試報告：DEF-YT-ADS-SABR-CTX

- **Issue／PR：** issue #768，PR #769（head `76792bc0`）
- **Review：** PASS（PR #769，head `76792bc0`）
- **合併 commit：** `7b7bfb67`（`tools/issue.py merge 769`）
- **日期：** 2026-12-25

## 改動檔案

```
 proto/youtube/sabr.proto                   |  26 ++++++
 src/bin/omniplay/commands/yt_play.rs       |  72 +++++++++++++++-
 src/youtube_ads.rs                         |  34 +++++++-
 src/youtube_media.rs                       |  45 +++++++++-
 src/youtube_play.rs                        |  63 ++++++++++----
 src/youtube_sabr.rs                        | 219 ++++++++++++++++++++++++++++++++++++++++++++++++-
 tests/fixtures/youtube/gen_sabr_fixture.py |   2 +-
 tests/fixtures/youtube/sabr_response.ump   | Bin 25703 -> 25704 bytes
8 files changed, 436 insertions(+), 25 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `76792bc0`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1648 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-769.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=29.26`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #769 (DEF-YT-ADS-SABR-CTX) as 7b7bfb67; pushed main` |
