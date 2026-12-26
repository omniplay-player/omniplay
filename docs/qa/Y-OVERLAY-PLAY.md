# qa：Y-OVERLAY-PLAY（#1008，PR #1013）

- 日期：2026-12-26
- 版本：main 7a5416cd（release build，用 `git archive` 取出這個 commit 再 build）

## 1. 決定 222 播放檢查

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 | 影音資料 |
|---|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1154 | 0（0.00%） | 24965034 bytes |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1156 | 0（0.00%） | 19574637 bytes |

- 2 次都是 58.3 fps，沒有 `request failed`。
- 判定：通過。

## 2. 作者沒有測的項目（release build）

### 2.1 X11 與 Wayland 的全螢幕（假資料）

- 指令：`tools/headless.sh` 開 `browse --fake tests/fixtures/browse`，HOME 與 XDG 變數用暫時的目錄，設 `NFVIEW_UI_LAYOUT=1`。X11 再加 `NF_HEADLESS_X11=1`（XWayland）。
- 操作：YouTube 分頁的第 2 張卡片按 `Enter`。播放中依序按 `F`、`Esc`、`Q`。
- 截圖只在暫存目錄，看完已刪除。

| 項目 | X11 | Wayland |
|---|---|---|
| 平台 | `window decorations=client platform=x11` | `window decorations=client platform=wayland` |
| 開啟 | `player overlay open service=youtube`，`size=card rect=27,104,768x577` | 相同 |
| `F` | `overlay fullscreen=true via=F`，`size=fullscreen rect=0,0,1920x1080` | 相同 |
| 全螢幕截圖 | 1920×1080，影片填滿，沒有選片畫面 | 只看 log |
| `Esc` | `overlay fullscreen=false via=Esc`，`size=card rect=27,104,768x577` | 相同 |
| 退出後截圖 | 視窗回到 1280×720，展開卡在原本的位置，影片繼續播放（0:13） | 只看 log |
| `Q` | `player overlay close via=q` | 相同 |
| 畫格 | 384，丟幀 0（16.49 s） | 372，丟幀 0（16.00 s） |
| `player window` 的 log | 沒有 | 沒有 |
| 結束碼 | 0 | 0 |

### 2.2 真的影片與廣告（已登入）

- 指令：`tools/headless.sh` 開 `browse`（真的帳號），設 `NFVIEW_UI_LAYOUT=1`。
- 操作：搜尋 ykSHce1y3xQ，在結果按 `Enter`。播放中依序按 `F`、`Esc`、`Q`。
- 帳號在這部影片的觀看位置因此改變。

| 時間點 | log |
|---|---|
| 按 `Enter` | `player overlay open service=youtube`，`size=card rect=24,104,1152x793` |
| 片頭廣告 | `ad show n=1/1 skippable=false`，6.6 s 後 `ad stage over via=ended`。廣告 144 格，丟幀 0 |
| 正片 | `playing id=ykSHce1y3xQ ... start_ms=45` |
| `F` | `overlay fullscreen=true via=F`，`size=fullscreen rect=0,0,1920x1080` |
| `Esc` | `overlay fullscreen=false via=Esc`，`size=card rect=24,104,1152x793` |
| `Q` | `play end ... via=Q`，`player overlay close via=q` |
| 正片畫格 | 964，丟幀 0（40.65 s） |

- 整段沒有 `player window` 的 log，沒有錯誤。結束碼 0。
- 判定：通過。

## 3. CPU 與丟幀（#1008 驗收第 3 點）

量測中。
