# 測試報告：DEF-PLAY-OPENS-DETAIL

- **Issue／PR：** issue #402，PR #403（head `a5c19d97`）
- **Review：** PASS（issue #402 lead 留言）
- **合併 commit：** `0adb5188`（`tools/issue.py merge 403`）
- **版號線：** v0.6.0（pm 在 `bffb16df` 加進目標任務）
- **日期：** 2026-12-20

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md         |  18 +++-
 src/browse.rs         | 228 ++++++++++++++++++++++++++++++++++++++++++++++----
 src/browse_details.rs |  36 +++++++-
 src/browse_home.rs    |  71 ++++++++++------
```

主打區的「播放」與展開卡片的 ▶ 改成直接播放，不開詳細頁與選集清單（lead 決定 133，含 UX-CLICK-PLAY）。

- 詳細資料在背景讀取，不放進頁面堆疊。按下的那 1 格就顯示載入畫面（REQ-UX-070）。
- 展開卡片的圖和 ▶ 相同。圖下方的資訊區與 ⌄ 照舊開詳細頁。
- 詳細頁上方的圖和詳細頁的播放鍵相同。
- 取消、播完、開始失敗後回到首頁，卡片保持展開。
- 讀取失敗時開詳細頁，顯示錯誤與重試。

## 檢查程序

1. 合併前確認 PR head 是 `a5c19d97`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`bffb16df`）。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 403`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake` 7 次，重做 issue 的驗收。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。每個請求 500 ms。
   - 每次在 t=1.0 選設定檔。卡片是第 0 排第 1 張（影集 81145），t=3.0 滑鼠移到 `398,550` 展開。
   - 卡片的位置：▶ 是 `260,589`，圖是 `398,450`，資訊區是 `398,660`。主打片是電影 81005。
   - 播放中在 t=12 按 `Esc` 結束播放。
   - 載入中的截圖用 `magick` 逐像素量。「非底色」是任一色版 > 8 的像素，「色差」是每個像素最大色版減最小色版的最大值。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-LOADING 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步：

| 次 | 入口 | log（摘要） | 按下後 300 ms 的截圖 | 結束後 |
|---|---|---|---|---|
| a | 卡片 ▶（`tap`） | `loading show kind=play t=4.535`、`card play`、`play direct load`，同 1 格。`play request id=95145000 title=81145 direct=true`（5.552） | 只有轉圈圖示：非底色 720 像素，範圍 612,336..667,387，色差 0 | `license released`、`page=home back from play id=81145 top=0`、`focus row=0 col=0`。截圖是首頁，卡片仍展開 |
| b | 卡片的圖（`tap`） | `loading show kind=play`、`card picture id=81145`，同 1 格。`direct=true` | 同上：721 像素，色差 0 | 同 a |
| c | 卡片的資訊區 | `card open id=81145`、`page=details open id=81145 kind=show` | — | 照舊開詳細頁 |
| d | 主打區「播放」（`↑`、`Enter`） | `loading show kind=play t=3.500`、`billboard play id=81005`，同 1 格。`play request id=81005 title=81005 direct=true` | 同上：719 像素，色差 0 | `license released`、`page=home back from play id=81005 top=0` |
| e | 卡片 ▶，讀取中按 `Esc`（按下後 266 ms） | `loading hide reason=cancel t=4.814`、`play direct cancel id=81145` | — | 回到首頁。沒有 `play request` 與 `license request` |
| f | 卡片 ▶，加 `start-fail` | `loading hide reason=error t=5.585`、`play error ... (測試注入的啟動失敗。)` | — | `page=home back from play id=81145 top=0`。截圖是首頁，有「無法播放：」訊息，展開的卡片蓋住訊息的一部分 |
| g | 詳細頁上方的圖（`640,200`） | `details picture id=81145`、`play request id=95145000 title=81145`（和 a 的集 id 相同） | 同上：722 像素，色差 0 | `page=details back from play`（從詳細頁開始，照舊） |

判讀：

- 7 次的結束碼都是 0，`panic` 0 行，都正常結束（`quit via=Q`）。
- 直接播放的 a、b、d、e、f 都沒有 `page=details open` 行。
- 有播放的 a、b、d、g：`license request` 各 1 次，`license released` 各 1 次。
- 讀取失敗（`details` 讀取失敗）的情況引用 PR #403 的內文，platform 沒有重做。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 4 種入口、`direct=true`、`page=home back from play`、300 ms 截圖 | 第 7 步 a、b、d | 見上表。卡片 ▶ 的 `Tab`＋`Enter` 引用 PR #403 的內文，platform 沒有重做 |
| 2. 載入畫面從按下的那 1 格出現 | 第 7 步 a、b、d、e、f | `loading show` 和入口的 log 在同 1 格。讀取中 `Esc` 與開始失敗見上表 |
| 3. 卡片的圖與資訊區 | 第 7 步 b、c | 見上表 |
| 4. 詳細頁上方的圖 | 第 7 步 g | 播放的集 id 和播放鍵相同（`95145000`） |
| 5. 回到首頁時的狀態 | 第 7 步 a、f，單元測試 | 卡片仍展開，焦點 `row=0 col=0`。捲動位置與欄位的還原：`direct_play_card_show` 是 ok |
| 6. 最多 1 個 license，`Esc`、Ctrl-C 不變 | 第 7 步 | 見判讀。Ctrl-C 引用 PR，platform 沒有重做 |
| 單元測試 | `cargo test` | `direct_play_card_show`、`direct_play_picture_and_next`、`direct_play_cancel_and_failed`、`direct_play_loading_screen_and_esc`、`picture_plays` 都是 ok |
| 7. build、test、clippy | `tools/issue.py merge 403`（platform-merge） | 都通過。lib 915 passed，4 ignored，0 failed（前次 910）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-403.log` |
| PR 的 Actions | `gh pr checks 403` | `linux` pass（3m14s），`windows` pass（1m55s） |
| regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 13.80 |
| 合併與 push | 同條件 7 | `MERGED PR #403 (DEF-PLAY-OPENS-DETAIL) as 0adb5188; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31389968 bytes，改後 31408736 bytes |

## 其他

- qa：上表的入口用 `browse --fake` headless 實測，不需要帳號。Netflix 實測（卡片 ▶ 與主打區「播放」各 1 次）由 qa 執行。
- 開始失敗時，展開的卡片蓋住「無法播放：」訊息的一部分（f 的截圖）。這是原本的圖層順序，PR 沒有改，要不要改由 lead 決定。
- swe-205 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，只有暫時的 HOME 與截圖（84M），不用清理。
