# 測試報告：UX-EXPIRED-ROW-TOP

- **Issue／PR：** issue #1067，PR #1080（head `e884c288`）
- **Review：** PASS（PR #1080，head `e884c288`）
- **合併 commit：** `e24b7375`（`tools/issue.py merge 1080`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/design/UX-EXPIRED-ROW-TOP.md                |  73 ++++++++++++++++
 docs/design/UX-EXPIRED-ROW-TOP/k-disney.png      | Bin 0 -> 762266 bytes
 docs/design/UX-EXPIRED-ROW-TOP/k-focus.png       | Bin 0 -> 762468 bytes
 docs/design/UX-EXPIRED-ROW-TOP/l-both.png        | Bin 0 -> 111641 bytes
 docs/design/UX-EXPIRED-ROW-TOP/m-after-start.png | Bin 0 -> 763271 bytes
 docs/design/UX-EXPIRED-ROW-TOP/n-split.png       | Bin 0 -> 555661 bytes
 src/browse.rs                                    |  12 ++-
 src/browse_home.rs                               | 194 ++++++++++++++++++++++++++++++++++++++++++-
8 files changed, 274 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `e884c288`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2183 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1080.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1080 (UX-EXPIRED-ROW-TOP) as e24b7375; pushed main` |
