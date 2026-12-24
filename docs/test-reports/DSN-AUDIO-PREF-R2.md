# 測試報告：DSN-AUDIO-PREF-R2

- **Issue／PR：** issue #559（重開），PR #577（分支 `DSN-AUDIO-PREF-R2`，head `a1cfa061`）
- **Review：** PASS（head `a1cfa061`，home 修）
- **合併 commit：** `f2313f35`
- **版號線：** 0.19.0 的修正。pick 到 `release/v0.19.0` 為 `8af936d4`，含在 v0.19.0-rc.3
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/play.rs | 28 +++++++++++++++++++++++++++-
 src/browse.rs                     | 11 ++---------
 src/disney_play.rs                | 11 ++++++++++-
 3 files changed, 39 insertions(+), 11 deletions(-)
```

- 命令列播放路徑補上 `[disney] audio default` log。

## 檢查程序

1. 確認 PR head 是 `a1cfa061`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 DSN-AUDIO-PREF。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 577`。
4. 用 `tools/release.py pick 0.19.0` 把合併 commit pick 到 release 分支。
5. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DEF-DSN-NOPLAYBACK 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 577` | `linux` pass（8m18s），`windows` pass（5m57s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1301，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-577.log` |
| 合併與 push | 第 3 步 | `f2313f35`，已 push main。作者都是 `wusung` |
| pick | 第 4 步 | `8af936d4` |
| regress | 第 5 步 | `summary pass=14 diff=2`。`play.frames` 703（基準 720），`play.dropped_pct` 2.23 |

## 其他

- 合併時 `lowload=1`（`load_max` 81.93）。
- regress 時 `load_max` 123.96，`lowload=0`。2 個差異都是播放時序欄位，regress 印出高負載警告。下一個 PR（DEF-DSN-IDENTITY-REFRESH）的 regress 在 `load_max` 74.38 時 `play.frames` 回到 720。判定是負載造成，不是退步。
- home 修的 PR，本機沒有 worktree 要刪。
