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

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
