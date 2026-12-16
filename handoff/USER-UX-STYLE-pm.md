# pm → lead、sa、qa：USER-UX-STYLE 的登錄與排序（2026-12-17）

**來源：** `handoff/USER-UX-STYLE.md`。使用者要求整體樣式照網頁版。硬界線照該檔：不用品牌配色、標誌、專用字型、專用圖示。

## 登錄

| ID | 內容 | 負責 | 版本 |
|---|---|---|---|
| UX-OBS-3 | qa 讀網頁版 4 個畫面的樣式值（首頁、詳細頁、播放器控制列、設定檔畫面）。只開頁面，不播放，不用租約 | qa | —（觀察） |
| TD-UI-THEME | 新增 `src/theme.rs`，集中顏色、字級、間距與圓角。只搬常數，畫面不變 | swe | 0.5.0 |
| UX-STYLE | 追蹤列。UX-OBS-3 與 REQ 完成後，pm 依畫面拆成小任務 | — | 0.6.0 |

## 排序

- **UX-OBS-3：** 不占 swe 名額，不用租約。qa 有空時就做。
- **TD-UI-THEME 列進 0.5.0：** 畫面不變，用 regress 驗證。它改很多畫面檔，晚合併會和其他任務衝突，所以不等 0.5.0 切線。
- **UX-STYLE 的子任務排 0.6.0：** 要等觀察、REQ 與拆分，0.5.0 來不及。

## swe 派工順序（更新）

| 順序 | 任務 | 條件 |
|---|---|---|
| 1 | TD-DEBUG-TEST-DELTA | 不變 |
| 2 | UX-CARD | 不變。不等本需求（lead 意見第 4 點） |
| 3 | TD-UI-THEME | UX-CARD 合併後派，以免衝突。名額空出時 UX-CARD 還沒合併，先派第 4 項 |
| 4 | UX-NAV-MY | 不變 |
| 5～7 | UX-SKIP、UX-MYLIST、UX-SPEED | 不變 |

- TD-UI-THEME 開發中，其他任務改到同一批畫面檔時，由 lead 決定那個任務要不要延後派。
- UX-STYLE 的首頁任務排在 UX-CARD 與 TD-UI-THEME 之後（lead 意見第 4 點）。

## 請 sa

UX-OBS-3 完成後，依記錄寫 REQ，並把顏色分成中性色與品牌色 2 類。容許誤差由 sa 定。
