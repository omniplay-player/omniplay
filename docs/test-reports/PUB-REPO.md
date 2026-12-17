# 測試報告：PUB-REPO

- **Issue／PR：** issue #321，PR #322（head `c87a391`）
- **Review：** PASS（issue #321 lead 留言）
- **合併 commit：** `90a42728`（`tools/issue.py merge 322`，照一般流程，沒有 `--force`）
- **版號線：** v0.5.0（pm 已列進目標任務）
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對前次合併 `8225d58c`，不含 docs 與 tasks）

```
 .github/workflows/build.yml    | 64 +++++
 build.rs                       |  5 +
 cdm/shim.cpp                   | 10 +-
 src/fsperm.rs                  | 93 ++++++
 src/ 其他 17 個檔              | cfg(unix)／cfg(not(windows)) 的條件編譯
```

新增 GitHub Actions 的 workflow：Linux 的 build、test、clippy，以及 Windows 的 build 與上傳 `omniplay.exe`。Unix 專用的程式碼改成條件編譯，讓 Windows 目標可以編譯。檔案權限的處理集中到 `src/fsperm.rs`。`docs/usage.md` 加上 Windows 的段落。

## 檢查程序

1. 合併前確認 PR head 是 `c87a391`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 322`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*`、`build.rs`、`cdm` 和合併 commit 相同。
5. 在 platform-merge 執行 `cargo check --release --locked --target x86_64-pc-windows-gnu`。target 目錄另外指定，不動共用的 target。
6. 用 `gh pr checks 322` 讀 PR 的 Actions 結果。
7. 讀 `.github/workflows/build.yml`，找 secret、服務 URL 與外部網址。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-STYLE-PLAYER 合併後）。

只播 Sintel。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. Windows 目標編譯 | `cargo check --target x86_64-pc-windows-gnu` | `Finished release profile`，0 個錯誤，用時 3m 09s |
| 2. Linux 的 test、clippy | `tools/issue.py merge 322`（platform-merge） | 都通過。lib 783 passed，4 ignored，0 failed（前次 782）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-322.log` |
| 2. Linux 的 regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 18.15 |
| 3. PR 的 Actions | `gh pr checks 322` | `linux` pass（6m0s），`windows` pass（4m54s）。run：https://github.com/wusung/omniplay/actions/runs/50057952787 |
| 4. workflow 沒有 secret 與服務 URL | 讀 `build.yml` | 沒有 `secrets.`，沒有服務網址，沒有 `http`。只用 `actions/checkout@v4`、`actions/cache@v4`、`actions/upload-artifact@v4`。檔頭註明不下載 CDM、不送服務請求、不跑開視窗的測試 |
| 合併與 push | 同條件 2 | `MERGED PR #322 (PUB-REPO) as 90a42728; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 30976672 bytes，改後 30977312 bytes，多 640 bytes |

## 其他

- swe-167 的 scratchpad 有 `target/` 與 `target-linux/`（約 2.2 GB），platform 已刪除。
