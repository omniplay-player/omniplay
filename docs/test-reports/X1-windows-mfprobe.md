# 測試報告：X1-windows-mfprobe

- **Issue／PR：** issue #447，PR #448（head `61cc9240`）
- **Review：** PASS（PR #448 的 review，head `61cc9240`）
- **合併 commit：** `53397454`（`tools/issue.py merge 448`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 Cargo.lock                           |   2 +
 Cargo.toml                           |  21 ++
 docs/platforms/windows/t2-mfprobe.md | 100 ++++++
 docs/usage.md                        |   1 +
 src/bin/omniplay/commands/mfprobe.rs |  70 ++++
 src/bin/omniplay/commands/mod.rs     |   4 +-
 src/platform/windows.rs              |  13 +-
 src/platform/windows/mfdash.rs       | 677 ++++++++++++++++++++++++++++++++++++
 src/platform/windows/mfplay.rs       | 841 +++++++++++++++++++++++++++++++++++++++++++++
```

- Windows 的播放模組 `mfplay`（Media Engine、系統 MSE、EME 的 PlayReady，lead 決定 148），只在 Windows 編譯。
- `mfdash`：測試內容的 MPD 解析、`pssh`、license 請求的組成，各平台都編譯，測試在 Linux 跑。
- 探測指令 `omniplay mfprobe [secs] [--sl 2000|3000]`。Linux 印「此平台不支援」。
- 新相依套件：`windows` 0.62.2、`windows-core` 0.62.2（只在 Windows）。

## 檢查程序

1. 合併前確認 PR head 是 `61cc9240`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。pm 的切線交接單列了合併順序。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 448`。沒有用 `--force`。 在 #445 之後合併。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 在 Linux 用新執行檔執行 `mfprobe`（暫時的 `HOME` 與 XDG 變數）。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（X1-windows-build 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

- `omniplay mfprobe 20`：印「此平台不支援」，結束碼 1。
- `omniplay mfprobe 5`：印用法（`secs >= 11`），結束碼 1。
- `omniplay --help` 有 `mfprobe`。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| mfdash 的解析與組成 | `platform::windows::mfdash::tests` 的 11 個測試、`commands::mfprobe::tests::args` | ok |
| Windows 建置 | `gh pr checks 448` | pass（5m53s） |
| build、test、clippy | `tools/issue.py merge 448`（platform-merge） | 都通過。合計 passed 1069＋27＝1096（前次 1084），failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-448.log` |
| PR 的 Actions | `gh pr checks 448` | `linux` pass（6m15s），`windows` pass（5m53s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 3.23，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #448` 為 `53397454`，已 push main。作者都是 `wusung`。issue #447 已關閉 |
| 執行檔大小 | `stat` | 31971272 bytes → 31974032 bytes |

## 其他

- Windows 上的 T2 探測照 `docs/platforms/windows/t2-mfprobe.md` 做，由 lead 安排。
- worktree 已刪除，分支保留。scratchpad 的 build 產物已刪除。
