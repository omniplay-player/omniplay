# 測試報告：TD-AUTOFLOW-WATCHDOG

- **Issue／PR：** issue #745，PR #749（head `d759bc01`）
- **Review：** PASS（PR #749，head `d759bc01`）
- **合併 commit：** `acf8d3fa`（`tools/issue.py merge 749`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/workflow/hooks.md                       |  38 ++++++++
 docs/workflow/issues.md                      |   5 +-
 tools/issue.py                               |   4 +-
 tools/patrol.py                              | 231 +++++++++++++++++++++++++++++++++++++++++++++++
 tools/pr_queue.py                            |  29 ++++++
 tools/systemd/omniplay-watchdog-fail.service |   6 ++
 tools/systemd/omniplay-watchdog.service      |  11 +++
 tools/systemd/omniplay-watchdog.timer        |   9 ++
 tools/test_issue.py                          |  18 ++++
 tools/test_patrol.py                         | 128 ++++++++++++++++++++++++++
 tools/test_pr_queue.py                       |  25 ++++-
11 files changed, 499 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `d759bc01`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1596 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-749.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #749 (TD-AUTOFLOW-WATCHDOG) as acf8d3fa; pushed main` |
