# DEF-YT-HALT-ALIGN 驗收（#1150，qa-p）

**qa-p：** PASS

- 版本：omniplay 0.25.0 (cacd011e)，主 tree 的 `./target/release/omniplay`
- 日期：2026-12-27
- 結論：#1150 的驗收條件 1 到 4 都有指令輸出，全部通過。條件 3 的截圖是動畫中途的畫面，停住時的列間截圖沒有取得（見未執行的條件）。#863 的條件 1（切回頁面沒有動畫）通過，依據是條件 1 與 2 的 log。
- 未執行的條件：
  - 停住時的列間截圖：本次只有動畫中途（pos 約 61 到 73）的截圖。新的 `halt` 停住時會到列或目標，沒有停在列間的狀態可以截。
  - Netflix 失效列文字（`NFVIEW_FAKE_AUTH_EXPIRED` 的 3 步）：驗收條件沒有要求，未執行。
  - 搜尋頁、非首頁的 pane、觀看頁、`take_play` 路徑（開播放器時的 `halt`）：未執行。
  - 拖曳與方向鍵動畫途中離開：未執行。
  - `cargo test` 的單元測試：本 qa 不跑 cargo，未執行。CI 結果見 review（PR #1164）。
  - 真實的瀏覽器、帳號、使用者桌面：未執行（要互動的 qa）。

## 指令與環境

- 格式：`tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='<腳本>' ./target/release/omniplay browse --fake tests/fixtures/browse`。
- 進入 YouTube 首頁：`4:tap=631,40`。版面 log 的頂端列是 `youtube@596,18,71,44`，中心是 631,40。
- 回到 Netflix 首頁：`tap=80,40`（頂端列 `home@48,18,64,44`）。
- 指向頁面：`move=640,400` 後再送滾輪或按鍵。
- 設定目錄在連續執行之間保留了 profile 的選擇（第 2 次起 log 是 `profile service=netflix remembered #1`，不再出現選單）。這不影響判定。
- 探測用的執行（用來找座標與名稱）不列入判定。

## 條件 1：首頁滾輪 1 格，動畫途中切到別頁，再回首頁

- 指令：`4:tap=631,40;5:move=640,400;5.5:wheel=-1;5.56:tap=80,40;7:tap=631,40;9:shot=<work>/run1-after-return.png;11:key=q`
- 只執行 1 次。
- 觀察（節錄）：
  - `[browse] t=5.500 script wheel=-1`
  - `[ui] scroll page pos=0.00 target=120.00 ms=0.00`
  - `[ui] scroll page pos=21.26 target=120.00 ms=66.56`
  - `[ui] scroll page pos=35.42 target=120.00 ms=83.22`
  - `[browse] t=5.609 youtube fling stop src=wheel`
  - `[browse] t=5.626 nav=home via=click`
  - `[ui] youtube halt rest pos=49.55 to=0.00`
  - `[browse] t=5.626 youtube leave`
  - `[browse] t=5.626 page=home top`
  - halt 之後到結束（t=11.0）沒有 `scroll page` 行。
  - 回到 YouTube（t=7.043）的版面：`scroll=0`，沒有 `scroll page` 行。
  - 截圖 `run1-after-return.png` 是回到首頁後的頂端。
- 結果：通過。動畫在 5.56 s 離開，停在 0.00（`to=0.00`，列 0）。之後 4 秒以上位置沒有改變，沒有動畫。
- 附註：`scroll page` 行不是每一格都印。halt 時的 `pos=49.55` 大於最後印出的 `pos=35.42`，中間幾格沒有印。

## 條件 2：對齊動畫途中切頁再回來

本次執行了 3 種情形，全部記錄：

### 2a. 對齊動畫中離開（主要驗收）

