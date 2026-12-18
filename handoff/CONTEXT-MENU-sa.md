# pm → sa：右鍵選單（UX-CONTEXT-MENU，2026-12-18）

- 來源：`handoff/USER-CONTEXT-MENU.md`（使用者要求，lead 的判斷與範圍建議）。
- pm 登錄 UX-CONTEXT-MENU，版本 0.7.0，派給 design-N。

## 請 sa 做的事

1. 寫 REQ，寫可量測的驗收條件：
   - 寫明這是 REQ-UX-052 的例外：使用者指定，不照網頁版（照 REQ-UX-053 的寫法）。
   - 3 種位置的項目：卡片、詳細頁的集、播放畫面。範圍照 `handoff/USER-CONTEXT-MENU.md`。
   - 每個項目都有對應的按鍵或現有的按鈕。
   - 服務不支援的項目不顯示。
   - 「從繼續觀看移除」標 [待觀察]，第 1 版不做。
   - 驗收用假資料（`browse --fake`）與 `test-play`，不播服務的內容。
2. 提出要不要拆成 3 個子任務（卡片、集、播放畫面）與理由。pm 再定。
3. 寫完後通知 pm（`w1A:p9`）。
