# 測試報告：X1-windows-ui

- **Issue／PR：** issue #530，PR #550（分支 `X1-windows-ui`，head `82774c8c`）
- **Review：** PASS（head `82774c8c`）
- **合併 commit：** `c8600ae7`（`tools/issue.py merge 550`）
- **版號線：** 0.20.0 目標任務。不 pick 到 `release/v0.19.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 Cargo.toml                            |   2 +
 docs/platforms/windows/browse-play.md |  38 ++--
 src/bin/omniplay/commands/browse.rs   |  11 +-
 src/browse.rs                         |   8 +-
 src/lib.rs                            |   1 +
 src/media.rs                          | 108 ++++++++++++
 src/platform/windows.rs               |   5 +
 src/platform/windows/mfbrowse.rs      | 254 +++++++++++++++++++++------
 src/platform/windows/mfcontent.rs     |  25 +++
 src/platform/windows/mfmedia.rs       | 320 ++++++++++++++++++++++++++++++++++
 src/platform/windows/mfoverlay.rs     | 193 ++++++++++++++++++++
 src/platform/windows/mfplay.rs        | 195 +++++++++++++++++++--
 src/ui.rs                             |  52 +++++-
 src/video_out.rs                      |  20 ++-
 14 files changed, 1143 insertions(+), 89 deletions(-)
```

- Windows 版的 UI 圖層、字幕與音軌（REQ-XPL-035）。
- 新增 `media::Media`，Linux 與 Windows 共用播放畫面。Linux 的播放路徑也經過這段程式。

## 檢查程序

1. 合併前確認 PR head 是 `82774c8c`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 0.20.0 的目標任務行有 X1-windows-ui。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 550`。合併前先把最新 main 合進分支，再 build、test。
5. 用暫時 HOME 執行 `browse --fake`，播放測試片約 6 秒，按 `Esc` 回詳細頁。比較合併前（TD-DSN-REFRESH-LOG，`cfe3d298`）與合併後的執行檔。視窗用主 tree 的 `tools/headless.sh`。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 TD-DSN-REFRESH-LOG 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 550`（platform-merge） | 都通過。lib passed 1284，bin passed 30，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-550.log` |
| 假資料播放 | 第 5 步 | 新舊版都有 `play start`、`cdm: nonmono=0 decode_errors=0`、`play end ... via=Esc license released`。截圖有畫面 |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| PR 的 Actions | `gh pr checks 550` | `linux` pass（9m1s），`windows` pass（7m10s） |
| 合併與 push | 同 build | `MERGED PR #550` 為 `c8600ae7`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 59.97）。build、test、clippy 仍然通過。
- Windows 上的 UI 圖層由 home 在 Windows 實測，證據在 PR 內文。本機只確認 Linux 沒有退步。
- home 的任務，主 tree 這邊沒有 worktree。
