# 測試報告：DEF-HOME-UPDATEPAGE

- **Issue／PR：** issue #543，PR #544（head `0c65b02f`）
- **Review：** PASS（head `0c65b02f`）
- **合併 commit：** `5ffbeac2`（`tools/issue.py merge 544`）
- **版號線：** v0.19.0（pm 在 `7bad312e` 列入目標任務）。只合併到 main，不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs        | 10 ++++++--
 src/catalog.rs       | 66 +++++++++++++++++++++++++++++++++++++++++++++-------
 src/catalog_pinot.rs | 11 +++++++++
 3 files changed, 77 insertions(+), 10 deletions(-)
```

- `UpdatePage` 失敗時，log 行多 `kind=<種類>`：`network`、`http:<碼>`、`parse:<欄位>`、`graphql:<代碼>`、`videos`。
- 只取代碼，不取回應的訊息、路徑與值。仍然 1 行，不重試，畫面不動。

## 檢查程序

1. 合併前確認 PR head 是 `0c65b02f`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.19.0 目標任務中（`7bad312e`）。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 544`。
5. 在合併 log 找本任務的 3 個測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-DETAIL-LINKS 的 regress。
7. 用 `browse --fake` 比對前一版（`df4bcee1`）與新版。假資料的 `config.json` 加 `fail` op `update`。從主打區播放，8 秒後按 `Esc`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 544`（platform-merge） | 都通過。合計 passed 1200＋31＝1231，failed 0（前次 1230，多 1 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-544.log` |
| 本任務的測試 | 第 5 步 | `update_page_error_kinds`、`update_page_error_videos`、`page_update_error` 都是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：失敗的 log | 第 7 步 | 前一版 `page update event=exit-player result=error`。新版 `page update event=exit-player result=error kind=network`。2 版都只有 1 行 |
| PR 的 Actions | `gh pr checks 544` | `linux` pass（7m59s），`windows` pass（4m59s） |
| 合併與 push | 同 build | `MERGED PR #544` 為 `5ffbeac2`，已 push main。作者都是 `wusung`。issue #543 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 9.13）。
- 本任務只加診斷 log。Netflix 的實際失敗種類由 qa 用 main 的執行檔再播 1 次取得。
- 假資料改 `config.json` 時用暫存的複本，`tests/fixtures/browse/` 沒有改。
- 已刪除 worktree `../wt/DEF-HOME-UPDATEPAGE-swe-253/`，分支保留。
