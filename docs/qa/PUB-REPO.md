# qa 報告：PUB-REPO

- **Issue：** #321（PR #322）
- **合併 commit：** `90a42728`
- **日期：** 2026-12-17
- **方式：** 不需要帳號實測（lead 在 #321 的留言）。qa 確認 main 上 Actions 的 2 個 job 都通過，Windows job 的 artifact 有 `omniplay.exe`。用 `gh run view`、`gh api .../artifacts` 與 `gh run download` 讀取。

## 結果：PASS

| commit | run | linux | windows | artifact |
|---|---|---|---|---|
| `90a42728`（合併） | https://github.com/wusung/omniplay/actions/runs/50060157788 | success（13:08:12Z～13:14:19Z） | success（13:08:12Z～13:14:45Z） | `omniplay-windows`，9512470 bytes |
| `eb88173e`（platform 的測試報告） | https://github.com/wusung/omniplay/actions/runs/50061157864 | success | success | `omniplay-windows`，9512468 bytes |

- `90a42728` 的 artifact 下載後只有 1 個檔：`omniplay.exe`，22968832 bytes。`file` 的結果是 `PE32+ executable for MS Windows 6.00 (console), x86-64`。
- 沒有在 Windows 上執行 `omniplay.exe`。這次的驗收不包含執行。
- 下載的檔只在 qa scratchpad，確認後已刪除。

## v0.5.0-rc.1 確認

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **判定：** PASS
- **日期：** 2026-12-17 23:36

| 項目 | 判定 | 證據 |
|---|---|---|
| rc commit 的 Actions | PASS | run 50088962360，`headSha` 開頭 `0121c5a4`，結論 success。`linux` success，`windows` success |
| Windows 的 artifact | PASS | `omniplay-windows`，9555872 bytes |
