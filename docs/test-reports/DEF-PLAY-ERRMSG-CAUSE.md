# 測試報告：DEF-PLAY-ERRMSG-CAUSE

- **Issue／PR：** issue #592，PR #604（分支 `DEF-PLAY-ERRMSG-CAUSE`，head `4589ecea`）
- **Review：** PASS（head `4589ecea`）。高風險 PR，審查依據 lead 的審查重點 `wt/lead-build/r604.md`
- **合併 commit：** `b3e1f54f`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/play.rs |  3 ++-
 src/browse.rs                     |  2 +-
 src/engine.rs                     | 42 +++++++++++++++++++++++++++++++++++----
 src/hls.rs                        |  2 +-
 4 files changed, 42 insertions(+), 7 deletions(-)
```

- 「不支援」的錯誤改成 `engine::Unsupported` 型別。播放開始失敗時，畫面顯示不支援的原因，不再一律顯示網路錯誤。播放仍然停止（決定 54）。

## 檢查程序

1. 確認 PR head 是 `4589ecea`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 DEF-PLAY-ERRMSG-CAUSE。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 604`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 TD-NF-MANIFEST-LOG 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 604` | `linux` pass（8m50s），`windows` pass（5m17s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1338，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-604.log` |
| 合併與 push | 第 3 步 | `b3e1f54f`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=16 diff=0` |

## 其他

- 合併時 `lowload=0`（`load_max` 135.49）。regress 時也是 `lowload=0`（`load_max` 135.49）。build、test、clippy、regress 都通過。
- DEF-DSN-EXTXMAP-LIMIT（PR #597）合併 main 時，新的總量上限錯誤也要改用 `Unsupported`（lead 要求，issue #591 已留言）。
- 已刪除 worktree `../wt/DEF-PLAY-ERRMSG-CAUSE-swe-277/`，分支保留。
