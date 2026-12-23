# 測試報告：X1-WIN-SL3000

- **Issue／PR：** issue #461，PR #464（head `3219dd83`）
- **Review：** PASS（home 的 review，head `3219dd83`）
- **合併 commit：** `5e55f760`（`tools/issue.py merge 464`）
- **版號線：** v0.10.0（pm 在 `7c507a83` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 docs/platforms/windows/sl3000.md     | 77 ++++++++++++++++++++++++++++++++++++
 docs/platforms/windows/t2-mfprobe.md |  4 +-
 src/bin/omniplay/commands/mfprobe.rs | 33 +++++++++++-----
 src/platform/windows/mfplay.rs       | 22 ++++++++---
```

- `mfprobe` 加 2 個診斷選項：
  - `--no-audio`：不下載聲音，不建聲音的 SourceBuffer。
  - `--license-sl 2000|3000`：只改 license URL 的 `sl`。key system 照 `--sl`。
- 不加新選項時，行為不變。
- `docs/platforms/windows/sl3000.md` 記錄 home 上的實驗 E1、E2 與判讀。

## 檢查程序

1. 合併前確認 PR head 是 `3219dd83`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 第 1 次執行 `tools/issue.py merge 464` 時，工具拒絕：X1-WIN-SL3000 不是 0.10.0 的目標任務。platform 沒有用 `--force`，在 issue #461 留言並通知 lead 與 pm。pm 在 `7c507a83` 把它列入目標任務後，再執行 1 次。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。Windows 建置以 `windows` job 為準（決定 147 第 3 點）。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 464`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-EPISODE-ROW-STALE 合併後）。

改動的程式只在 Windows 建置中使用。Linux 上只確認 build、test、clippy 與 regress。E1、E2 的實驗由 home 的 swe 執行，platform 沒有重做，也沒有送任何請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 選項的解析 | 單元測試 `commands::mfprobe::tests::args` | ok。`--no-audio`、`--license-sl` 都有測試，錯誤的值會失敗 |
| 不加新選項時行為不變 | review 第 1 項 | 成立 |
| REQ-XPL-032（不解析、不寫檔、不印出 license 與 challenge） | review 第 2 項 | 成立 |
| Windows 建置 | `gh pr checks 464` | `windows` pass（2m7s） |
| build、test、clippy | `tools/issue.py merge 464`（platform-merge） | 都通過。合計 passed 1104＋29＝1133，failed 0（前次 1133）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-464.log` |
| PR 的 Actions | `gh pr checks 464` | `linux` pass（3m53s），`windows` pass（2m7s） |
| regress | 第 7 步 | `summary pass=16 diff=0`，`load_max` 是 32.56，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #464` 為 `5e55f760`，已 push main。作者都是 `wusung`。issue #461 已關閉 |
| 執行檔大小 | `stat` | 前次 32513768 bytes，改後 32514192 bytes |

## 其他

- 合併時 `lowload=0`（`load_max` 55.38）。build、test、clippy 仍然通過。
- review 的 2 個註記不擋合併：
  - `t2-mfprobe.md` 第 5 節的成功範例和本次實測不同。這不是本 PR 造成的。
  - `sl3000.md` 第 4 節沒有記 win-lead 的決定：採 D，只限診斷。
- worktree 在 home，不在本機。platform 沒有要刪除的 worktree。
