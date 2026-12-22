# 測試報告：X1-windows-build

- **Issue／PR：** issue #443，PR #445（head `ea5154a6`）
- **Review：** PASS（PR #445 的 review，head `ea5154a6`）
- **合併 commit：** `88dd1e60`（`tools/issue.py merge 445`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 Cargo.toml                          |   5 +-
 build.rs                            |  40 ++++++-
 docs/usage.md                       |  45 +++++++-
 src/bin/omniplay/commands/browse.rs | 107 +++++++++++++++---
 src/bin/omniplay/commands/play.rs   |   2 +-
 src/bin/omniplay/main.rs            |  22 ++--
 src/browse.rs                       |   2 +-
 src/catalog.rs                      |  10 +-
 src/cdm.rs                          |  23 +++-
 src/interrupt.rs                    |   2 +-
 src/lib.rs                          |   1 +
 src/migrate.rs                      |   9 +-
 src/platform/mod.rs                 |  81 ++++++++++++++
 src/platform/windows.rs             | 278 ++++++++++++++++++++++++++++++++++++++++++++++
 src/platform/xdg.rs                 |  60 ++++++++++
 src/poster.rs                       |  31 +++---
 src/settings.rs                     |   2 +-
 src/subs_render.rs                  |  44 ++++++--
 src/svcconfig.rs                    |   2 +-
 src/userenv.rs                      |   7 +-
```

- 新增 `src/platform/`（REQ-XPL-024）：Linux 是原本的 XDG 規則，Windows 用 `%APPDATA%` 與 `%LOCALAPPDATA%`。
- Windows 建置不編 `cdm/shim.cpp`。CDM 函式在 Windows 是替代函式，只印錯誤並結束。
- Windows 只放行 `--version`、help、`browse --fake`、`test-*`。
- 所有平台加 `--version`。

## 檢查程序

1. 合併前確認 PR head 是 `ea5154a6`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。pm 的切線交接單列了合併順序。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 445`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 在 Linux 用新執行檔執行 `--version`（暫時的 `HOME` 與 XDG 變數）。
   - Linux 的行為由 regress 比較。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DSN-PROGRESS-READ 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

- `omniplay --version`：`omniplay 0.1.0 (272133e8)`，結束碼 0。
- Windows 建置由 PR 的 `windows` check 檢查（pass）。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. Windows check | `gh pr checks 445` | pass（1m37s） |
| 2. Linux build、test、clippy | `tools/issue.py merge 445` | 都通過 |
| Windows 的路徑與放行清單 | `platform::windows::tests` 的 9 個測試、`platform::xdg::tests` 的 3 個測試 | ok |
| build、test、clippy | `tools/issue.py merge 445`（platform-merge） | 都通過。合計 passed 1058＋26＝1084（前次 1067），failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-445.log` |
| PR 的 Actions | `gh pr checks 445` | `linux` pass（3m10s），`windows` pass（1m37s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 3.92，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #445` 為 `88dd1e60`，已 push main。作者都是 `wusung`。issue #443 已關閉 |
| 執行檔大小 | `stat` | 31971376 bytes → 31971272 bytes |

## 其他

- Windows 上的實測（T 系列）由 lead 安排。
- worktree 已刪除，分支保留。scratchpad 的 build 產物已刪除。
