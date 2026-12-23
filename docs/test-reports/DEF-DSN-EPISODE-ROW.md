# 測試報告：DEF-DSN-EPISODE-ROW

- **Issue／PR：** issue #455，PR #456（head `0d65d603`）
- **Review：** PASS（PR #456 的 review，head `0d65d603`）
- **合併 commit：** `0ad43cbc`（`tools/issue.py merge 456`）
- **版號線：** v0.9.0（v0.8.0 promote 後、0.9.0 切線前合併，pm 列為目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs         |   6 +++
 src/browse_details.rs | 127 ++++++++++++++++++++++++++++++++++++++++++++++++--
 src/disney_catalog.rs |  35 ++++++++------
```

- 詳細頁自己存下目前這一集（`DetailsState::own_current`）。條件是選到的那一集等於詳細資料的 `current_episode`。
- 集名列與進度行先用 `card current` 的結果。沒有結果時，用存下來的那一集。
- Disney+ 沒有 `card current` 的結果，所以改用詳細資料的目前這一集，顯示集名列與進度行（REQ-DSN-041 (1)）。
- `[disney] userState` 的 log 行加 `progress=<有書籤的集數>`。不印 pid、id、秒數、集名。
- 沒有改 `Source::current`，沒有加請求。

## 檢查程序

1. 合併前確認 PR head 是 `0d65d603`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. lead 指示等 v0.8.0 promote 後才合併。v0.8.0 已在 `9c0ecc6a` 出正式版。pm 的 0.9.0 切線交接單把本任務列為目標任務，指示先合併再切線。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 456`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用 Disney+ 假資料比較 base 與 new。
   - base 是 DEF-COLLECTION-IMG 合併後的執行檔（main `3f55b919`，`src` 和 PR 的基底 `89270772` 相同）。new 是本次合併的執行檔。
   - repo 的 Disney+ 假資料沒有「有目前這一集」的影集。所以複製 `tests/fixtures/browse` 到暫存目錄，在 `disney-titles.json` 的「山城夜話」加 `current_episode`（第 2 季第 3 集），並給這一集書籤 600 秒。repo 的檔案沒有改。
   - 執行時加 `--fake-fail disney.current:0:100000`，讓 `card current` 失敗。這和真實的 Disney+ 一樣，拿不到目前這一集。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。視窗 1280×720。用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋「山城夜話」，開詳細頁，第 11 秒截圖。
8. 用 Netflix 假資料「詳細頁測試影集 目前這一集」（89205）比較 base 與 new。其他條件和第 7 步相同，不加 `--fake-fail`。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-COLLECTION-IMG 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7、8 步（最後 1 行 `[ui] layout details`）：

| 測試 | `card current` | `play pick` | base | new |
|---|---|---|---|---|
| Disney+ 山城夜話 | `failed service=disney ids=1` | `season=2 episode=3`，`resume=true` | `progress=-`，`episode=no` | `progress=0.400:10…`，`episode=yes` |
| Netflix 89205 | `ready service=netflix ids=1 found=1` | — | `progress=0.111:5…`，`episode=yes` | 和 base 相同 |

- new 的 Disney+ 截圖：
  - 圖片區有進度條，文字是「10 分鐘/25 分鐘」，播放鍵是「接續播放」。
  - 資料區有集名列「第 2 季第 3 集：第 3 集」。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 第 5 節 (a) 有 `current_episode` 時顯示集名列與進度 | 單元測試 `details_own_current`，第 7 步 | ok。new 是 `episode=yes` |
| 第 5 節 (b) 目前這一集在別的季 | 單元測試 `details_own_current_other_season` | ok |
| 第 5 節 (c) 沒有 `current_episode` | 單元測試 `details_own_current_none` | ok |
| 第 5 節 (d) Netflix 不變 | 單元測試 `details_progress_fixtures`，第 8 步 | ok。base 與 new 相同 |
| 第 5 節 (e) `userState` 的 log | 單元測試 `episodes_user_state`、`episodes_user_state_fails` | ok |
| build、test、clippy | `tools/issue.py merge 456`（platform-merge） | 都通過。合計 passed 1098＋29＝1127，failed 0（前次 1124）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-456.log` |
| PR 的 Actions | `gh pr checks 456` | `linux` pass（24m33s），`windows` pass（2m7s） |
| regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 13.64，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #456` 為 `0ad43cbc`，已 push main。作者都是 `wusung`。issue #455 已關閉 |
| 執行檔大小 | `stat` | 前次 32500824 bytes，改後 32505408 bytes |

## 其他

- review 的 N1（看完目前這一集後，集名列停在舊的那一集）與 N3（`docs/usage.md` 的舊說明）已由 pm 登錄為 DEF-EPISODE-ROW-STALE 與 TD-USAGE-DSN-PROGRESS。
- 真實 Disney+ 的畫面由 qa 確認。
- worktree `DEF-DSN-EPISODE-ROW-swe-231` 已刪除，分支保留。
