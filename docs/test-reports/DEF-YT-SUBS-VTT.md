# 測試報告：DEF-YT-SUBS-VTT

- **Issue／PR：** issue #977，PR #982（head `c7de2863`）
- **Review：** PASS（PR #982，head `c7de2863`）
- **合併 commit：** `28b10848`（`tools/issue.py merge 982`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_play.rs |  2 +-
 src/youtube_subs.rs | 64 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++--------
2 files changed, 57 insertions(+), 9 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c7de2863`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1957 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-982.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #982 (DEF-YT-SUBS-VTT) as 28b10848; pushed main` |
