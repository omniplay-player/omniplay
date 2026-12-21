# 測試報告：DEF-PLAY-DIRECT-EDGES

- **Issue／PR：** issue #404，PR #405（head `da2da049`）
- **Review：** PASS（issue #404 lead 留言）
- **合併 commit：** `67bebde0`（`tools/issue.py merge 405`）
- **版號線：** v0.6.0（pm 在 `405f1686` 加進目標任務）
- **日期：** 2026-12-20

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs                           |   8 +-
 src/browse_details.rs                   | 125 +++++++++++++++++++++++++++++++-
 src/browse_home.rs                      |  30 +++++---
 tests/fixtures/browse-noep/README.md    |  11 +++
 tests/fixtures/browse-noep/home-ux.json |   4 +
 tests/fixtures/browse-noep/home.json    |   9 +++
 tests/fixtures/browse-noep/titles.json  |  38 ++++++++++
```

修正 PR #403 review 的 N1～N3：

- N1：直接播放時，影集沒有可以播的集（季有 0 集，或沒有季），比照讀取失敗開詳細頁。選集區顯示「沒有可以播放的集數」。修正前，沒有季的影集會停在載入畫面。
- N3：通知改畫在 `Order::Tooltip` 圖層，在展開的卡片上方。卡片不收起。
- N2：補單元測試，點詳細頁上方圖片區上的按鈕不會開始播放。
- 新增假資料 `tests/fixtures/browse-noep/`：89601 第 1 季有 0 集，89602 沒有季，89603 是電影。

## 檢查程序

1. 合併前確認 PR head 是 `da2da049`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`405f1686`）。
3. 等 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 405`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake` 4 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - a、b 用 `tests/fixtures/browse-noep`，c、d 用 `tests/fixtures/browse`。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-PLAY-OPENS-DETAIL 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步：

| 次 | 腳本 | 結果 |
|---|---|---|
| a：N1，主打區「播放」，89601（季有 0 集） | `2:key=up;3:key=enter;5:shot` | `loading show kind=play t=3.002` → `episodes ready ... count=0` → `loading hide reason=error t=3.022` → `billboard play dropped id=89601: no episode to play` → `page=details open id=89601 (direct play failed)`。`play request` 0 行。截圖是詳細頁，選集區是「沒有可以播放的集數」 |
| b：N1，卡片 ▶，89602（沒有季） | `2:hover=396,550;4:tap=260,589;6:shot` | `loading show kind=play t=4.036` → `seasons count=0` → `loading hide reason=error t=4.052` → `dropped ... no episode to play` → `page=details open id=89602 (direct play failed)`。`play request` 0 行 |
| c：N3，卡片 ▶ 加 `start-fail` | `1:key=enter;2:start-fail;3:hover=631,550;5:tap=495,589;7:hover=631,550;8:shot` | `loading hide reason=error t=6.080`，`layout notice rect=496,652,287,40 text=無法播放：測試注入的啟動失敗。`，`page=home back from play id=81016`。截圖：卡片仍展開，通知完整畫在卡片上方 |
| d：對照，卡片 ▶ 正常播放 | `1.0:key=enter;3.0:hover=398,550;4.5:tap=260,589;12:key=escape;13.5:shot` | `play request ... direct=true`，`license request` 1 次，`license released` 1 次，`page=home back from play id=81145 top=0`。截圖是首頁，卡片仍展開 |

判讀：

- 4 次的結束碼都是 0，`panic` 0 行，都正常結束（`quit via=Q`）。
- c 的像素檢查：通知矩形內縮 3 px（281×34，9554 個像素）。全部是灰階，亮度最小 45，等於通知底色。比 45 暗或不是灰階的像素是 0 個，所以沒有卡片（底色 24）的像素。
- d 和 DEF-PLAY-OPENS-DETAIL 的結果相同。成功播完後，卡片狀態不受 N3 影響。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. N1 | 第 7 步 a、b，單元測試 | 見上表。`direct_play_no_episode`、`no_episodes_on_page` 都是 ok |
| 2. N3 | 第 7 步 c、d | 見上表與判讀。PR 選擇把通知畫在卡片上方，理由寫在 PR #405 |
| 3. N2 | `cargo test` | `buttons_on_picture_do_not_play` 是 ok |
| 4. build、test、clippy | `tools/issue.py merge 405`（platform-merge） | 都通過。lib 918 passed，4 ignored，0 failed（前次 915）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-405.log` |
| 4. PR 的 Actions | `gh pr checks 405` | `linux` pass（3m18s），`windows` pass（1m41s） |
| regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 46.86 |
| 合併與 push | 同條件 4 | `MERGED PR #405 (DEF-PLAY-DIRECT-EDGES) as 67bebde0; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31408736 bytes，改後 31407384 bytes |

## 其他

- qa：N1、N3 用 `browse --fake` headless 實測，不需要帳號。PR 請 qa 在 Netflix 確認開始失敗的通知也在卡片上方。
- 新的 `[ui] layout notice` 行沒有寫進 `docs/usage.md`（不在 Scope）。需要時由 lead 另派。
- swe-206 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
