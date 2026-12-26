# qa：TD-OVERLAY-MENU-CLOSE（#1015，PR #1017）

- 日期：2026-12-27
- 版本：main 8b7baeb8（release build，用 `git archive` 取出這個 commit 再 build）

## 1. 決定 222 播放檢查

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 | 影音資料 |
|---|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1155 | 1（0.09%） | 24965034 bytes |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1156 | 1（0.09%） | 19574637 bytes |

- 2 次都是 58.3 fps，沒有 `request failed`。
- 判定：通過。

## 2. 選單開著時點展開卡外面

### 2.1 方法

- 指令：`tools/headless.sh ./omniplay browse --fake tests/fixtures/browse`。顯示是 1280×720。Wayland 與 X11 各跑 1 次。HOME 與 XDG 變數用暫時的目錄，設 `NFVIEW_UI_LAYOUT=1`。
- 用 `NFVIEW_UI_SCRIPT` 開 YouTube 分頁，按第 2 張卡片。展開卡打開，位置是 `rect=27,104,768x577`。
- 速度按鈕的位置從 `layout` 行取得：`speed=679,477..714,512`。
- 步驟：
  1. t=12.5 s 點速度按鈕（696,494），開速度選單。
  2. t=15 s 點展開卡外面的卡片區（1000,300）。
  3. t=18.5 s 再開速度選單。
  4. t=20 s 點展開卡外面的另一點（1000,600）。
  5. t=23 s 選單關著時點（1000,300），當對照。
- 截圖只在暫存目錄，看完已刪除。

### 2.2 結果

| 步驟 | 期望 | Wayland | X11 |
|---|---|---|---|
| 1 | 速度選單開啟 | `speed menu open`，目前 1 倍 | 相同 |
| 2 | 只關選單，不開其他影片 | `menu panel closed via=click-outside`，沒有 `youtube open` | 相同 |
| 3 | 速度選單開啟 | `speed menu open` | 相同 |
| 4 | 只關選單，不開其他影片 | `menu panel closed via=click-outside`，沒有 `youtube open` | 相同 |
| 5（對照） | 開點到的影片 | `youtube open video=vid-003`，`player overlay replace` | 相同 |

- 步驟 2 後的截圖：選單已關，展開卡仍在，影片繼續播放（時間從 0:02 到 0:05）。
- 從開啟到步驟 5，影片沒有暫停。Wayland 這段播了 288 格，丟幀 0。X11 播了 287 格，丟幀 0。
- 2 次的結束碼都是 0。結束時是 `player overlay close via=q`。

### 2.3 附註

- browse 的 `NFVIEW_UI_SCRIPT` 沒有 `menu=speed` 動作。這個動作只在播放器自己的腳本有效。在 browse 寫 `menu=speed` 不會開選單，所以改成點速度按鈕。這不是缺陷。

## 3. 判定

- 第 1 項：通過。
- 第 2 項：通過。
