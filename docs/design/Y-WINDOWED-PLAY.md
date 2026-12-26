# Y-WINDOWED-PLAY：YouTube 播放開在一般視窗

需求：REQ-YT-120～122（`docs/requirements/multi-service.md`）。issue #889。

本文件定 YouTube 播放視窗的狀態、按鍵與記錄。只改 YouTube。Netflix 與 Disney+ 不變。

## 1. 版面

播放畫面的元件、位置與尺寸照 `docs/design/UX-STYLE-PLAYER.md`。一般視窗與全螢幕用同一套版面。不加新按鈕。

| 元件 | YouTube | Netflix、Disney+ |
|---|---|---|
| 返回按鈕（左上角）的提示文字 | 「返回（Q）」 | 「返回（Esc、Q）」 |
| 全螢幕按鈕的提示文字 | 「全螢幕（F）」、「離開全螢幕（F、Esc）」 | 相同 |

提示文字不寫 `Backspace`。REQ-YT-121 規定只寫 `Q`。

## 2. 開啟時的視窗狀態

載入畫面與播放畫面用同一個狀態。

| `settings.json` 的 `window.player` | YouTube 開啟的狀態 | 大小 |
|---|---|---|
| `normal` | 一般 | `player` 的 `w`、`h` |
| `maximized` | 最大化 | — |
| `fullscreen` | 一般 | `player` 的 `w`、`h` |
| 沒有 | 一般 | `browse` 的 `w`、`h` |

選片畫面的狀態不影響這個表。播放結束或取消後，視窗回到選片畫面記住的狀態。

## 3. 按鍵

| 狀態 | `Esc` | `Q`、`Backspace`、返回按鈕 |
|---|---|---|
| 右鍵選單開著 | 關閉選單 | 照右鍵選單的規則 |
| 選單或面板開著（一般視窗、全螢幕） | 關閉選單，視窗狀態不變 | 結束播放 |
| 全螢幕 | 回到一般視窗 | 離開全螢幕，結束播放 |
| 一般視窗，播放或暫停中 | 不做事 | 結束播放 |
| 載入畫面（第 1 格以前） | 取消開始播放（REQ-UX-070） | 播放器開啟後，`Q`、`Backspace` 取消 |
| 錯誤畫面 | 返回 | 返回 |
| 播完畫面 | 照 REQ-UX-034，不變 | 照 REQ-UX-034，不變 |

- 錯誤畫面沒有返回按鈕，而且播放已經停止。所以 `Esc` 保留「返回」。
- 文字輸入框有焦點時，`Backspace` 刪字，不結束播放。
- Netflix 與 Disney+ 在全螢幕開著選單時，`Esc` 先離開全螢幕。這個順序不變。

## 4. 視窗狀態的記錄

YouTube 用 `window.player` 這組欄位，不另開欄位。

| 使用者在 YouTube 播放時的動作 | 寫入 `window.player` |
|---|---|
| 改大小或位置 | `w`、`h`、`x`、`y`。停止變動 1 秒後寫 1 次 |
| 切換全螢幕 | 不寫 |
| 最大化或還原 | `state` 寫 `maximized` 或 `normal` |

- `state` 是 `fullscreen` 時，YouTube 不改 `state`。所以 Netflix 與 Disney+ 仍開在全螢幕。這時 YouTube 的最大化不會記住。
- 離開全螢幕後，視窗可能短時間還是全螢幕的大小。程式等視窗回到原本的大小，才開始記錄。
- Wayland 的視窗在全螢幕或最大化時，winit 不接受改大小的要求。視窗回到一般狀態後，程式再要求 1 次大小。這個修正也用在其他畫面的切換（REQ-UX-096）。
- Wayland 不提供視窗矩形（egui 的 `inner_rect` 是空值）。以前程式因此不記錄改過的大小。現在改用內容的大小。這個修正也用在選片畫面與其他服務的播放（REQ-UX-096、097）。
- 設了 `OMNIPLAY_WINDOW_SIZE` 時，程式不記錄也不切換視窗狀態（REQ-UX-096）。這時 YouTube 沿用選片畫面的狀態。

log：`[ui] window restore screen=player state=<normal 或 maximized> service=youtube size=<寬>x<高> pos=<x>,<y 或 -> source=settings`。沒有 `window.player` 時也印 `source=settings`。

## 5. 要改的檔

| 檔案 | 改動 |
|---|---|
| `src/window_state.rs` | `Which::YouTube`：開啟的狀態、全螢幕不記錄、log。Wayland 的大小記錄與再要求 1 次大小 |
| `src/browse.rs` | `window_screen()` 判斷目前的畫面。播放器開啟時呼叫 `Player::set_windowed` |
| `src/ui.rs` | `Esc` 與 `Backspace` |
| `src/player_menu.rs` | 全螢幕時 `Esc` 先關選單 |
| `src/player_bar.rs` | 返回按鈕的提示文字 |
| `src/bin/omniplay/commands/browse.rs` | `--fake` 的 YouTube 影片播放 Sintel（公開測試內容），給本機截圖與 qa 用 |
| `docs/usage.md` | 按鍵、視窗狀態、`--fake` |

## 6. 測試

單元測試：

- `window_state::tests::youtube_*`：REQ-YT-120 (1)～(3)、REQ-YT-122 (1)、(2)。
- `ui::tests::youtube_*`、`other_services_keep_esc`：REQ-YT-121 (1)～(5)、(6b)、(7)。
- `player_bar::tests::back_tip_keys`：REQ-YT-121 (6)。
- `browse::tests::youtube_play_has_its_own_window_screen`：從載入畫面起用 YouTube 的規則。

畫面：用 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`，HOME 與 XDG 變數用暫時的目錄。

| 一般視窗（1280×720） | 全螢幕（1920×1080，縮圖） |
|---|---|
| ![一般視窗](Y-WINDOWED-PLAY/window.png) | ![全螢幕](Y-WINDOWED-PLAY/fullscreen.png) |
