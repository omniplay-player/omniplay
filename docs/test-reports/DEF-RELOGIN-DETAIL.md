# 測試報告：DEF-RELOGIN-DETAIL

- **Issue／PR：** issue #502，PR #505（head `ea5a6431`）
- **Review：** 第 2 輪 PASS（head `ea5a6431`）
- **合併 commit：** `e4da5553`（`tools/issue.py merge 505`）
- **版號線：** v0.13.0（pm 在 `67525675` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 docs/design/DEF-RELOGIN-DETAIL.md |  62 +++++++
 docs/usage.md                     |   9 +
 src/browse.rs                     | 363 +++++++++++++++++++++++++++++++++++++-
 3 files changed, 431 insertions(+), 3 deletions(-)
```

- 詳細頁的 `details`、`seasons`、`episodes` 與搜尋回 `NotLoggedIn` 時，開重新登入畫面。畫面不顯示「載入失敗」與原始錯誤。
- 卡片展開的背景讀取回 `NotLoggedIn` 時不開畫面。點卡片開詳細頁時才開。
- 取消後回到開詳細頁之前的畫面。檢查成功後重讀詳細頁，或重搜該服務。
- 其他錯誤照舊顯示「載入失敗」與「重試 (F5)」。

## 檢查程序

1. 合併前確認 PR head 是 `ea5a6431`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #506 都沒有衝突。
3. pm 在 `67525675` 列入目標任務後才合併。沒有用 `--force`。lead 要求 PR #506 先合併，所以本 PR 排在它之後。
4. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 505`。
6. 在合併 log 找本任務的測試。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 PR #506 的 regress。
8. 用 `browse --fake` 比對前一版（`ccebc4ae`）與新版。2 個情境：Netflix 登入失效（`NFVIEW_FAKE_AUTH_EXPIRED=netflix`）、點卡片開詳細頁再按 `Esc`。

`browse --fake` 的登入失效注入讓首頁也失效。視窗中無法做出「首頁正常、詳細頁失效」。新的觸發點由單元測試驗證。假資料比對只確認現有畫面沒有改變。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 505`（platform-merge） | 都通過。合計 passed 1132＋30＝1162，failed 0（前次 1155，多 7 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-505.log` |
| 本任務的測試 | 第 6 步 | `relogin_on_details_and_seasons`、`relogin_on_details_cancel_goes_back`、`relogin_on_search`、`relogin_on_search_both_services`、`card_details_not_logged_in_no_screen`、`details_other_error_keeps_retry`、`relogin_ok_clears_failed_card_meta` 都是 `ok` |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| 假資料：登入失效 | 第 8 步 | Netflix 區顯示 `expired`，沒有快取。2 張截圖和前一版相同（`cmp` 相同） |
| 假資料：詳細頁 | 第 8 步 | 2 版都是 `page=details open`、`ready`，按 `Esc` 回首頁。2 張截圖和前一版相同 |
| PR 的 Actions | `gh pr checks 505` | `linux` pass（7m13s），`windows` pass（4m24s） |
| 合併與 push | 同 build | `MERGED PR #505` 為 `e4da5553`，已 push main。作者都是 `wusung`。issue #502 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 33.47）。build、test、clippy 仍然通過。
- 視窗中的詳細頁登入失效要改 `browse --fake` 的注入方式。PR 已寫明不在 Scope，需要時由 lead 另開。
- 已刪除 worktree `../wt/DEF-RELOGIN-DETAIL-design-240/`，分支保留。
