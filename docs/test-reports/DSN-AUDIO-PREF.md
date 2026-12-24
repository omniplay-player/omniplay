# 測試報告：DSN-AUDIO-PREF

- **Issue／PR：** issue #559，PR #560（分支 `DSN-AUDIO-PREF`，head `7ee1e3ab`）
- **Review：** PASS（head `7ee1e3ab`）
- **合併 commit：** `2ba5b655`（`tools/issue.py merge 560`）
- **版號線：** 0.19.0 目標任務。不 pick 到 `release/v0.18.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/browse.rs      |   4 +-
 src/bin/omniplay/commands/disney_open.rs |   4 +-
 src/browse.rs                            |  32 ++++++++
 src/disney_play.rs                       | 137 ++++++++++++++++++++++++++++---
 src/trailer.rs                           |   6 +-
 5 files changed, 164 insertions(+), 19 deletions(-)
```

- Disney+ 的預設音軌依序選：換集沿用的語言、設定檔的 `playbackLanguage`、`en`、播放清單的第 1 軌。
- `me` 查詢多取 `languagePreferences.playbackLanguage`，沒有新增請求的種類。
- 開始播放時印 1 行 `[disney] audio default lang=<語言> source=<來源>`。

## 檢查程序

1. 合併前確認 PR head 是 `7ee1e3ab`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 目標任務行有 DSN-AUDIO-PREF，`tools/issue.py merge` 依分支名稱字首放行。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 560`。
5. 在合併 log 找本任務的測試。
6. 用 `rg` 檢查 `src/` 有沒有送 `updateProfileLanguagePreferences` 的程式。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-NOTIFY 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 560`（platform-merge） | 都通過。lib passed 1254，bin passed 30，failed 0（lib 前次 1247，多 7 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-560.log` |
| 本任務的測試 | 第 5 步 | `disney_audio_*` 的 7 個測試都是 `ok`。Netflix 的 `default_audio_is_first_in_manifest_order` 也是 `ok` |
| 不改設定檔 | 第 6 步 | 只有 1 個測試提到這個名稱，用來確認沒有送出 |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| PR 的 Actions | `gh pr checks 560` | `linux` pass（7m59s），`windows` pass（4m27s） |
| 合併與 push | 同 build | `MERGED PR #560` 為 `2ba5b655`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 43.57）。build、test、clippy 仍然通過。
- 測試內容與假資料不印 `[disney] audio default` 那行，沒有執行 `browse --fake` 比對。Disney+ 的預設音軌由 qa 實測。
- 已刪除 worktree `../wt/DSN-AUDIO-PREF-swe-261/`，分支保留。
