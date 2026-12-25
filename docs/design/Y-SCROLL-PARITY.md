# Y-SCROLL-PARITY：YouTube 頁面的捲動和 Netflix 瀏覽頁一致

需求：REQ-YT-110、111、112（`docs/requirements/multi-service.md` 第 12.10 節）。issue #863。
曲線、速度與常數的正本是 `UX-SMOOTH-SCROLL.md`、`UX-FLICK-SCROLL.md`、`DEF-WHEEL-SLOW.md`。本檔不另訂數值。

## 1. 捲動的區

| 頁 | 區 | log 的種類名稱 |
|---|---|---|
| 首頁、訂閱、播放清單、1 個播放清單的影片格、搜尋結果 | 標題列下面的卡片區 | `page` |
| 觀看頁，左邊 | 播放器、說明、章節、留言 | `watch` |
| 觀看頁，右邊 | 推薦清單 | `related` |

- 每個區有自己的位置與動畫。游標所在的區捲動，另一區不動。
- 游標不在任何區上時（例如左側清單），滾輪與觸控板捲動第 1 個區。觀看頁的第 1 個區是左邊。
- 拖曳只能從區的裡面開始。
- 只有直向捲動。橫向的拖曳照 Netflix 瀏覽頁的規則：在門檻決定方向後不動。

## 2. 輸入

| 輸入 | 行為 | 用的元件 |
|---|---|---|
| 滾輪 1 格 | 120 個邏輯像素，200 ms 內停下，目標累加 | `ScrollAnim::wheel_from`、`wheel_to` |
| 滑鼠或手指拖曳 | 超過 6 個邏輯像素後跟著移動，放開後甩動 | `Gesture`、`ScrollAnim::fling` |
| 觸控板 | 開始到結束跟著手指，結束或 100 ms 沒有事件後甩動 | `Gesture::pan` |
| 方向鍵 | 焦點進入畫面，`scroll::STEP` 的動畫，從目標累加 | `ScrollAnim::scroll_to` |
| 留言展開時的下鍵 | 左邊往下 `WATCH_KEY_SCROLL`（120），同一個動畫 | `ScrollAnim::scroll_to` |

- 按下、按鍵與橫向滾輪停止還沒停的甩動。
- 拖曳放開時不算點選。按下停止拖曳或觸控板的甩動時，也不算點選。
- 按下停止滾輪的動畫時，照樣算點選。
- 捲動不改變鍵盤焦點（和改版前相同）。

## 3. 和其他行為的關係

- 卡片、骨架列與「載入下一頁」的判斷都用畫面目前的位置（`pos`）。
- 下一頁加到下面時，`pos` 與 `target` 不變。
- 內容變短時，位置夾在新的底端。
- 上方列用目前的位置判斷要不要變黑。
- 換頁、開觀看頁、開播放器時，動畫、甩動與拖曳停在目前的位置（`Yt::halt`）。回到原本的頁時從這個位置開始。
- 瀏覽選單開著時，或游標在通知清單上時，頁面不捲動。

## 4. 程式

- `src/browse_youtube.rs` 的 `yscroll` 模組：`Scroll<N>` 是 1 頁的 `N` 個區與手勢。格狀頁用 1 個區，觀看頁用 2 個區。
- 每個畫格的順序：`Yt::scroll_input` 讀原始事件，`Yt::key` 處理按鍵，`Yt::draw` 用同一個 `now` 畫。
- `browse.rs` 只在 `yt_input` 與 `draw_youtube` 接線。`browse_scroll.rs` 沒有改。
- 動畫沒停時才要求下一個畫格。停下後沒有重畫。

## 5. log

設 `NFVIEW_UI_LAYOUT=1` 時，照 REQ-UX-068、069 印：

- `[ui] scroll <種類> pos=<位置> target=<目標> ms=<時間>`
- `[ui] drag <種類> t=<秒>`
- `[ui] fling v=<速度> src=<drag、ended 或 timeout> t=<秒> last=<秒>`
- `[ui] pan dx=<量> dy=<量> t=<秒>`

`[ui] layout youtube` 行的 `scroll=` 是目標，不是動畫中的位置。這樣動畫中不會每個畫格多印 1 行。

## 6. 假資料

`gen-youtube.py` 補到至少 3 個畫面高：播放清單 `PLfake3` 改為 24 部，`vid-001` 的推薦清單改為 20 部。首頁載入第 2 頁後是 20 部，搜尋結果 10 筆以上，`vid-001` 展開留言後左邊也超過 3 個畫面高。
