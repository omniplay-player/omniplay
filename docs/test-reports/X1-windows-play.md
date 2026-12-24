# 測試報告：X1-windows-play

- **Issue／PR：** issue #534，PR #539（head `3016600e`）
- **Review：** PASS（head `3016600e`）。home 的 `--fake` 播放 15 項通過（lead）
- **合併 commit：** `63fec8aa`（`tools/issue.py merge 539`）
- **版號線：** v0.19.0（pm 在 `1801d95e` 列入目標任務）。只合併到 main
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/platforms/windows/browse-play.md |  11 ++
 src/bin/omniplay/commands/browse.rs   | 102 ++++-------
 src/browse.rs                         |   2 +-
 src/browse_external.rs                |   7 +-
 src/events.rs                         |   2 +-
 src/msl.rs                            |  58 +++++-
 src/netflix.rs                        |   2 +-
 src/platform/windows.rs               |  25 +--
 src/platform/windows/mfbrowse.rs      | 291 ++++++++++++++++++++----------
 src/platform/windows/mfcontent.rs     | 315 +++++++++++++++++++++++++++++++++
 src/platform/windows/mfnetflix.rs     |  14 +-
 src/platform/windows/mfplay.rs        |  18 +-
 src/platform/windows/nfsession.rs     | 322 ++++++++++++++++++++++++++++++++++
 src/playreport.rs                     |   8 +-
 14 files changed, 983 insertions(+), 194 deletions(-)
```

- Windows 版 `browse`（不帶 `--fake`）按播放時，走路徑 B（PlayReady＋Media Foundation）播 Netflix。
- Windows 版的身分用 #463 表的值（`Client::windows_edge`）。Linux 的值不變。
- 行為改變：Windows 的 `browse` 不帶 `--fake` 時，會讀真實的登入檔，送請求到 Netflix。原本的 `browse_supported` 閘與它的測試已移除。

## 檢查程序

1. 合併前確認 PR head 是 `3016600e`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突，也和 PR #541 沒有衝突。
2. 本任務在 0.19.0 目標任務中（`1801d95e`）。沒有用 `--force`。
3. 確認 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 539`。
5. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-NAV-GENRE 的 regress。
6. 用 `browse --fake` 比對前一版（`8f05657d`）與新版。選設定檔後開第 1 張卡片，按播放。7 秒後按 `Esc`，再截圖。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 539`（platform-merge） | 都通過。lib passed 1226，bin passed 30，failed 0。bin 少 1 個（`windows_gate_runs` 隨閘移除）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-539.log` |
| Windows 的單元測試 | 合併 log | `nfsession`、`mfcontent`、`msl` 的測試 19 個是 `ok`（Linux 上可以執行的部分） |
| regress | 第 5 步 | `summary pass=16 diff=0` |
| 假資料：Linux 播放 | 第 6 步 | 2 版的 log 行相同（不含毫秒數）：`play service=netflix id=95034003`、`playing`、`play end ... via=Esc license released`。返回後的截圖逐位元相同 |
| PR 的 Actions | `gh pr checks 539` | `linux` pass（8m31s），`windows` pass（5m48s） |
| 合併與 push | 同 build | `MERGED PR #539` 為 `63fec8aa`，已 push main。作者都是 `wusung`。issue #534 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 34.79）。build、test、clippy 仍然通過。
- 真的 Netflix 播放（REQ-XPL-034 (1)～(6)）沒有驗。要 lead 的租約，在 home 由 qa 或 win-lead 實測。
- home 的 PR，本機沒有 worktree。
