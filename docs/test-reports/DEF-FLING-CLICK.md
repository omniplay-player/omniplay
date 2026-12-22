# 測試報告：DEF-FLING-CLICK

- **Issue／PR：** issue #434，PR #437（head `3b68eb38`）
- **Review：** PASS（PR #437 的重審，head `3b68eb38`）
- **合併 commit：** `506c0495`（`tools/issue.py merge 437`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-FLICK-SCROLL.md  |  27 ++++-
 docs/design/UX-SMOOTH-SCROLL.md |   5 +-
 docs/usage.md                   |   4 +-
 src/browse.rs                   | 301 ++++++++++++++++++++++++++++++++++++++++++++++++--
 src/browse_scroll.rs            |  76 ++++++++++++-
```

- 滾輪慣性中按下不移動就放開，算點選：停止捲動，並開詳細頁或按下按鈕（REQ-UX-069 `a010c216`，lead 決定 145 補充 2）。
- 拖曳與觸控板的慣性中按下，維持只停止捲動。
- log `fling stop` 改成 `fling stop src=wheel|drag`。

## 檢查程序

1. 第 1 次合併（head `6c1ddfe9`）失敗。main 合併 #432、#435、#438 後，`fling_click_wheel_episode_after_align` 找不到畫面內的集。swe 照 HERO 的版面改了測試，重審 PASS。
2. 合併前確認 PR head 是 `3b68eb38`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
3. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。
4. 確認 PR 的 Actions（`linux`、`windows`）都通過。
5. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
6. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 437`。沒有用 `--force`。
7. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
8. 用新、舊 2 個執行檔執行 `browse --fake tests/fixtures/browse`，比較 log。
   - 舊執行檔：前次合併（X1-windows-mfprobe，`53397454`）。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。用暫時的 `HOME` 與 4 個 XDG 變數。
   - fe：首頁，第 6 秒滾輪往下 1 格。第 6.15 秒在卡片上點一下（`tap=400,650`）。
   - fd：首頁，第 6 秒往上拖曳 250 px（120 ms）放開。第 6.4 秒點一下（`tap=400,400`）。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（X1-windows-mfprobe 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 8 步：

| 測試 | 舊執行檔 | 新執行檔 |
|---|---|---|
| fe（滾輪慣性中點卡片） | `fling stop`，沒有開詳細頁。400 ms 後只有游標停留的卡片放大（`card open start`） | `fling stop src=wheel`，接著 `page=details open id=81023 kind=movie`，詳細頁 503 ms 準備好 |
| fd（拖曳慣性中點一下） | `fling stop`，沒有開詳細頁 | `fling stop src=drag`，沒有開詳細頁 |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 單元測試 | `tools/issue.py merge 437`（platform-merge） | `fling_click_wheel_opens_card`、`fling_click_wheel_details`、`fling_click_drag_only_stops`、`browse_scroll::tests::fling_origin` 都 ok。`fling_click_wheel_episode_after_align` 也 ok |
| 1. 實際操作 | 第 8 步 | 滾輪慣性中點選會開詳細頁，拖曳慣性中只停止 |
| 2. 既有斷言 | review | `wheel_inertia_stops` 的 1 個斷言照 REQ-UX-069 改了，review 已確認 |
| 3. 不新增服務請求 | review | 只改輸入處理與 log |
| 4. build、test、clippy | 同 1 | 都通過。合計 passed 1074＋27＝1101，failed 0（前次 1096）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-437.log` |
| 4. PR 的 Actions | `gh pr checks 437` | `linux` pass（6m21s），`windows` pass（5m0s） |
| 4. regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 20.84，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 1 | `MERGED PR #437` 為 `506c0495`，已 push main。作者都是 `wusung`。issue #434 已關閉 |
| 執行檔大小 | `stat` | 前次 31974032 bytes，改後 31974056 bytes |

## 其他

- qa 用滑鼠滾輪實測：滾輪後 1.5 秒內點卡片會開詳細頁，點播放鍵會開始播放。
- worktree `DEF-FLING-CLICK-design-221` 已刪除，分支保留。designer 的 scratchpad 沒有 build 產物。
