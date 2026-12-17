# 測試報告：DEF-FAKE-SERVICES-WRITE

- **Issue／PR：** issue #307，PR #310（head `7ab18d9`）
- **Review：** PASS（issue #307 lead 留言）
- **合併 commit：** `8363677`（`tools/issue.py merge 310`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                            |  36 +++++++---
 src/bin/omniplay/commands/browse.rs      |  16 +++--
 src/bin/omniplay/commands/mod.rs         |  20 ++++++
 src/bin/omniplay/commands/test_poster.rs |   4 ++
 src/lib.rs                               |   3 +-
 src/settings.rs                          |   5 +-
 src/userenv.rs                           | 113 +++++++++++++++++++++++++++++--
```

假資料模式（`test-*` 指令，或 `browse`、`play` 加 `--fake`）的狀態檔改放 `fake/` 目錄（REQ-CLI-063）：`$XDG_CONFIG_HOME/omniplay/fake/`、`$XDG_DATA_HOME/omniplay/fake/cdm`、`$XDG_CACHE_HOME/omniplay/fake/`。一般模式的路徑不變。

## 檢查程序

1. 合併前確認 PR head 是 `7ab18d9`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 310`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
4. 建立暫時的 `HOME`，3 個 XDG 變數都指向它下面。在它的 `.config/omniplay/` 放 2 個測試檔：`services.json`（設定檔 `FAKEPRF-B2`）與 `settings.json`（`volume` 30）。修改時間設成 2026-01-01。這 2 個檔是一般模式會讀寫的位置。
5. 用新執行檔依序執行 6 次，每次後記錄這 2 個檔的 sha256 與修改時間：
   - b1：`browse --fake`，選第 1 個設定檔。
   - b2：再執行 `browse --fake`。
   - b3：刪除 `fake/` 後執行 `browse --fake`。
   - t5：`test-play 20`，下鍵 3 次，`M` 2 次。
   - t6：再執行 `test-play 20`。
   - p4：`play --fake`，下鍵 1 次。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（TD-UI-THEME 合併後）。

所有視窗都用主 tree 的 `tools/headless.sh`。platform 沒有送服務的請求，也沒有讀寫使用者真實的 `~/.config/omniplay/` 等目錄。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 310`（platform-merge） | 都通過。lib 769 passed，4 ignored，0 failed（前次 767）。`omniplay` 執行檔 24 passed（前次 23）。log `docs/test-reports/.merge-PR-310.log` |
| 合併與 push | 同上 | `MERGED PR #310 (DEF-FAKE-SERVICES-WRITE) as 8363677; pushed main` |
| 驗收 3 | `fake_mode_paths`、`normal_mode_paths_unchanged`、`fake_mode_commands` | 都是 ok |
| 一般位置的 2 個檔 | 6 次執行的前後 | sha256 都不變（`6e05a14d…`、`8147c9c9…`），修改時間都是 2026-01-01 00:00:00。`omniplay/cdm` 0 個檔 |
| stderr | 6 次執行 | 都有 `[fake] state dir=$T/.config/omniplay/fake cdm=$T/.local/share/omniplay/fake/cdm cache=$T/.cache/omniplay/fake` |
| (1) b1 | 選設定檔 | `not chosen yet: menu`，`switched #1`。`fake/services.json` 是 `FAKEPRF-A1`。新檔只在 `omniplay/fake/` 下：`fake/services.json`、`fake/catalog/{netflix,disney}/…/home.json`、`fake/posters/` |
| (2) b2 | 重新啟動 | `profile service=netflix remembered #1`，沒有用一般位置的 B |
| (3) b3 | 刪除 `fake/` 後 | `not chosen yet: menu` |
| 驗收 2：t5 | 音量與靜音 | `volume restored=100`（不是一般位置的 30），`volume saved=70`。`fake/settings.json` 是 `volume` 70，權限 600 |
| 驗收 2：t6 | 下次播放 | `volume restored=70 muted=false` |
| (4) p4 | `play --fake` | `volume restored=70`，`volume saved=60` |
| log | 6 次執行 | 結束碼都是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 60.31 |
| 執行檔大小 | `ls -l` | 前次 30955584 bytes，改後 30965448 bytes，多 9864 bytes |

- 暫時 `HOME` 下另有 `mesa_shader_cache`、`radv_builtin_shaders`、`.config/pulse/cookie`。這些是顯示卡驅動與音效伺服器的檔，不是 omniplay 寫的。
- 台灣用語的開關（REQ-PLAY-059）這次沒有重跑，swe 的 PR 有 `test-play` 的結果。
