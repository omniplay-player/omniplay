# 測試報告：DOC-AUDIO-PREF-LIMIT

- **Issue／PR：** issue #391，PR #392（head `ea04be99`）
- **Review：** PASS（issue #391 lead 留言）
- **合併 commit：** `fec7d882`（`tools/issue.py merge 392`）
- **版號線：** v0.6.0（pm 在 `f8074b60` 加進目標任務）
- **日期：** 2026-12-19

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 8 ++++++++
```

`docs/usage.md` 第 3 節新增「Netflix 的音軌選法」1 段，共 5 點：

- 預設音軌的選法。
- 服務記住語言。
- 在 omniplay 換音軌只對這次播放有效。
- 改預設語言的方法。
- log 的 `audio default` 行。

## 檢查程序

1. 合併前確認 PR head 是 `ea04be99`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`f8074b60`）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 392`。
5. 合併後在主 tree 執行驗收的指令。

只改文件，執行檔不變，所以不跑 regress。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 文件有這一段 | `rg -n '只對這次播放有效' docs/usage.md` | 第 334 行 |
| 2. sttc lint | `sttc_lint.mjs`，只檢查新增的段落（第 330～337 行） | `0 finding(s)` |
| 3. PR 的 Actions | `gh pr checks 392` | `linux` pass（3m18s），`windows` pass（1m50s） |
| build、test、clippy | `tools/issue.py merge 392`（platform-merge） | 都通過。lib 888 passed，4 ignored，0 failed（前次 888）。log `docs/test-reports/.merge-PR-392.log` |
| 合併與 push | 同上 | `MERGED PR #392 (DOC-AUDIO-PREF-LIMIT) as fec7d882; pushed main`。作者都是 `wusung` |

## 其他

- 文件任務，pm 指示不需要 qa。
- swe-199 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
