# qa：Y-POPUP-PLAY（#976，PR #985）

- 日期：2026-12-26
- 版本：
  - 決定 222 與 CPU：main c1ffc68c（release build）。
  - REQ-YT-140～144 實測：main 5f048318（release build，含 #985 與之後的修正）。
- 方法：`tools/headless.sh` 開 `omniplay browse`。判斷依據是 log（`NFVIEW_UI_LAYOUT=1`），真實畫面不截圖。

## 1. 決定 222 播放檢查（c1ffc68c）

| 模式 | 結束碼 | 畫格 | 丟幀 |
|---|---|---|---|
| 已登入 | 0 | 1120 | 38（3.28%） |
| 未登入 | 0 | 1149 | 6（0.52%） |

判定：通過。

## 2. REQ-YT-140～144 實測

| REQ | 操作 | log | 結果 |
|---|---|---|---|
| 140 首頁 | 已登入，YouTube 首頁按右方向鍵再按 Enter，開觀看頁，按 Enter 播放 | `player window open service=youtube`，片頭廣告後播正片（t_Efv3Mbv_U） | 通過 |
| 140 搜尋結果 | 未登入，搜尋 TvNYRR_Q-ow 的片名，開觀看頁，按 Enter 播放 | `player window open service=youtube`，4 次都開了播放視窗 | 通過 |
| 140 推薦清單 | 未登入，播放中在選片視窗按右方向鍵選推薦的影片（CdKnFPRs8Xs），開觀看頁再按 Enter | 播放視窗換成新影片 | 通過 |
| 140 捲動位置 | 開播前後看選片視窗的版面 log | 開播前與開播後都是 `scroll=0`，沒有改變 | 通過 |
| 141 大小 | 播放視窗改成 900×600，關閉，再播 1 次 | `window save screen=player state=normal size=900x600 pos=-`，下次 `window restore ... size=900x600 pos=-` | 通過 |
| 142 (1) | 按 `F` 進入全螢幕，再按 `Esc` | `fullscreen=true via=F`，接著 `fullscreen=false via=Esc`，播放繼續 | 通過 |
| 142 (2) | 一般視窗連按 3 次 `Esc` | 播放視窗仍在，之後按 `Q` 才結束 | 通過 |
| 142 (4) | `Q`、`Backspace`、視窗管理員關閉、× 各 1 次 | `player window close via=q`、`via=backspace`、`via=wm`、`via=x`，選片視窗仍在 | 通過 |
| 143 | 播放中在選片視窗選另一部 | `play end ... via=replace`，接著 `player window replace service=youtube`，沒有第 2 行 `player window open` | 通過 |
| 144 | 播放中在選片視窗捲動 3 格再捲回，按空白鍵 | 捲動位置 0 → 246 → 0。播放中 41.03 s 畫了 1216 個畫格，丟幀 0。沒有暫停的 log | 通過 |

- 第 1 次試跑時，播放還在載入（約 15 s），腳本就按了 `Esc`。log 是 `play cancel ... via=Esc`，`player window close via=esc`。這符合 REQ-YT-142 (f)：載入畫面的 `Esc` 關閉播放視窗。
- 首頁的那次是已登入播放，會改變帳號在 t_Efv3Mbv_U 的觀看位置。播放前不知道會選到哪一部，所以沒有記下原本的位置。
- 首頁第 1 次試跑時，按下方向鍵 2 次後換到「播放清單」頁，用點選也沒有點到卡片。改成按右方向鍵後才選到卡片。

## 3. CPU 與丟幀（驗收第 5 點）

- 方法：`browse --fake tests/fixtures/browse` 開 vid-001 播放，用 `tools/measure.sh` 量 20 s。
- 目前可用的回合（lowload=1）：合併前 4df05eac 平均 28.1%（28.8、27.4），合併後 c1ffc68c 30.0%（1 回合）。多 1.9 個百分點（+6.8%），在上限 15% 以內。丟幀都是 0。
- 還有 3 回合等低負載時量，量完補上判定。
