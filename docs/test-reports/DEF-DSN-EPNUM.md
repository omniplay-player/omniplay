# 測試報告：DEF-DSN-EPNUM

- **Issue／PR：** issue #296，PR #299（head `95f43c3`）
- **Review：** PASS（issue #296 lead 留言）
- **合併 commit：** `4332a16`（`tools/issue.py merge 299`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/disney_catalog.rs                 | 125 +++++++++++++++++++++++++++++++---
 tests/fixtures/disney/README.md       |  13 ++++
 tests/fixtures/disney/season_3_0.json |  85 +++++++++++++++++++++++
 tests/fixtures/disney/season_4_3.json |  61 +++++++++++++++++
 tests/fixtures/disney/season_5_0.json |  54 +++++++++++++++
```

Disney+ 的集數依序讀 `visuals.episodeNumber`、`visuals.episodeSequenceNumber`、項目本身的 `episodeSequenceNumber`。數字字串也接受。都讀不到時，集數用項目在這一季的位置。季數用同樣的順序讀，最後用季名的第 1 個數字。

## 檢查程序

1. 合併前確認 PR head 是 `95f43c3`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 299`。UX-CARD 合併後才執行。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
4. 在合併的 log 中確認驗收 1 的單元測試。
5. 用 `tools/regress.sh` 比較新執行檔與 DEF-NEXT-START-POS 合併後的結果。UX-CARD 第 1 次的結果有 1 項 DIFF，所以不用它當基準。

platform 沒有送 Disney+ 的請求，也沒有讀登入狀態。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 299`（platform-merge） | 都通過。lib 758 passed，4 ignored，0 failed（前次 754）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-299.log` |
| 合併與 push | 同上 | `MERGED PR #299 (DEF-DSN-EPNUM) as 4332a16; pushed main` |
| 驗收 1 | `episodes_paging`、`episode_number_fields`、`episode_number_by_position`、`episode_number_position_counts_skipped` | 都是 ok |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 42.58 |
| 執行檔大小 | `ls -l` | 前次 30927504 bytes，改後 30948016 bytes，多 20512 bytes |

## 沒有驗證的項目

- 驗收 2、3（triage 第 5 節）：Disney+ 帳號實測。由 qa 在合併後做，看 log 有沒有 `episode number by position` 或 `is a string` 行。
