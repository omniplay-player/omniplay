# 測試報告：UX-LOADING

- **Issue／PR：** issue #400，PR #401（head `d06a8db8`）
- **Review：** PASS（issue #400 lead 留言）
- **合併 commit：** `f317502e`（`tools/issue.py merge 401`）
- **版號線：** v0.6.0（pm 在 `540b219d` 加進目標任務）
- **日期：** 2026-12-20

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-LOADING.md |  99 ++++++++++++++++++++++++++++++++
 docs/usage.md             |  12 +++-
 src/browse.rs             | 140 +++++++++++++++++++++++++++++++++-------------
 src/theme.rs              |  37 ++++++++----
 src/ui.rs                 |  98 +++++++++++++++++++++++++++-----
```

開始播放時，詳細頁上方不再顯示「準備播放… Esc：取消」小方框，改成全視窗的載入畫面（lead 決定 132）。

- 載入畫面是黑底，中央 1 個白色圓弧轉圈圖示，沒有文字。
- 換下一集的「準備播放下一集…」畫面也換成同一個載入畫面。
- 播放器開啟後，第 1 格出現前也畫載入畫面，不畫控制列。
- `NFVIEW_UI_LAYOUT=1` 時，log 印 `[ui] loading show kind=<play|next>` 與 `[ui] loading hide reason=<frame|cancel|error>`。

## 檢查程序

1. 合併前確認 PR head 是 `d06a8db8`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`540b219d`）。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 401`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake` 6 次，重做 REQ-UX-070 的驗收 (1)～(6)。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。
   - 每次先用腳本開「接力測試影集」的詳細頁：`2:key=enter;4:key=slash;5:text=接力;7:key=enter;8:key=enter`。
   - 截圖用腳本的 `shot`，再用 `magick` 逐像素量。
   - 「非底色」是任一色版 > 8 的像素。
   - 「色差」是每個像素最大色版減最小色版的最大值。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-DIALOG-SPEED 的 PR #399 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步（腳本是開詳細頁之後的部分）：

| 驗收 | 腳本 | 結果 |
|---|---|---|
| (1) | `10:start-delay=3;10.5:key=enter;11:shot;12.5:shot` | `t=10.500 script key=enter` 與 `loading show kind=play t=10.500` 在同 1 格（0 ms）。2 張截圖都是 1280×720，非底色 723～724 像素，範圍 612,332..667,387，色差 0。沒有詳細頁的元件、小方框與文字 |
| (2) | 同 (1) | `first frame` 與 `loading hide reason=frame` 的 epoch 相同（1797774663.371），在 show 之後 |
| (3) | `10:start-delay=3;10.5:key=enter;11.5:key=escape;12.5:shot;13:key=enter` | `t=11.505 play cancel ... via=Esc` 與 `loading hide reason=cancel t=11.505` 在同 1 格。12.5 的截圖是詳細頁。13.001 再播放：`loading show kind=play`，`license request` 只有 1 次（13.598），結束時 `license released` 1 次 |
| (4) | `10:start-fail;10.5:key=enter;11.5:shot` | `loading hide reason=error t=10.505`，`play error ... (測試注入的啟動失敗。)`。截圖是詳細頁加「無法播放：測試注入的啟動失敗。」。再按播放就重試，`Esc` 返回 |
| (5) 全螢幕 | `9:fullscreen=on;10:start-delay=3;10.5:key=enter;11.5:shot;17:shot` | 載入截圖 1920×1080，範圍 933,512..987,567，色差 0。播放器 `fullscreen=true`，播放截圖 1920×1080 |
| (5) 視窗 | 同 (1)，另加 `17:shot` | 載入與播放截圖都是 1280×720 |
| (6) 全螢幕 | `10:key=enter;13:key=f;17:start-delay=3;18:key=n;19:shot;20:shot` | `next transition start ... fullscreen=true` 與 `loading show kind=next` 在同 1 格（18.008）。2 張截圖 1920×1080，非底色 723 像素，範圍 932,512..986,567，色差 0。`next transition end ... ms=3550 details_draws=0 list_draws=0`，之後 `hide reason=frame` |
| (6) 視窗 | 同上，沒有 `key=f` | `loading show kind=next t=18.008`。2 張截圖 1280×720，非底色 719 像素，範圍 612,332..666,387，色差 0，和 (1) 相同。`next transition end ... ms=3634`，之後 `hide reason=frame` |

判讀：

- 6 次的結束碼都是 0，`panic` 0 行，都正常結束（`quit via=Q`）。
- 載入中的 7 張截圖只有轉圈圖示：非底色在 56×56 px 的範圍內，色差 0（中性色）。截圖中沒有集名與「準備播放下一集…」。
- (3) 第 1 次開始在 `start-delay` 期間取消，沒有送 `license request`。整次只有 1 個 license。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. REQ-UX-070 (1)～(6) | 第 7 步 | 見上表 |
| 1. (7) | — | 等網頁版的觀察，本次不做 |
| 2. 開始播放的流程不變 | 第 7 步 (3)、(4)，引用 PR #401 的內文 | `Esc` 取消、取消後 1 個 license、錯誤後重試與返回都通過。DEF-BROWSE-CTRLC 的 Ctrl-C 引用 PR，platform 沒有重做 |
| 單元測試 | `cargo test` | `start_flag_failed_start`、`start_flag_cancel_then_join`、`transit_fail_and_back` 都是 ok。PR 沒有改測試字串 |
| build、test、clippy | `tools/issue.py merge 401`（platform-merge） | 都通過。lib 910 passed，4 ignored，0 failed（前次 910）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-401.log` |
| PR 的 Actions | `gh pr checks 401` | `linux` pass（3m16s），`windows` pass（1m44s） |
| regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 29.25 |
| 合併與 push | 同 build 那一列 | `MERGED PR #401 (UX-LOADING) as f317502e; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31373888 bytes，改後 31389968 bytes |

## 其他

- qa：REQ-UX-070 (1)～(6) 用 `browse --fake` headless 實測，不需要帳號。(8) 用 Netflix 實測，由 qa 執行。
- PR 列出 Scope 外還寫「準備播放…」的註解：`src/interrupt.rs` 第 7、117 行，`src/bin/omniplay/commands/play.rs` 第 21 行。只是註解，要不要改由 lead 決定。
- design-204 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
