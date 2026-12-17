# 測試報告：TD-SCRUB-USERNAME

- **Issue／PR：** issue #311，PR #314（head `902125d`）
- **Review：** PASS（issue #311 lead 留言）
- **合併 commit：** `c28b2ce`（`tools/issue.py merge 314`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動

- 腳本與 hook 不寫死主 tree 的路徑。主 tree 從 `git rev-parse --git-common-dir` 算出。`tools/lowload.sh` 的鎖檔預設是 `$HOME/.cache/nfperf.lock`。
- `.claude/settings.json` 的 `display_guard` hook 執行主 tree 的 `tools/hooks/display_guard.py`。找不到主 tree 時放行，在 stderr 印 1 行。
- `tools/hooks/__pycache__/` 移出 git，`.gitignore` 加 `__pycache__/`。
- 文件與紀錄中的本機使用者名稱、真實姓名、gmail 改成 `~/`、`-home-user-`、`wusung`、`wusung@users.noreply.github.com`。`src/` 沒有改。

## 主 tree 沒 commit 的 handoff 檔（決定 116 補充 4）

主 tree 有 21 個 `handoff/` 檔改了還沒 commit，其中 19 個 PR #314 也有改。照 lead 決定 116 補充 4 處理：

1. 通知 pm、sa、qa、triage、coordinator、lead 暫停寫 `handoff/`。
2. 把 `git diff` 存成 patch，21 個檔另存 tar。
3. `git restore` 這 21 個檔，再執行 `tools/issue.py merge 314`。
4. `git apply --3way --check` 原本的 patch：20 個檔沒有衝突，`handoff/closed-agents.md` 有衝突。原因：patch 的前後文行有路徑，PR #314 已改了這些行。
5. 先對 patch 套用相同的替換，再套用。`git apply --check` 沒有錯誤，21 個檔都套用。
6. 替換後還有 1 行有使用者名稱：`ls -l` 輸出的擁有者與群組欄位（`handoff/` 的 1 個檔）。改成 `user user`。
7. 檢查：把 tar 中的原檔套用同樣的替換，和主 tree 的 21 個檔比較 sha1，0 個不同。
8. commit `handoff: commit pending Reply sections (scrubbed)`：21 個檔，2376 行新增，8 行刪除（和原本的 `git diff --stat` 相同）。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 合併前 | PR head、`git merge-tree` | head 是 `902125d`，對 main 沒有衝突 |
| build、test、clippy | `tools/issue.py merge 314`（platform-merge） | 都通過。lib 780 passed，4 ignored，0 failed（和前次相同）。`omniplay` 執行檔 24 passed。log `docs/test-reports/.merge-PR-314.log` |
| 合併與 push | 同上 | `MERGED PR #314 (TD-SCRUB-USERNAME) as c28b2ce; pushed main` |
| 執行檔 | `cmp` 前次 | 相同 |
| 3 種字串 | 主 tree 加上 handoff commit 後，`git grep -c -i` 本機使用者名稱、真實姓名、gmail 帳號 | 0 個檔 |
| `__pycache__` | `git ls-files tools/hooks/__pycache__` | 0 行 |
| hook 測試 | `python3 -I -m unittest discover -s tools/hooks -p 'test_*.py'` | `Ran 32 tests`，`OK` |
| hook：沒有字首 | settings.json 的指令，cwd `/tmp`，`./target/release/omniplay test-play 20` | `deny` |
| hook：有字首 | 同上，加主 tree 的 `tools/headless.sh` | 沒有輸出（放行） |
| `regress.sh` 的主 tree | `tools/regress.sh` 第 47 行 | 從 `git rev-parse --git-common-dir` 算出 |
| regress 第 1 次 | 在 `/tmp` 執行主 tree 的 `tools/regress.sh --bin <新> --base <前次>` | 腳本正常執行。`summary pass=15 diff=1`，DIFF 是 `play.dropped_pct`（前次 0.00，這次 1.25）。`load_max` 是 45.03。執行檔和前次相同 |
| regress 第 2 次 | 依決定 79 重跑 1 次 | `summary pass=16 diff=0`。`load_max` 是 27.38 |

## 沒有驗證的項目

- 驗收 4：合併後由 lead 開 1 個測試 tab 確認 hook 生效。
