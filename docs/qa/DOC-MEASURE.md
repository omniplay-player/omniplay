# qa 報告：DOC-MEASURE

- **Issue／PR：** issue #75，PR #76（合併 commit `77987dd`）

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **檢查對象：** tag `v0.3.0-rc.1` 的檔案（`git show v0.3.0-rc.1:<檔案>`）。rc 執行檔在 `/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`
- **日期：** 2026-12-14 23:50
- **結論：** PASS（條件 1、2、5）。條件 3、4 是內容項目，review 已 PASS。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 文件存在 | PASS | tag 有 `docs/workflow/measure.md` |
| 5 sttc lint | PASS | tag 的檔案：`0 finding(s)` |
| 2 工具與 tag 相同 | PASS | 文件提到的 `measure.sh`、`regress.sh`、`lowload.sh` 在 tag 都存在，shellcheck 沒有警告 |
| 與 main 比較 | 相同 | `git diff v0.3.0-rc.1 main -- docs/workflow/measure.md` 沒有差異 |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/docchk/`（本機，沒有 commit）。腳本是上一層的 `docchk.sh`。
