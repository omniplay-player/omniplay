# Y-SCROLL-PARITY 驗收（#863，qa-p）

**qa-p：** FAIL

- 版本：`omniplay 0.24.0 (3fdce1f5)`，主 tree 的 `./target/release/omniplay`（`--version` 輸出相同）。
- 日期：2026-12-27
- 結論：REQ-YT-110、111、112 不通過。
  - 失敗：(1) 滾輪 1 格停下要 366.72 ms，條件是 200 ms。(2) 拖曳 10 px 放開後，頁面動畫回彈到頂端。(3) 有 2 次觀察到 `target` 在沒有輸入時改變。(4) 切到別頁再切回 YouTube 首頁時，捲動動畫重播。
  - 通過：滾輪 1 格的 `target` 是 120.00。方向鍵捲動在 198.77 ms 內停下，焦點卡片完整在畫面內，方向鍵沒有 `fling`。150 px 拖曳放開後有慣性，log 有 `drag` 與 `drag end`。切到別頁時 YouTube 的動畫停止。
- 未執行的條件：
  - 觀看頁左右 2 區的捲動（REQ-YT-110 的觀看頁、REQ-YT-111 (3)）：本次沒有開啟觀看頁。
  - 搜尋結果（REQ-YT-110、111 (2)）、播放清單的影片格：本次沒有操作到這 2 頁。
  - REQ-YT-112 (a)：觸發門檻沒有從 log 判定。
  - REQ-YT-112 (4)（撥動中按 `Enter`）：未執行。
  - REQ-UX-069 (9) 全螢幕、真實觸控板與觸控螢幕：要互動的 qa。
  - 200 ms 的低負載重測：本次沒有量測系統負載，數值只代表這台機器在本次執行的結果。
  - Netflix 失效列的 3 步：驗收條件沒有要求看 Netflix 失效列，所以沒有執行，也沒有建立那 2 個假登入檔。

## 指令與環境

- 格式：`tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='<腳本>' ./target/release/omniplay browse --fake tests/fixtures/browse`。`<work>` 是本次的 work 目錄。
- 每次執行都用暫時的設定目錄，沒有帳號。
- 進入 YouTube 首頁：`2:tap=630,40`。Netflix 的 profile 會自動選 #1，頂端列的 YouTube 位置在 x=596 到 667。
- 方向鍵要先按 `arrowright` 再按 `arrowdown`，見 REQ-YT-111 的觀察。
- 截圖檔名放在 `<work>` 下：`yt-home-wheel1.png`、`yt-home-wheel1-rerun.png`、`yt-home-keys3.png`、`yt-tab-switch-mid.png`、`yt-drag10.png`、`yt-drag-grid.png`。

## REQ-YT-110 捲動共用 `browse_scroll.rs`

### 滾輪 1 格（首頁）

- 指令：`2:tap=630,40;3:wheel=-1;4.5:shot=<work>/yt-home-wheel1.png;5:key=q`
- 觀察：
  - `[ui] scroll page pos=0.00 target=120.00 ms=0.00`
  - `pos=104.03 target=120.00 ms=200.08`
  - `pos=118.02 target=120.00 ms=283.51`
  - `pos=120.00 target=120.00 ms=366.72`
  - 重跑（`yt-home-wheel1-rerun.png`）：`ms=190.90` 時 `pos=101.11`，`ms=208.66` 時 `pos=106.45`，`ms=374.14` 才到 120.00。趨勢和首次相同。
- Netflix 首頁另一次執行（1 格滾輪，`browse` 的 Netflix 首頁）：`pos=120.00 target=120.00 ms=366.75`。YouTube 和 Netflix 用同一個動畫實作，數值一致。
- 判定：`target` 120 通過。「200 ms 內停下」不通過：200 ms 時還差約 16 px。
- 附註：`docs/usage.md` 第 4.12 節寫滾輪慣性（REQ-UX-099）1 格 0.4 秒內停下，這和 REQ-YT-110 的「200 ms、沒有慣性」衝突。要由 pm 裁定以哪一個為準。這不是 YouTube 獨有的問題。

