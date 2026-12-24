# 測試報告：TD-TEST-TWTERMS-SPEED

- **Issue／PR：** issue #617，PR #621（分支 `TD-TEST-TWTERMS-SPEED`，head `aacdf074`）
- **Review：** PASS（head `aacdf074`）
- **合併 commit：** `d68b28c7`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/subs_twterms.rs | 25 ++++++++++++++++++-------
 1 file changed, 18 insertions(+), 7 deletions(-)
```

- `twterms_speed` 測試改成同一份輸入跑 3 次取最短，上限改成 REQ-PLAY-057 (5) 換算的 1500 cue 300 ms。只改測試。

## 檢查程序

1. 確認 PR head 是 `aacdf074`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 TD-TEST-TWTERMS-SPEED。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 621`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 TD-DSN-TOKEN-SELFWRITE 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 621` | `linux` pass（9m53s），`windows` pass（5m38s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1350，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-621.log` |
| 合併與 push | 第 3 步 | `d68b28c7`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=16 diff=0`，`lowload=1`（`load_max` 97.24） |

## 其他

- 合併時 `lowload=0`（`load_max` 110.25），`twterms_speed` 第 1 次就通過。
- 這個測試在 2026-12-24 的高負載下失敗 4 次（上限 50 ms）。合併後不必再用「重跑 1 次」的暫時規則。
- 已刪除 worktree `../wt/TD-TEST-TWTERMS-SPEED-swe-285/`，分支保留。
