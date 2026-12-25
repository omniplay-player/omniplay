# Y-PROGRESSIVE-LOAD-WATCH：YouTube 觀看頁分區載入

需求：REQ-YT-104、REQ-YT-105（`docs/requirements/multi-service.md` 第 12.9 節）。issue #861。
程式：`src/browse_youtube_watch.rs`。版面沿用 `docs/design/Y-UI-WATCH.md`，只改載入中的畫面。

## 1. 請求時機

- 進頁時只送 1 個 `watch` 請求（`next` 的回應：說明、章節、推薦、留言 token）。
- `player` 只在使用者按播放鈕或章節後，由視窗送出。進頁不送。
- 結論：`next` 不等 `player`，現有時機已符合 REQ-YT-104。這次不改請求。
- 留言在按下「留言」後才送。請求種類與數量不變（REQ-YT-105）。

## 2. 畫面的分區與狀態

| 區域 | 進頁的第 1 個畫面 | `watch` 回應到了 |
|---|---|---|
| 標題、頻道、觀看數 | 用卡片的資料畫出 | 不變 |
| 播放器區 | 縮圖、時間標籤、播放鈕。左下角寫「載入中…」 | 拿掉「載入中…」。播放鈕一直能按 |
| 說明與章節框 | 框內 3 條骨架線 | 換成說明與章節。沒有內容時框消失 |
| 推薦清單 | 6 列骨架（縮圖框加 3 條線） | 換成推薦卡片。縮圖照 REQ-YT-103 非同步載入（`poster.rs`） |
| 留言列 | 「留言」列照常顯示 | 不變 |
| 留言內容（已展開） | 3 列骨架（每列 1 條作者線加 2 條內文線） | 換成留言 |

- 回應失敗：骨架換成原有的錯誤文字與提示。F5 重試。
- 下一頁留言載入中：沿用「載入中…」文字。

## 3. 骨架的樣式

樣式同 `Y-PROGRESSIVE-LOAD-GRID.md` 第 2 節。常數用 `browse_youtube::skel` 模組（`color`、`FRAME_MS`、`BAR_H`、`BAR_RADIUS`、`BAR_GAP`、`BARS`），這裡不另訂。

- 觀看頁自己的值只有版面：推薦縮圖框的圓角用 `WATCH_REL_RADIUS`（8）。
- 文字條寬度照 `skel::BARS`（100%、70%、45%、30%）。說明框、推薦列、留言列各取前 3 條。
- 回應到了就不再要求重畫。

## 4. 位置不跳動

- 骨架換成內容時，標題、播放器區的位置不變。
- 說明框與推薦清單的高度會變。它們在標題之下、之右，不影響上方。

## 5. 測試

- `the_first_frame_has_title_and_channel_with_skeletons_then_the_answer_replaces_them`：`watch` 回應被擋住時，第 1 個畫面有標題、頻道、「載入中…」，沒有說明與推薦。只送過 1 個 `watch` 請求，沒有播放請求。放行後換成內容。
- `the_comments_show_three_skeleton_rows_while_they_load`：留言回應被擋住時，沒有「載入中…」與「沒有留言」文字。放行後有留言。