### 滾輪 1 格後的第 2 次 `target` 改變（非預期）

- 同一腳本的重跑：`scroll page pos=120.00 target=120.00 ms=374.14`，接著 `scroll page pos=137.44 target=190.00 ms=16.40`。之後 `pos` 走到 190.00，`ms=183.93`。
- 時間約在腳本的 `wheel` 後 0.37 秒。輸入只有 1 次 `wheel`，log 沒有其他輸入。`layout youtube` 那行顯示 `items=12`，表示這時還沒有新的卡片。
- 判定：`target` 在沒有輸入時從 120 變成 190。REQ-YT-110 要求捲動只由輸入與載入觸發。不通過。原因沒有查出。

### 拖曳 10 px（首頁）

- 指令：`2:tap=630,40;3:drag=640,400,0,-10,100,0;4:drag=640,400,0,-150,300,0;6.5:shot=<work>/yt-drag-grid.png;7:key=q`
- 觀察：
  - `[ui] drag page t=3.088`。
  - `[ui] fling v=100 src=drag t=3.138`，`youtube drag end page pos=10.0 v=100 src=drag`。
  - 接著 `scroll page pos=9.61 target=0.00 ms=2.38`，`pos=0.00 target=0.00 ms=166.48`。頁面從 10 px 動畫回到頂端。
  - 沒有開啟卡片的 log。
- 判定：拖曳 10 px 超過 6 px 門檻，有 `drag` log，沒有開卡片，這部分通過。但速度 100 px/s 低於 200 px/s，不應該滑動；放開後的動畫回到頂端，等於回彈。REQ-UX-069 與 REQ-YT-110 都要求不滑動、不回彈。不通過。

### 拖曳 150 px（首頁）

- 觀察：`[ui] drag page t=4.038`，`drag end page pos=150.0 v=500 src=drag`。之後 `scroll page pos=150.00 target=400.00 ms=0.00`，到 `pos=400.00` 在 `ms=1466.55` 附近。
- 判定：拖曳與慣性的接線通過。停下的時間依 REQ-UX-069 的慣性處理，不套 REQ-YT-110 的 200 ms。

### 左側分類列的拖曳（觀察，不在 REQ-YT-110 的範圍）

- 在 x=150 拖曳時，頁面左側的分類列動了（`[ui] drag chips`，`pos=150.00 → 375.00`，`v=450`）。網格沒有動。REQ-YT-110 的範圍沒有分類列，只記錄。

### 切換頁面時動畫停止（REQ-YT-112 (e)）

- 指令：`2:tap=630,40;3:wheel=-1;3.1:tap=60,40;5:tap=630,40;6:shot=<work>/yt-tab-switch-mid.png;6.5:key=q`
- 觀察：
  - 在 `wheel` 的動畫中（3.106 秒）按頂端列的「首頁」。最後一行 YouTube 的 `scroll page` 是 `pos=60.69 target=120.00 ms=114.24`。
  - `youtube fling stop src=wheel`，然後 `youtube leave`。之後沒有 YouTube 的 `scroll page` 行。這部分通過。
  - 回到 YouTube（5.039 秒）：`scroll page pos=55.23 target=0.00 ms=15.82`，之後到 `pos=0.00 target=0.00 ms=182.49`。回到頁面時，捲動從 55 px 動畫回到 0。
- 判定：停止部分通過。回到頁面後動畫重播，不通過。`docs/usage.md` 第 4.12 節寫「換頁時直接跳到目標」，REQ-YT-112 (e) 寫「不重播動畫」。

## REQ-YT-111 方向鍵

### 方向鍵捲動（首頁）

