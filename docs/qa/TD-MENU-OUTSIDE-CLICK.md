# qa：TD-MENU-OUTSIDE-CLICK（#1018，PR #1020）

- 日期：2026-12-27
- 版本：main ed0ba06d（release build，用 `git archive` 取出這個 commit 再 build）

## 1. 決定 222 播放檢查

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 | 影音資料 |
|---|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1154 | 1（0.09%） | 19574637 bytes |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1150 | 1（0.09%） | 19574637 bytes |

- 2 次都是 58.3 fps，沒有 `request failed`。
- 判定：通過。

## 2. 右鍵選單開著時按選單外面

### 2.1 方法

- 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令加 `tools/headless.sh`，視窗 1280×720。設 `NFVIEW_UI_LAYOUT=1`，用 `NFVIEW_UI_SCRIPT` 的 `tap=` 與 `rtap=` 按滑鼠。
- 選單頁：`browse --fake tests/fixtures/browse`。播放器：`test-play 20`（Sintel）。
- Wayland 與 X11 各跑 1 次。
- 沒有截圖，只看 log。

### 2.2 選單頁（`browse --fake`）

| 步驟 | 動作 | 期望 | Wayland | X11 |
|---|---|---|---|---|
| 1 | 第 1 張卡片 `rtap=150,550` | 開選單 | `context open at=card` | 相同 |
| 2 | 左鍵點第 2 張卡片 `tap=400,550` | 只關選單 | `close reason=outside`，沒有詳細頁，沒有播放 | 相同 |
| 3 | 再開選單，右鍵按第 2 張卡片 `rtap=400,550` | 只關選單，不開新選單 | `close reason=outside`，之後沒有 `context open` | 相同 |
| 4（對照） | 選單關著時 `tap=400,550` | 照常開啟 | `page=details ready`、`play request ... direct=true` | 相同 |
| 5 | 再開選單，按標題列的 ×（`tap=1211,40`） | 關選單，按鈕第 1 下就作用 | `close reason=outside`，接著 `nav=close via=click`，結束碼 0 | 相同 |

- 步驟 2、3 之後，Wayland 有 `card open start ... wait_ms=416` 與 `card open full`。這是滑鼠停在卡片上的展開，和點按無關。對照的步驟 4 才有 `page=details` 與 `play request`。

### 2.3 播放器（`test-play`）

| 步驟 | 動作 | 期望 | Wayland | X11 |
|---|---|---|---|---|
| 1 | 畫面 `rtap=400,200` | 開選單 | `context open at=player` | 相同 |
| 2 | 左鍵點畫面 `tap=900,400` | 只關選單，不暫停 | `close reason=outside`，沒有 `pause via=` | 相同 |
| 3 | 再開選單，右鍵按 `rtap=1000,100` | 只關選單，不開新選單 | `close reason=outside`，之後沒有 `context open` | 相同 |
| 4 | 再開選單，點播放鍵 `tap=42,668` | 只關選單，不暫停 | `close reason=outside`，沒有 `pause via=` 或 `play via=` | 相同 |
| 5（對照） | 選單關著時 `tap=900,400` | 暫停 | `pause via=click` | 相同 |

- 2 次的結束碼都是 0，結束時是 `quit via=Q`。
- 附註：第 1 輪的步驟 2 點在 `400,200`。這個點是選單的左上角，在選單裡面，所以沒有關閉。這是 qa 選錯位置，不是缺陷。第 2 輪改點 `900,400`，上表是第 2 輪的結果。

## 3. 判定

- 第 1 項：通過。
- 第 2 項：通過。選單頁與播放器在選單外按左鍵或右鍵，都只關選單，不觸發下面的卡片、播放鍵或畫面，也不開新選單。
