# 測試報告：TD-VTT-TSMAP-LOG

- **Issue／PR：** issue #540，PR #541（head `438c8978`）
- **Review：** PASS（head `438c8978`）
- **合併 commit：** `1fb6224a`（`tools/issue.py merge 541`）
- **版號線：** v0.19.0（pm 在 `1801d95e` 列入目標任務）。只合併到 main
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/subs.rs       | 34 +++++++++++++++++++++++++++++++++-
 src/subs/tests.rs | 39 +++++++++++++++++++++++++++++++++++++++
 src/ui.rs         |  4 ++++
 3 files changed, 76 insertions(+), 1 deletion(-)
```

- 單一字幕檔解析成功後，stderr 印 `[subs] tsmap ...` 與第 1 個字幕的 `[subs] cue n=1 start_ms=...`。不印字幕文字。
- 表頭格式錯誤時印 `[subs] tsmap bad`。HLS 分段字幕不印。

## 檢查程序

1. 合併前確認 PR head 是 `438c8978`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main（含 PR #539）沒有衝突。
2. 本任務在 0.19.0 目標任務中（`1801d95e`）。沒有用 `--force`。
3. 確認 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 541`。在 PR #539 之後合併。
5. 在合併 log 找 3 個新測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 X1-windows-play 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 541`（platform-merge） | 都通過。lib passed 1229，bin passed 30，failed 0（lib 前次 1226，多 3 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-541.log` |
| 新測試 | 第 5 步 | `timing_lines_with_header`、`timing_lines_without_header`、`timing_lines_bad_header` 都是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| PR 的 Actions | `gh pr checks 541` | `linux` pass（8m45s），`windows` pass（4m26s） |
| 合併與 push | 同 build | `MERGED PR #541` 為 `1fb6224a`，已 push main。作者都是 `wusung`。issue #540 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 54.48）。build、test、clippy 仍然通過。
- `browse --fake` 的假資料沒有字幕檔，log 沒有 `[subs]` 行。Netflix 字幕的實際值由 qa 實測。
- home 的 PR，本機沒有 worktree。
