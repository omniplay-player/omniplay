# 測試報告：BRAND-ORBIT

- **Issue／PR：** issue #315，PR #317（head `0222d67`）
- **Review：** PASS（issue #315 lead 留言）
- **合併 commit：** `f8a40df6`（`tools/issue.py merge 317`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 assets/icons/omniplay-{16,32,48,64,128,256}.png | 新增 6 個 PNG
 assets/omniplay.desktop                       |   9 +++
 docs/usage.md                                 |  16 ++++
 docs/workflow/release.md                      |   3 +-
 src/app_window.rs                             |  65 ++++++++++++++++
 src/bin/omniplay/commands/test_subs_render.rs |   2 +-
 src/bin/omniplay/commands/test_video.rs       |   2 +-
 src/browse.rs                                 |   2 +-
 src/lib.rs                                    |   1 +
 src/ui.rs                                     |   4 +-
 tools/brand_icons.sh                          |  14 ++++
 tools/release.py                              |  63 ++++++++++++++++
 tools/test_release.py                         | 105 +++++++++++++++++++++++++-
```

視窗改用 Orbit 藍色版的 icon，app id 是 `omniplay`。icon 的 PNG 包在執行檔裡。`tools/release.py` 在 rc 與 promote 時安裝 `.desktop` 檔與 6 個 icon。

## 檢查程序

1. 合併前確認 PR head 是 `0222d67`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 317`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`assets`、`tools`、`Cargo.*` 和合併 commit 相同。
5. 用 `file` 檢查 6 個 PNG。在 platform-merge 重新執行 `tools/brand_icons.sh`，再比較 sha256。
6. 用 `install_desktop` 安裝到暫時的 `OMNIPLAY_RELEASE_ROOT` 與 `XDG_DATA_HOME`，在同一個目錄安裝 2 次。用 `desktop-file-validate` 檢查安裝後的 `.desktop` 檔。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 與 `test-play 5`，都設 `NFVIEW_UI_LAYOUT=1`。指令都加主 tree 的 `tools/headless.sh`，用暫時的 `HOME` 與 4 個 XDG 變數。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（PUB-REPO 合併後）。

只播 Sintel 與假資料。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 6 個 PNG | `file assets/icons/*.png` | 16、32、48、64、128、256 都是正方形，`8-bit/color RGBA` |
| 1. 重新產生 | `tools/brand_icons.sh` 後比較 sha256 | 6 個檔都相同，`git status` 沒有改動 |
| 1. 相依套件 | `git diff -- Cargo.toml` | 0 行，沒有新的套件 |
| 2. browse 的視窗 | `browse --fake`，`NFVIEW_UI_LAYOUT=1` | `[ui] window app_id=omniplay icon=128x128`。platform 用 60 秒的 `timeout` 結束這次執行（結束碼 124） |
| 2. test-play 的視窗 | `test-play 5`，`NFVIEW_UI_LAYOUT=1` | `[ui] window app_id=omniplay icon=128x128`。結束碼 0 |
| 3. `.desktop` 檔 | `desktop-file-validate` | 0 個錯誤，結束碼 0。`Exec` 展開成 `<root>/bin/omniplay`，其他行和 repo 的檔相同 |
| 3. 安裝 2 次 | 同一個暫時目錄安裝 2 次 | 7 個檔都在。6 個 PNG 和 `assets/icons` 的檔逐位元組相同。2 次的 sha256 都相同 |
| 3. 其他新檔 | 列出 `XDG_DATA_HOME` 的檔 | 另外有 3 個快取檔：`icon-theme.cache`、`mimeinfo.cache`、`intent.cache`。它們由 `gtk-update-icon-cache` 與 `update-desktop-database` 產生，`release.py` 有找到這 2 個工具才執行。`test_release.py` 有對應的測試 |
| 3. 安裝的單元測試 | `python3 -I tools/test_release.py` | `Ran 19 tests`，`OK` |
| 4. build、test、clippy | `tools/issue.py merge 317`（platform-merge） | 都通過。lib 785 passed，4 ignored，0 failed（前次 783）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-317.log` |
| 4. regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 42.97 |
| 5. 桌面上的圖示 | 使用者用 `omniplay-rc` 確認 | platform 不在真實的 `~/.local/share` 安裝，沒有截桌面的圖 |
| 合併與 push | 同條件 4 | `MERGED PR #317 (BRAND-ORBIT) as f8a40df6; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 30977312 bytes，改後 31003984 bytes，多 26672 bytes（包含 128 px 的 PNG） |

## 其他

- swe-165 的 scratchpad 沒有 `target/` 與執行檔，不用清理。
