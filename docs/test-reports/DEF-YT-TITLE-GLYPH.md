# 測試報告：DEF-YT-TITLE-GLYPH

- **Issue／PR：** issue #887，PR #890（head `6aee49e6`）
- **Review：** PASS（PR #890，head `6aee49e6`）
- **合併 commit：** `46135b7f`（`tools/issue.py merge 890`）
- **日期：** 2026-12-26

## 改動檔案

```
 Cargo.lock              | 102 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 Cargo.toml              |   2 ++
 assets/linux/README.txt |   1 +
 docs/usage.md           |   3 +-
 src/subs_render.rs      | 103 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
5 files changed, 208 insertions(+), 3 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `6aee49e6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1780 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-890.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #890 (DEF-YT-TITLE-GLYPH) as 46135b7f; pushed main` |
