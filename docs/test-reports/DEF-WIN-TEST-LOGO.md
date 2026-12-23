# 測試報告：DEF-WIN-TEST-LOGO

- **Issue／PR：** issue #462，PR #478（head `5593fb6f`）
- **Review：** PASS（head `5593fb6f`）
- **合併 commit：** `ad363f8b`（`tools/issue.py merge 478`）
- **版號線：** v0.11.0（pm 在 `6ff594be` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 src/browse_details.rs | 3 ++-
 1 file changed, 2 insertions(+), 1 deletion(-)
```

只改測試 `hero_logo_box`：路徑比對從字串的 `ends_with` 改成 `std::path::Path::ends_with`。Windows 的 `\` 路徑也能比對。產品程式沒有改。

## 檢查程序

1. 合併前確認 PR head 是 `5593fb6f`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 從 origin/main 依序模擬合併 6 個 PR，`git merge-tree` 都沒有衝突。
3. pm 在 `6ff594be` 列入目標任務後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions（`linux`、`windows`）都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 478`。
6. 確認 platform-merge 的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同，再複製執行檔。
7. 用 `tools/regress.sh` 比較本次的執行檔與 #483 的結果。

只改測試，所以沒有做假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| `hero_logo_box` | 第 5 步的 `cargo test` | `browse_details::tests::hero_logo_box ... ok` |
| Windows 的測試 | `gh pr checks 478` | `windows` pass（2m4s）。`linux` pass（3m41s） |
| build、test、clippy | `tools/issue.py merge 478`（platform-merge） | 都通過。合計 passed 1118＋30＝1148，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-478.log` |
| regress | 第 7 步 | `summary pass=16 diff=0`，`lowload=1` |
| 合併與 push | 同 build | `MERGED PR #478` 為 `ad363f8b`，已 push main。作者都是 `wusung`。issue #462 已關閉 |

## 其他

- issue #462 的 `.gitattributes` 建議由 TD-GITATTRIBUTES（PR #484）處理。
- 合併時 `lowload=0`（`load_max` 34.78）。build、test、clippy 仍然通過。
- swe 與 review 的 tab 在 home，platform 沒有關。
