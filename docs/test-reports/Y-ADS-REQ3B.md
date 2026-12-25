# 測試報告：Y-ADS-REQ3B

- **Issue／PR：** issue #884，PR #886（head `2289c56a`）
- **Review：** PASS（PR #886，head `2289c56a`）
- **合併 commit：** `68f3c018`（`tools/issue.py merge 886`）
- **日期：** 2026-12-26

## 改動檔案

```
 proto/youtube/sabr.proto |  33 ++++++++++++++++
 src/userenv.rs           |   3 ++
 src/youtube_media.rs     | 142 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 src/youtube_open.rs      |   3 +-
 src/youtube_play.rs      |   8 ++++
 src/youtube_sabr.rs      | 131 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
6 files changed, 314 insertions(+), 6 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `2289c56a`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1774 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-886.log` |
| regress | regress 有 2 項差異：`play.dropped_pct` 0.56→2.09，`play.p95_err_ms` 5.4→16.9。`load_max=44.94`，新舊兩次的負載不同。lead 判定是負載雜訊：#886 只改 `sabr.proto`、`userenv.rs` 與 `youtube_*`，Sintel 的 test-play 不經過這些路徑（決定 79） |
| 合併與 push | `MERGED PR #886 (Y-ADS-REQ3B) as 68f3c018; pushed main` |
