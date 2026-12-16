# pm：下一次 qa 的 Netflix 觀察要順便做的項目（2026-12-17）

下一次 qa 用 Netflix 帳號時（例如 0.5.0 rc 的 Netflix 段），順便做下面的項目。不另發租約。lead 安排時照這張表。

## 只開網頁，不播放

| # | 項目 | 來源 | 結果給誰 |
|---|---|---|---|
| 1 | 展開卡片的鈴鐺按鈕：用途與出現條件 | `handoff/USER-UX-HOVERCARD.md` lead 意見第 3 點 | sa（REQ-UX-004） |
| 2 | 展開卡片放大後的寬、高與位置，排的兩端怎麼處理 | 同上 | sa（REQ-UX-004、REQ-STY-005） |
| 3 | 沒有進度的片子，展開卡片顯示什麼 | 同上 | sa（REQ-UX-004） |
| 4 | 「本日台灣 Top 10」排：排的 `context` 與畫面上有沒有大的排名數字 | `handoff/USER-UX-HOMEDIFF.md` 第 7 項 | sa（REQ-UX-005），lead |
| 5 | 季選單的樣式與內容（用有 2 季以上的影集） | lead 決定 110 第 4 點、REQ-STY-007 | sa（REQ-UX-013、023） |

## 要播放（rc 的 Netflix 段）

| # | 項目 | 來源 |
|---|---|---|
| 6 | DEF-NEXT-START-POS 驗收 4：自動換集後從 `seamlessStart` 開始 | `docs/triage/DEF-NEXT-START-POS.md` 6.3 節 |

## 規則

- 只記版面、欄位名稱與數值。不截服務內容的畫面，不記帳號資料。
- 第 1～5 項的結果出來前，這些項目對應的程式不改。
