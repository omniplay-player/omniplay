# 測試報告：Y-JSC-ISOLATE

- **Issue／PR：** issue #750，PR #753（head `b475d1ab`）
- **Review：** PASS（PR #753，head `b475d1ab`）
- **合併 commit：** `9733aec1`（`tools/issue.py merge 753`）
- **日期：** 2026-12-25

## 改動檔案

```
 Cargo.lock                                      |  42 +++
 Cargo.toml                                      |   3 +
 src/bin/omniplay/commands/jsc_worker.rs         |  19 +
 src/bin/omniplay/commands/mod.rs                |   5 +
 src/lib.rs                                      |   1 +
 src/platform/linux_sandbox.rs                   | 200 ++++++++++
 src/platform/mod.rs                             |   2 +
 src/youtube_jsc.rs                              | 871 +++++++++++++++++++++++++++++---------------
 src/youtube_jsc_worker.rs                       | 349 ++++++++++++++++++
 tests/fixtures/youtube/synthetic_limits_base.js |   2 +-
10 files changed, 1197 insertions(+), 297 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `b475d1ab`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1614 passed，7 ignored，0 failed。log `docs/test-reports/.merge-PR-753.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #753 (Y-JSC-ISOLATE) as 9733aec1; pushed main` |
