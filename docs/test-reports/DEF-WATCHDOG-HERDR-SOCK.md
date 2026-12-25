# 測試報告：DEF-WATCHDOG-HERDR-SOCK

- **Issue／PR：** issue #755，PR #756（head `ad6cd5b4`）
- **Review：** PASS（PR #756，head `ad6cd5b4`）
- **合併 commit：** `35577f61`（`tools/issue.py merge 756`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/workflow/hooks.md                       | 9 +++++----
 tools/systemd/omniplay-watchdog-fail.service | 1 +
 tools/systemd/omniplay-watchdog.service      | 1 +
3 files changed, 7 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ad6cd5b4`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1617 passed，7 ignored，0 failed。log `docs/test-reports/.merge-PR-756.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #756 (DEF-WATCHDOG-HERDR-SOCK) as 35577f61; pushed main` |
