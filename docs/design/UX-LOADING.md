# UX-LOADING：開始播放的載入畫面

需求：REQ-UX-070（`docs/requirements/ux-flow.md`）。lead 決定 132。issue #400。

本任務拿掉「準備播放… Esc：取消」小方框與「準備播放下一集…」畫面。開始播放時，視窗改成全視窗的載入畫面，到播放畫面的第 1 格出現為止。

網頁版的觀察（NF-OBS-NEXT 第 11 項）還沒有。本文件的版面是暫定版（決定 132）。觀察結果出來後，designer 改第 3 節的數值與第 1 格的過場。

## 1. 適用的開始方式

| 開始方式 | log 的 kind |
|---|---|
| 詳細頁的「播放」、`Enter`、點選集 | `play` |
| 展開卡片的播放 | `play` |
| E123 後的重試（G7-RETRY） | `play` |
| 換下一集（REQ-UX-035：倒數結束、「下一集」、`N`、選集面板、自然結束） | `next` |
| `omniplay play` 的 E123 重試（`src/ui.rs` 的 `Retrying`） | `play` |

換下一集與開始播放用同一個畫面。下列規則不變：

- REQ-UX-035 的其他規則：視窗與全螢幕狀態不變、`next transition` 的 log。
- `Esc` 取消、取消後最多 1 個 license（REQ-BRW-022、review N3 的 `Mode::Waiting`）。
- DEF-BROWSE-CTRLC 的 Ctrl-C 處理。
- 錯誤畫面的重試與返回。

## 2. 版面

- 載入畫面蓋住整個視窗，含頂端列。看不到後面的詳細頁、選集清單、展開的卡片。
- 底色：黑 rgb(0, 0, 0)，不透明。
- 中央 1 個轉圈圖示。沒有文字，沒有片名，沒有返回鍵。
- 按鍵說明只寫在 `docs/usage.md`。
- 視窗與全螢幕狀態不變。全螢幕開始，載入畫面就是全螢幕。

## 3. 轉圈圖示

| 項目 | 值 | 常數（`src/theme.rs` 的 `loading`） |
|---|---|---|
| 位置 | 視窗中央。圓心 = 視窗的中心點 | — |
| 外徑 | 56 px（邏輯像素） | `SPINNER_D` |
| 線寬 | 5 px | `SPINNER_STROKE` |
| 形狀 | 圓弧，長度 270° | `SPINNER_SWEEP` |
| 顏色 | 白 rgb(255, 255, 255) | `SPINNER` |
| 底色 | 黑 rgb(0, 0, 0) | `BG` |
| 動畫 | 順時針等速旋轉，1 圈 1 秒 | `SPINNER_TURN` |
| 重畫間隔 | 16 ms | `FRAME` |

- 顏色照 REQ-UX-050 與 REQ-STY-001：只用中性色。網頁版的品牌紅換成白色。
- 圓弧邊緣的抗鋸齒像素是白與黑的混色，R、G、B 相同，仍是中性色。
- 只有載入畫面在畫面上時才每 16 ms 重畫。載入畫面消失後，重畫規則照原本的規則。

## 4. 狀態

### 4.1 顯示（show）

| 時機 | log |
|---|---|
| 開始播放：`App::start_play`，含等待取消中的開始（`Mode::Waiting`） | `[ui] loading show kind=play` |
| E123 後的重試：`App::retry_play` | `[ui] loading show kind=play` |
| 換下一集：`App::transit_start` | `[ui] loading show kind=next` |
| 換下一集失敗後按「重試」 | `[ui] loading show kind=next` |

- 點下播放的同一格就畫載入畫面，蓋住這一格已經畫好的頁面。下一格起不畫頁面。
- 已經顯示時不再印 show。

### 4.2 隱藏（hide）的 3 種原因

| reason | 時機 |
|---|---|
| `frame` | 播放畫面的第 1 格出現（`Player` 的 `first frame`） |
| `cancel` | 載入中按 `Esc`、Ctrl-C、關閉視窗、換集畫面按「返回」。播放器在第 1 格之前關閉（`Esc`、返回鍵）也算 |
| `error` | 開始失敗（`play error`）、換集失敗、沒有服務的播放程式、播放器在第 1 格之前停在錯誤（E123、網路錯誤） |

- 開始的工作結束、播放器開啟時，載入畫面交給播放器。播放器在第 1 格之前只畫黑底與轉圈圖示，不畫控制列。第 1 格出現時印 `hide reason=frame`。
- 開始失敗時，載入畫面換成原本的錯誤畫面：詳細頁的 `無法播放：` 訊息，或換集畫面的錯誤與「重試」「返回」。
- log 只在 `NFVIEW_UI_LAYOUT=1` 時印。每行的最後加 `epoch=<Unix 秒>`。選片視窗印的行，在 `epoch=` 前再加 `t=<秒>`，和 `[browse] t=` 用同一個起點。播放器印的 `hide reason=frame` 只有 `epoch=`。

### 4.3 輸入

- 載入中只接受 `Esc`（取消）與 Ctrl-C。詳細頁、選集清單、卡片都不接受操作。撥動捲動（UX-FLICK-SCROLL）也不執行。
- 換集的載入中，`Esc` 照 REQ-UX-035 回到詳細頁。
- 播放器在第 1 格之前，按鍵照播放器原本的規則（`Esc` 返回）。

## 5. 程式

| 檔案 | 改動 |
|---|---|
| `src/theme.rs` | 新增 `loading` 模組（第 3 節的常數）。刪除小方框的 `STARTING_BG`、`FONT_STARTING`、`RADIUS_STARTING`、`STARTING_BOX` 與 `FONT_TRANSIT_NOTE` |
| `src/ui.rs` | 新增 `paint_loading`（黑底與轉圈圖示）。`Player::set_loading`：第 1 格之前畫轉圈圖示、不畫控制列，印 hide。`Retrying` 的開始階段改用 `paint_loading` |
| `src/browse.rs` | 開始階段不畫頁面，改畫 `paint_loading`。換集畫面在失敗前改畫 `paint_loading`。show 與 hide 的 log |
| `docs/usage.md` | 開始播放與換集的說明 |

## 6. 等觀察的項目

NF-OBS-NEXT 第 11 項（細項見 `handoff/UX-LOADING-sa.md`）的結果出來後，照觀察改：

- 轉圈圖示的大小、位置、動畫。
- 有沒有片名、返回鍵與文字。
- 到第 1 格的過場（淡入或直接切換）。
- 第 1 格之前的控制列。
