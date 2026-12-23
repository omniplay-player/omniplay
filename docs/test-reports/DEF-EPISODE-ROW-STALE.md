# 測試報告：DEF-EPISODE-ROW-STALE（含 TD-USAGE-DSN-PROGRESS）

- **Issue／PR：** issue #458，PR #459（head `3164e426`）
- **Review：** PASS（PR #459 第 2 輪 review，head `3164e426`）
- **合併 commit：** `b2af9aa0`（`tools/issue.py merge 459`）
- **版號線：** v0.10.0（目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md         |   2 +-
 src/browse.rs         |  11 ++-
 src/browse_details.rs | 211 ++++++++++++++++++++++++++++++++++++++++++--------
```

- DEF-EPISODE-ROW-STALE：集名列與進度行顯示的集，和播放鍵會播的集一致。
  - 播放鍵的選集從 `current_episode` 推出時，標記為 `auto`。`own_current` 只從這個選集取值。
  - 目前這一集已看完時，顯示下一集。本季最後一集已看完時，顯示下一季第 1 集。
  - 播放結束回到詳細頁時，用現有的集清單重新選集，不加請求（決定 74）。
  - 資料中沒有 `current_episode` 時，清除 `own_current`。
  - Netflix 有 `card current` 的結果時，照舊優先用它。
- TD-USAGE-DSN-PROGRESS：`docs/usage.md` 中 Disney+ 進度的舊說明，改成目前的行為。

## 檢查程序

1. 合併前確認 PR head 是 `3164e426`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.9.0 已出正式版。本任務是 0.10.0 的目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 459`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用 Disney+ 假資料比較 base 與 new。
   - base 是 UX-WIN-CDM-ERROR 合併後的執行檔（`33c61dff`）。new 是本次合併的執行檔。
   - 複製 `tests/fixtures/browse` 到暫存目錄，修改 `disney-titles.json` 的「山城夜話」。repo 的檔案沒有改。
   - A：`current_episode` 是第 2 季第 3 集，書籤 1500 秒（已看完）。第 2 季第 4 集書籤 300 秒。
   - C：`current_episode` 是第 1 季第 4 集（本季最後一集），書籤 1500 秒（已看完）。
   - 執行時加 `--fake-fail disney.current:0:100000`，讓 `card current` 失敗。這和真實的 Disney+ 一樣。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。視窗 1280×720。用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋「山城夜話」，開詳細頁，第 11 秒截圖。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-WIN-CDM-ERROR 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步（`play pick` 與最後 1 行 `[ui] layout details`）：

| 情況 | `play pick` | base | new |
|---|---|---|---|
| A：目前這一集已看完 | `season=2 episode=4` | `progress=-`，`episode=no` | `progress=0.200:5…`，`episode=yes` |
| C：本季最後一集已看完 | `season=2 episode=1` | `progress=-`，`episode=no` | `progress=-`，`episode=yes` |

- base 的播放鍵已經選下一集，但沒有集名列。new 的集名列是播放鍵選的那一集。
- C 的第 2 季第 1 集沒有書籤，所以沒有進度行。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| (a) 目前這一集已看完，顯示下一集 | 單元測試 `details_own_current_watched`，第 7 步 A | ok。new 是 `episode=yes`，進度用第 4 集的書籤 |
| (b) 同一頁內看完，重新讀取後換成下一集 | 單元測試 `details_own_current_watched_here`、`details_own_current_after_play` | ok |
| (c) 本季最後一集看完，顯示下一季第 1 集 | 單元測試 `details_own_current_next_season`，第 7 步 C | ok |
| (d) #456 的測試與 Netflix 不變 | 單元測試 `details_own_current`、`details_own_current_other_season`、`details_own_current_none`、`details_progress_fixtures` | ok |
| `docs/usage.md` | `git diff` 合併 commit | 只改 Disney+ 進度那一句 |
| build、test、clippy | `tools/issue.py merge 459`（platform-merge） | 都通過。合計 passed 1104＋29＝1133，failed 0（前次 1129）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-459.log` |
| PR 的 Actions | `gh pr checks 459` | `linux` pass（3m52s），`windows` pass（1m31s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 17.47，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #459` 為 `b2af9aa0`，已 push main。作者都是 `wusung`。issue #458 已關閉 |
| 執行檔大小 | `stat` | 前次 32476016 bytes，改後 32513768 bytes |

## 其他

- review 第 2 輪的 N4（自動換季期間使用者自己換季）與 N5（連續換季的路徑沒有專用測試）不擋合併。
- 真實 Disney+ 的畫面由 qa 確認。
- worktree `DEF-EPISODE-ROW-STALE-swe-233` 已刪除，分支保留。
