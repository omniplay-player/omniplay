# 測試報告：TD-DSN-LOGIN-INPUT

- **Issue／PR：** issue #248，PR #251（head `7d44fe2`）
- **Review：** PASS（issue #248 lead 留言）
- **合併 commit：** `22e7aac`（`tools/issue.py merge 251`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/disney_auth.rs | 77 +++++++++++++++++++++++++++++++++++++++++++++++-------
```

## 檢查程序

1. 合併前確認 PR head 是 `7d44fe2`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 86 s），再執行 `tools/issue.py merge 251`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-WINDRAG、TD-NF-FINISH-WAIT 合併後）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 251`（platform-merge） | 都通過。lib 653 passed，4 ignored，0 failed。`omniplay` 執行檔 20 passed。log `docs/test-reports/.merge-PR-251.log` |
| 新測試 | 同上 | `disney_auth::tests::clean_refresh_token_quotes_and_chars ... ok` |
| 合併與 push | 同上 | `MERGED PR #251 (TD-DSN-LOGIN-INPUT) as 22e7aac; pushed main` |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 23.39 |
| 執行檔大小 | `ls -l` | 前次 30574856 bytes，改後 30580728 bytes，多 5872 bytes |

- 拒絕的輸入不送請求，由新測試以假的 `Http` 檢查（`http.seen` 是空的）。platform 不送 Disney+ 的請求，不跑 `--fake` 實測。

## 沒有驗證的項目

- 真的 refresh token 的字元集：PR #251 寫明是推定，沒有用真的 token 驗證。服務的 token 有其他字元時，要放寬 `token_char`。由 qa 用真實帳號實測。
