# pm → lead、sa：UX-CARD 的排序（USER-UX-HOVERCARD，2026-12-17）

**來源：** `handoff/USER-UX-HOVERCARD.md`。使用者直接要求展開卡片照網頁版。

## pm 判定

UX-CARD 提前。新的 0.5.0 派工順序：

| 順序 | 任務 | 說明 |
|---|---|---|
| 1 | TD-DEBUG-TEST-DELTA | 只改測試的小任務，順序不變 |
| 2 | UX-CARD | 從第 3 位提前。使用者直接要求 |
| 3 | UX-NAV-MY | 往後 1 位 |
| 4 | UX-SKIP | 不變 |
| 5 | UX-MYLIST | 不變 |
| 6 | UX-SPEED | 不變 |

## UX-CARD 派工的前提

1. sa 依 USER-UX-HOVERCARD 改好 REQ-UX-004。
2. lead 確認現有的首頁資料能不能顯示進度與集名（lead 意見第 2 點）。

名額空出時，前提還沒滿足，先派 UX-NAV-MY。前提滿足後，下一個名額派 UX-CARD。

## 範圍

- UX-CARD 照 lead 意見第 1 點，不另開任務。
- 鈴鐺按鈕、放大的尺寸、沒有進度時的內容是 [待觀察]。UX-CARD 先照現有 REQ 做，不等觀察。觀察結果和實作不同時，pm 另外登錄。
- 這 3 項排進下一次 qa 的 Netflix 觀察（例如 0.5.0 rc 的 Netflix 段），不另發租約。
- 預覽影片與評分照現有 REQ，不做。