- 指令：`4:tap=631,40;5:move=640,400;5.5:wheel=-1;6.04:tap=80,40;8:tap=631,40;10:shot=<work>/run4-after-return.png;12:key=q`
- 只執行 1 次。離開時間 6.04 s 是為了落在對齊動畫中。
- 觀察（節錄）：
  - `[ui] scroll page pos=120.00 target=120.00 ms=364.74`（滾輪停在 120）
  - `[ui] scroll page pos=122.85 target=190.00 ms=2.48`（自動對齊到列 1，target 190）
  - `[ui] scroll page pos=152.13 target=190.00 ms=33.33`
  - `[browse] t=6.051 script tap=80,40`
  - `[ui] scroll page pos=179.10 target=190.00 ms=83.17`
  - `[browse] t=6.101 nav=home via=click`
  - `[ui] youtube halt rest pos=183.81 to=190.00`
  - `[browse] t=6.101 youtube leave`
  - `[browse] t=6.101 page=home top`
  - 之後到結束（t=12.0）沒有 `scroll page` 行。
  - 回到 YouTube（t=8.035）：`scroll=0`，沒有 `scroll page` 行。
  - 截圖 `run4-after-return.png` 是回到首頁後的頂端。
- 結果：通過。對齊動畫在 pos 約 183 到 184（target 190）離開，`halt` 跳到目標 190.00，`anim.jump`，沒有動畫。之後沒有 `scroll page` 行。

### 2b. 按 Page Down 的動畫中離開（不是對齊，補充）

- 指令：`4:tap=631,40;5:move=640,400;5.5:key=pagedown;5.56:tap=80,40;7:tap=631,40;9:shot=<work>/run2-after-return.png;11:key=q`
- 只執行 1 次。
- 觀察（節錄）：
  - `[ui] scroll page pos=0.00 target=500.00 ms=0.00`
  - `[ui] scroll page pos=33.36 target=500.00 ms=78.59`
  - `[browse] t=5.596 youtube fling stop src=wheel`
  - `[ui] youtube halt rest pos=54.43 to=0.00`
  - `[browse] t=5.612 youtube leave`
  - 回到 YouTube（t=7.046）：`focus=6 scroll=0`，沒有 `scroll page` 行。
- 結果：通過。`aligning` 是 false，`halt` 跳到 `rest(pos)` = 0.00，不是按鍵的目標 500。之後沒有動畫。

### 2c. 對齊動畫已做完之後離開（對照）

- 指令：`4:tap=631,40;5:move=640,400;5.5:wheel=-1;6.15:tap=80,40;8:tap=631,40;10:shot=<work>/run3-after-return.png;12:key=q`
- 只執行 1 次。
- 觀察：`scroll page pos=190.00 target=190.00 ms=183.04` 在離開之前就已出現。`nav=home` 在 t=6.216。沒有 `youtube halt` 行。回到 YouTube 後沒有 `scroll page` 行。
- 結果：通過。位置已在目標，`halt` 沒有輸出（`to == at`），沒有動畫。

## 條件 3：截圖，卡片格的上緣在 2 列之間

- 指令：`4:tap=631,40;5:move=640,400;5.5:wheel=-1;5.62:shot=<work>/run5-between-rows.png;7:key=q`
- 只執行 1 次。截圖時的 log：`[browse] t=5.635 script shot=...`，之前是 `scroll page pos=61.56 target=120.00 ms=115.43`，之後是 `pos=72.99`。截圖時 pos 約 61 到 73，目標 120。
- 截圖 `run5-between-rows.png` 的觀察：卡片格的上緣落在列的位置之間，第 1 列的卡片被往上推出畫面，第 2 列的上緣在 y 約 223。
- 結果：通過（動畫中途的畫面）。停住時的列間截圖未取得，見未執行的條件。

## 條件 4：#863 條件 1，切回頁面沒有動畫

依據：條件 1、2a、2b、2c 的 log。每一次回到 YouTube 首頁時：

- 回來之後沒有 `[ui] scroll page` 行。
- 回來時的版面是 `scroll=0`。
- #863 的 qa-p 記錄是從離開時的 55.23 動畫回到 0。本次離開點接近的情形（條件 1 的 `pos=49.55`，2b 的 `pos=54.43`）回來時都沒有動畫。

結果：通過。

## 其他觀察（不列入判定）

- 回到 YouTube 首頁時，頁面都在頂端（`scroll=0`），`page=home top` 是離開時的 log。halt 停住的位置（例如 190.00）沒有保留到回來之後。這是既有的離開行為，本次沒有判定。
- 滾輪 1 格停下的時間約 366 ms，和 #863 的觀察一致。
