# 測試報告：DEF-DSN-IDENTITY-REFRESH

- **Issue／PR：** issue #569，PR #579（分支 `DEF-DSN-IDENTITY-REFRESH`，head `14b3f3ad`）
- **Review：** PASS（head `14b3f3ad`，home 修，決定 182）
- **合併 commit：** `b4c93890`
- **版號線：** 0.19.0 的修正。pick 到 `release/v0.19.0` 為 `f72fd1ef`，含在 v0.19.0-rc.3
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md      |  33 ++--
 src/disney_auth.rs | 497 ++++++++++++++++++++++++++++++++++++++++++++---------
 2 files changed, 436 insertions(+), 94 deletions(-)
```

- Disney+ 登入狀態的更新流程（決定 182）。

## 檢查程序

1. 確認 PR head 是 `14b3f3ad`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 DEF-DSN-IDENTITY-REFRESH。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 579`。
4. 用 `tools/release.py pick 0.19.0` 把合併 commit pick 到 release 分支，再出 v0.19.0-rc.3。
5. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DSN-AUDIO-PREF-R2 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 579` | `linux` pass（7m49s），`windows` pass（6m28s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1307，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-579.log` |
| 合併與 push | 第 3 步 | `b4c93890`，已 push main。作者都是 `wusung` |
| pick 與 rc | 第 4 步 | `f72fd1ef`，v0.19.0-rc.3 打在這個 commit |
| regress | 第 5 步 | `summary pass=15 diff=1`。`play.frames` 720（基準 703，基準在高負載下量到） |

## 其他

- 合併時 `lowload=0`（`load_max` 102.37）。build、test、clippy 仍然通過。
- regress 時 `lowload=1`（`load_max` 74.38）。唯一的差異是基準偏低，這次回到 720。
- 實際登入由 qa 實測。home 修的 PR，本機沒有 worktree 要刪。
