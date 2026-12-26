# 測試報告：DEF-YT-PLAYLISTS-LOCKUP

- **Issue／PR：** issue #920，PR #922（head `ddf49eed`）
- **Review：** PASS（PR #922，head `ddf49eed`）
- **合併 commit：** `27a9dcd4`（`tools/issue.py merge 922`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/browse_youtube.rs  |  49 +++++++++++++++--
 src/youtube_catalog.rs | 206 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-------
2 files changed, 229 insertions(+), 26 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ddf49eed`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1864 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-922.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #922 (DEF-YT-PLAYLISTS-LOCKUP) as 27a9dcd4; pushed main` |
