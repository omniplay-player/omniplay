# qa：TD-MENU-CLOSE-ON-RESIZE（#1027，PR #1029）

- 日期：2026-12-27
- 版本：main bb178868（release build，用 `git archive` 取出這個 commit 再 build）
- 範圍：REQ-UX-073 (5c)，右鍵選單開著時視窗大小改變就關閉。另外照 review 的建議，加測 1 次播放畫面的選單。

## 1. 方法

- 指令：`tools/headless.sh ./omniplay browse --fake tests/fixtures/browse`。每次用新的暫時 `HOME` 與 `XDG_*`，設 `NFVIEW_UI_LAYOUT=1`。
- 用 `NFVIEW_UI_SCRIPT` 的 `rtap=` 開選單，`size=` 改視窗大小。
- Wayland 與 X11 各跑 1 次。只看 log，沒有截圖。
- 附帶的決定 222 播放檢查：已登入 1157 格（丟幀 1），未登入 1151 格（丟幀 2），結束碼都是 0。

## 2. 選單頁（卡片的選單）

| 步驟 | 動作 | 期望 | Wayland | X11 |
|---|---|---|---|---|
| 1 | 卡片 `rtap=150,550`，等 3 s | 開選單，不關閉 | `context open at=card`，`window=1280,720` | 相同 |
| 2 | `size=1600,900` | 關閉，`reason=resize` | `context close reason=resize` | 相同 |
| 3 | 再開選單，等 4 s，按 `Esc` | 大小不變時不關閉 | `window=1600,900`，4 s 後 `reason=esc` | 相同 |
| 4（對照） | 選單關著時 `size=1280,720` | 沒有 `context` 行 | 沒有 | 相同 |
| 5 | 再開選單，只改高度 `size=1280,800` | 關閉，`reason=resize` | `context close reason=resize` | 相同 |

## 3. 播放畫面的選單（review 建議）

- 假資料的 Netflix 片只播約 2.4 s 就進入播完畫面。播完畫面不開右鍵選單，所以改用 YouTube 分頁的展開卡播放器（Sintel，約 14 s）。展開卡和播放畫面用同一個播放器與同一個選單元件。
- 步驟：開 YouTube 分頁，第 2 張卡片在展開卡播放，畫面出現後在影片上 `rtap=400,250`。

| 步驟 | 動作 | 期望 | Wayland | X11 |
|---|---|---|---|---|
| 1 | 影片上 `rtap=400,250` | 開選單 | `context open at=player items=pause,tracks,fullscreen,back` | 相同 |
| 2 | `size=1600,900` | 關閉，`reason=resize` | `context close reason=resize`，影片的位置改成 `34,170,960,409` | 相同 |
| 3 | 再開選單，按 `Esc` | 大小不變時不關閉 | `window=960,540`，`reason=esc` | 相同 |

- 播放沒有中斷，沒有 `pause via=` 行。Wayland 播了 323 格（丟幀 1），X11 播了 322 格（丟幀 3）。
- Wayland 的第 1 輪在載入畫面還沒消失時按右鍵，沒有開選單。這符合「載入畫面不開選單」的規則。第 2 輪改在畫面出現後按，上表是第 2 輪的結果。
- 所有次的結束碼都是 0。

## 4. 判定

- REQ-UX-073 (5c)：通過。選單頁與播放器的選單在視窗大小改變時都關閉，log 是 `context close reason=resize`。大小不變時選單留著。
