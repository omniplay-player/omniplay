# 測試報告：DEF-UA-PER-OS

- **Issue／PR：** issue #1052，PR #1061（head `4d9b4c21`）
- **Review：** PASS（PR #1061，head `4d9b4c21`）
- **合併 commit：** `75a7d872`（`tools/issue.py merge 1061`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/appletv_auth.rs                 | 34 ++++++++-------------
 src/bin/omniplay/commands/browse.rs |  4 +++
 src/disney_auth.rs                  | 93 ++++++++++++++++++++++++++++++++++++++++++++++++++-------
 src/disney_catalog.rs               |  1 +
 src/disney_play.rs                  |  2 ++
 src/lib.rs                          |  1 +
 src/web_ua.rs                       | 88 +++++++++++++++++++++++++++++++++++++++++++++++++++++
7 files changed, 190 insertions(+), 33 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `4d9b4c21`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2161 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1061.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1061 (DEF-UA-PER-OS) as 75a7d872; pushed main` |