- 指令：`2:tap=630,40;3:key=arrowright;3.5:key=arrowdown;4.5:key=arrowdown;5.5:key=arrowdown;6.5:key=arrowdown;8:shot=<work>/yt-home-keys3.png;8.5:key=q`
- 觀察：
  - `layout youtube ... focus=2`、`focus=4`、`focus=6`、`focus=8`，每次 `arrowdown` 都移動焦點。
  - `focus=6` 時 `scroll page pos=0.00 target=190.00 ms=0.00`，到 `pos=190.00 target=190.00 ms=198.77`。
  - `focus=8` 時 `target=380.00`，到 `pos=380.00 target=380.00 ms=199.84`。
  - 整段沒有 `fling` 行。
- 截圖 `yt-home-keys3.png`：焦點卡片（`focus=8`）在畫面內，完整可見。
- 判定：(1) 方向鍵的動畫在 200 ms 內停下，焦點卡片完整在畫面內，通過。(4) 沒有 `fling`，通過。
- 附註：`tap` 後直接按 `arrowdown` 沒有反應（2 次執行）。`arrowup` 後焦點到頂端列，再 `arrowdown` 時焦點不到網格。先按 `arrowright` 之後才有反應。這個焦點行為和現有頁面相同，REQ-YT-111 寫「不改」，本次不判定。

### 未執行

- (2) 搜尋結果：未執行。
- (3) 觀看頁展開留言後的下鍵：未執行。

## REQ-YT-112 與捲動的其他行為

| 項目 | 結果 | 依據 |
|---|---|---|
| (a) 載入下一頁用 `pos` 判斷 | 未判定 | `youtube request page=home more=true` 在 `pos` 約 217（`target` 400）時送出，觸發門檻沒有從 log 判定。 |
| (b) 下一頁加到下面時，`pos` 與 `target` 不變 | 不通過 | 方向鍵執行中 `more=true` 送出（`pos=253.87`，`target=380.00`），到達後 `target` 仍是 380，通過。但另外 2 次觀察到沒有輸入時 `target` 改變：滾輪重跑 120 → 190（`items=12`），拖曳 150 px 後 400 → 380（`items=20`，`end=1`）。 |
| (c) 上方列變黑用目前的位置 | 通過（附註） | 每次捲動開始的第 1 個畫格（`pos=0.00`）上方列就已經是 `bg=000000ff`；之後 `pos > 0` 的畫格都是黑。Netflix 的瀏覽頁也是同樣。附註：判斷的時機是 `target` 改變的瞬間，不是 `pos > 0`。 |
| (d) 拖曳超過 6 px 放開後不開卡片 | 通過（附註） | 10 px 拖曳後有 `drag` log，沒有開卡片的 log。但頁面回彈，見 REQ-YT-110。 |
| (e) 換頁或開播放頁時動畫停止 | 部分通過 | 停止：通過（見上）。回到頁面時不重播動畫：不通過。 |

## 判定整理

- REQ-YT-110：不通過。字面的 200 ms 不符；拖曳 10 px 後回彈；沒有輸入時 `target` 改變（2 次）。通過的部分：滾輪 `target` 120、拖曳 150 px 的慣性與 log。未執行：觀看頁 2 區、搜尋結果、播放清單。
- REQ-YT-111：(1)、(4) 通過；(2)、(3) 未執行。
- REQ-YT-112：(b)、(e) 不通過；(c)、(d) 通過（附註）；(a) 未判定；(4) 未執行。

## 附註

- 本次的數值都來自 `NFVIEW_UI_LAYOUT=1` 的 log。`[ui] scroll` 的 `ms` 是 log 的時間，不是牆上時鐘。
- 有幾次執行的 log 超過工具的輸出上限，無法完整讀回，所以只用到顯示在輸出中的行與截圖。被截掉的部分沒有納入判定。
- 目前的 `docs/usage.md` 寫 REQ-UX-099 已經有慣性。這會影響 REQ-YT-110 的 200 ms 條件的判定，請 pm 確認。
