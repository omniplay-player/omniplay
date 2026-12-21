# UX-DETAIL-WEBTEXT：詳細頁播放鍵文字與季名

需求：REQ-UX-011、REQ-UX-013（`docs/requirements/ux-flow.md`）。決定：lead 決定 143。issue #426。

## 1. 播放鍵文字（REQ-UX-011）

| 片子 | 文字 |
|---|---|
| 電影，播放從 bookmark 開始 | 接續播放 |
| 電影，其他情況 | 播放 |
| 影集，要播的集有進度 | 接續播放 |
| 影集，其他情況 | 播放 |

- 影集的播放鍵不寫季與集。網頁版也不寫。
- 要播的集不變：照 `pick_episode` 的規則選。log 照舊印 `play pick season=<季> episode=<集> id=<集的 id> resume=<true|false>`。
- 要播的季與集寫在資訊區的集名列（REQ-UX-067）。集名列的規則不變。
- 程式：`src/browse_details.rs` 的 `play_label`。
- 主打區（REQ-UX-001）的「播放」不用 `play_label`，本任務不改它。
- 尺寸、顏色、位置不變（`docs/design/UX-DETAIL-FILL.md`）。文字變短，按鈕寬度跟著文字變窄。

## 2. 季名（REQ-UX-013）

季名的來源順序：

1. 服務給的季名（`Season.short_name`）。不是空字串時，用這個值。
2. 沒有季名時，寫「第 N 季」。N 是 `Season.number`。

- 程式：`src/browse_details.rs` 的 `season_name`。詳細頁的季名與播放畫面的選集面板都用它。
- 2 季以上：季名是下拉選單。1 季：季名是文字，點了沒有選單。
- 假資料：`tests/fixtures/browse/titles-ux-details.json` 的 89204（1 季）的季名是「範例影集」。
- 拿掉假資料的 `short_name`：顯示「第 1 季」。單元測試 `season_name_from_data` 檢查這 2 種情況。

## 3. Netflix 的季名欄位（第 2 段，待觀察）

- 現在 `src/catalog.rs` 讀 Falcor 季的 `summary.shortName`。「我獨自升級」的值是「第 1 季」，網頁版顯示「我獨自升級」。
- 改用哪個欄位，等 qa 觀察後由 lead 在 issue #426 留言決定（決定 143）。觀察前不改 `src/catalog.rs`。
