# 測試報告：TD-WIN-SWITCH-AUDIO

- **Issue／PR：** issue #732，PR #875（head `aa684fdc`）
- **Review：** PASS（PR #875，head `aa684fdc`）
- **合併 commit：** `727fb384`（`tools/issue.py merge 875`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/platform/windows/mfbrowse.rs |  27 ++++------
 src/platform/windows/mfmedia.rs  | 159 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 src/platform/windows/mfplay.rs   |  75 ++++++++++++++++++++--------
3 files changed, 223 insertions(+), 38 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `aa684fdc`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1762 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-875.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #875 (TD-WIN-SWITCH-AUDIO) as 727fb384; pushed main` |
