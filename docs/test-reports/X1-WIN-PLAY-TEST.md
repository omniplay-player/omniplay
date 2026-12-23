# 測試報告：X1-WIN-PLAY-TEST

- **Issue／PR：** issue #521，PR #523（head `1dda9300`）
- **Review：** 重審 PASS（head `1dda9300`）
- **合併 commit：** `44137dc3`（`tools/issue.py merge 523`）
- **版號線：** v0.17.0（pm 在 `a442f7c3` 列入目標任務）。只合併到 main，不 pick 到 `release/v0.16.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/platforms/windows/browse-play.md |  29 +++
 src/bin/omniplay/commands/browse.rs   |   8 +-
 src/browse.rs                         | 193 ++++++++++++++++++-
 src/browse_external.rs                |  91 +++++++++
 src/lib.rs                            |   1 +
 src/platform/windows.rs               |   4 +
 src/platform/windows/mfbrowse.rs      | 342 ++++++++++++++++++++++++++++++++++
 src/platform/windows/mfdash.rs        |  22 +++
 src/platform/windows/mfplay.rs        | 200 +++++++++++++++++++-
 9 files changed, 880 insertions(+), 10 deletions(-)
```

- Windows 的 `browse --fake` 用另一個視窗播放 PlayReady 測試內容（`mfplay`）。
- `browse::Options.external` 只有 Windows 會設。Linux 是 `None`，播放流程不變。

## 檢查程序

1. 合併前確認 PR head 是 `1dda9300`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main（含 PR #515）沒有衝突。
2. 本任務在 0.17.0 目標任務中（`a442f7c3`）。沒有用 `--force`。
3. 確認 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 523`。在 PR #515 之後合併。
5. 在合併 log 找本任務的測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 X1-WIN-UI-FAKE 的 regress。
7. 用 `browse --fake` 比對 DEF-EP-UNRELEASED 版（`58b397c1`）與新版。操作和 X1-WIN-UI-FAKE 的第 7 步相同，返回詳細頁後再截圖。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 523`（platform-merge） | 都通過。合計 passed 1163＋31＝1194，failed 0（前次 1190，多 4 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-523.log` |
| 本任務的測試 | 第 5 步 | `external_player_start_end_and_error`、`end_external_keeps_other_modes`、`keys_have_commands` 都是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：Linux 播放 | 第 7 步 | 2 版的 log 行相同：`play service=netflix id=95034003`（沒有 `external`）、`playing`、`play end ... via=Esc license released`。返回後的詳細頁截圖逐位元相同 |
| PR 的 Actions | `gh pr checks 523` | `linux` pass（7m36s），`windows` pass（5m31s） |
| 合併與 push | 同 build | `MERGED PR #523` 為 `44137dc3`，已 push main。作者都是 `wusung`。issue #521 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 14.78）。
- Windows 的播放由 swe 在 home 實機確認 log（PR 內文）。畫面與聲音沒有人看過、聽過。使用者在 home 目視測試片是 qa 項目，不擋合併（lead）。
- home 的 PR，本機沒有 worktree。
