# 測試報告：TD-GITATTRIBUTES

- **Issue／PR：** issue #480，PR #484（head `a19d611a`）
- **Review：** PASS（head `a19d611a`）
- **合併 commit：** `304e34b6`（`tools/issue.py merge 484`）
- **版號線：** v0.11.0（pm 在 `6ff594be` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 .gitattributes | 4 ++++
 1 file changed, 4 insertions(+)
```

內容：

```
* text=auto eol=lf
*.png binary
*.jpg binary
*.ump binary
```

## 檢查程序

1. 合併前確認 PR head 是 `a19d611a`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 依交接單的順序，最後合併本 PR。6 個 PR 的模擬合併都沒有衝突。
3. pm 在 `6ff594be` 列入目標任務後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions（`linux`、`windows`）都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 484`。
6. 合併後在主 tree 執行 `git ls-files --eol`，統計 index 的換行種類。
7. 合併後執行 `git status --short`，確認沒有檔案因為換行規則變成已修改。
8. 依交接單，主 tree 沒有重新正規化檔案。

改動只有 `.gitattributes`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| index 的換行 | 第 6 步 | `i/lf` 1112 個，`i/-text` 25 個，`i/crlf` 0 個 |
| 主 tree 狀態 | 第 7 步 | 已修改的檔只有 `handoff/closed-agents.md`，和合併前相同（其他角色的檔案） |
| build、test、clippy | `tools/issue.py merge 484`（platform-merge） | 都通過。合計 passed 1118＋30＝1148，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-484.log` |
| PR 的 Actions | `gh pr checks 484` | `linux` pass（3m59s），`windows` pass（7m53s） |
| 合併與 push | 同 build | `MERGED PR #484` 為 `304e34b6`，已 push main。作者都是 `wusung`。issue #480 已關閉 |

## 其他

- 已經用 CRLF checkout 的舊 working tree 不會自動改成 LF，要重新 checkout 或重新 clone（PR 說明）。
- 合併時 `lowload=0`（`load_max` 35.43）。build、test、clippy 仍然通過。
- swe 與 review 的 tab 在 home，platform 沒有關。
