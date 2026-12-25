# Y-QUALITY-MENU：播放器的畫質選單

需求：REQ-YT-091（`docs/requirements/multi-service.md`）。issue #782，lead 決定 207。

本文件只寫選單的版面與互動。換畫質的邏輯（`Player::pick_quality`、重載影片軌）由 swe 在 PR #830 做完，選單只呼叫它。

## 1. 形式

沿用速度選單（UX-SPEED）的做法：控制列有 1 個按鈕，按鈕上方開 1 欄清單。不加進音軌與字幕面板，因為面板是 2 欄，畫質是另一類設定。

| 項目 | 規格 |
|---|---|
| 按鈕 | 名稱 `quality`，在速度鈕和音軌與字幕鈕之間。提示文字「畫質（H）」 |
| 圖示 | 圓角框內寫「HD」。不用任何服務的圖示 |
| 出現條件 | `Player::quality_choices()` 有 2 項以上。只有 1 項沒有可選的，不出現按鈕，`H` 也不動作 |
| 清單 | 標題「畫質」，第 1 項「自動」，之後是各解析度，由高到低，寫成 `1080p` |
| 目前項 | 項目前面有「✓ 」。開始是「自動」。換下一部影片是新的 `Player`，所以回到「自動」 |
| 寬度、高度、顏色、圓角 | 和速度選單相同（`theme::player_menu`）。寬 `QUALITY_ITEM_W` = 120 |
| 位置 | 按鈕上方，右邊對齊，和速度選單相同 |

## 2. 互動

| 操作 | 結果 |
|---|---|
| 按鈕、`H` | 開或關清單。開的時候，高亮在目前項 |
| 上、下 | 移動高亮。左、右不動作（不跳轉，REQ-PLAY-071） |
| 空白鍵、`Enter`、點選 | 選這項，清單關閉。選到目前項時不重載 |
| `Esc` | 關閉清單（全螢幕時照原本的規則） |
| 開速度選單或面板 | 畫質清單先關閉。同一時間最多 1 個選單 |
| 清單開著 | 控制列不隱藏，和速度選單相同 |

選「自動」呼叫 `set_quality(None)`，選解析度呼叫 `set_quality(Some(itag))`。選的畫質只用在這部影片，不存檔。

## 3. log 與腳本

- 開清單：`[ui] t=<秒> quality menu open: 自動 1080p 720p (current 自動)`
- 選項：`[ui] t=<秒> quality menu pick <自動|720p> via=<menu-key|menu-click|script>`，之後是 `Player::pick_quality` 自己的 log。
- 腳本：`menu=quality` 開或關清單，和按鈕相同。

## 4. 測試

- `cargo test` 單一測試：`player_menu::tests::list_menus_are_not_columns`（畫質選單是清單，不是面板的欄）。項目順序與 itag 由 `youtube_play` 的 `qualities_one_per_height_high_to_low` 涵蓋。選單本身靠 qa 實測，因為沒有假的 `Player`。
- qa 實測：播放中選 720p，再選回「自動」，畫面與聲音照常。
