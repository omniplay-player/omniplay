# 測試報告：UX-DETAIL-KEYNAV

- **Issue／PR：** issue #436，PR #438（head `26a56197`）
- **Review：** PASS（PR #438 的 review，head `26a56197`）
- **合併 commit：** `96fc1f2a`（`tools/issue.py merge 438`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-FOCUS.md              |   9 +
 docs/design/UX-DETAIL-KEYNAV.md             | 144 +++++++++
 docs/usage.md                               |  44 ++-
 src/browse.rs                               |  82 +++++-
 src/browse_details.rs                       | 604 ++++++++++++++++++++++++++++++++++----
 src/browse_similar.rs                       |  20 +-
 src/theme.rs                                |  12 +
 tests/fixtures/browse/gen-ux-keynav.py      |  73 +++++
 tests/fixtures/browse/titles-ux-keynav.json | 204 +++++++++++++
```

- `Tab` 順序：播放鍵、我的清單、更多、季選單、預告項目、選集、類似影片，再回播放鍵（REQ-UX-085）。
- 選集與類似影片的卡片格可以用方向鍵移動，`Enter` 開詳細頁或播放。
- 季選單改成 omniplay 自己畫的清單，可以用 `Enter`、`↑`、`↓`、`Esc` 操作。
- 新假資料 89851～89853（`titles-ux-keynav.json`，搜尋「鍵盤測試」）。

## 檢查程序

1. 合併前確認 PR head 是 `26a56197`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。pm 的切線交接單列了合併順序。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 438`。沒有用 `--force`。 在 #432、#435 之後合併。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`，視窗 1280×720。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋「鍵盤測試」，開詳細頁。只送按鍵。
   - k1：89851，按 `Tab` 7 次。
   - k2：89851，按 `Tab` 3 次到季選單。再依序按 `Enter`、`↓`、`Enter`。
   - k3：89853（第 3 個結果），按 `Tab` 3 次到選集，`Enter`。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-FOCUS 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步：

| 測試 | log |
|---|---|
| k1 | `details focus=` 依序是 `mylist`、`more`、`season`、`trailer`、`trailer index=1`、`similar index=0`、`play` |
| k2 | `details season menu open`，`Enter` 後 `details season menu close`、`season index=1 number=2`，0.5 秒後 `page=episodes ready … season=2 count=3` |
| k3 | `focus=mylist`、`trailer`、`collection index=0`。`Enter` 後 `play request id=89811101 title=89811 direct=true` |

- k1 的順序和 PR 內文相同。
- k2 的截圖：季選單打開，列出「第 1 季」「第 2 季」，按鈕有白框。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| (1) Tab 順序 | k1，單元測試 `keynav_tab_order` | 相同 |
| (2) 卡片格 | 單元測試 `grid_step_rules`、`keynav_card_grid` | ok |
| (3) Enter | k3，單元測試 `keynav_enter_cards` | 選集卡片直接播放 |
| (4) 季選單 | k2，單元測試 `keynav_season_menu`、`season_menu_mouse`、`details_season_menu_keys` | 用按鍵換到第 2 季 |
| (5) 捲動與焦點框 | 單元測試 `keynav_reveal_and_rings` | ok |
| build、test、clippy | `tools/issue.py merge 438`（platform-merge） | 都通過。合計 passed 1037＋24＝1061（前次 1053），failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-438.log` |
| PR 的 Actions | `gh pr checks 438` | `linux` pass（3m0s），`windows` pass（1m55s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 5.65，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #438` 為 `96fc1f2a`，已 push main。作者都是 `wusung`。issue #436 已關閉 |
| 執行檔大小 | `stat` | 31961720 bytes → 31920264 bytes |

## 其他

- 既有測試 `tab_to_more_and_enter` 的斷言照 REQ-UX-085 (1) 改了，review 已確認。
- worktree 已刪除，分支保留。scratchpad 的 build 產物已刪除。
