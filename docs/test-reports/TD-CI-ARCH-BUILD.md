# 測試報告：TD-CI-ARCH-BUILD

- **Issue／PR：** issue #633，PR #637（head `60f70b07`）
- **Review：** PASS（PR #637）
- **合併 commit：** `e5d672b3`（`tools/issue.py merge 637`，由 platform 合併）
- **日期：** 2026-12-24

## 改動檔案

```
 .github/workflows/build.yml | 34 +++++++++++++++++++++++++++++++++-
 docs/usage.md               |  1 +
```

## 結果

| 項目 | 結果 |
|---|---|
| build、test、clippy | 都通過。lib 1355 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-637.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| `load_max` | 158.84。`lowload=0`，依決定 79 採用 |

## 備註

- `browse_relogin::tests::watch_skips_own_write` 偶爾失敗，已登錄為 DEF-TEST-RELOGIN-WATCH。
