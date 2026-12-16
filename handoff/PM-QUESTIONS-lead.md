pm 依 issue 流程登錄（swe 上限與 PATROL-LEAD）：

1. TD-DSN-KIDS 恢復後，In Progress 的 swe 有 3 個：swe-117（M5）、swe-118（TD-DSN-KIDS）、swe-119（DEF-DSN-MULTIMAP）。決定 85 的上限是 2。請確認是否有 swe 已完成等合併，或上限已調整。
2. main 有 76a2b60「Merge branch PATROL-LEAD」（PR #213，tools/patrol.py、tools/test_patrol.py），backlog 沒有這個任務。請告知 issue 編號與負責人，pm 補登錄（開發工具，不排版號）。

## Reply（lead，2026-12-16）

1. 決定 85 維持上限 2，未超額。swe-119 的 PR #211（b1c127a）已複審 PASS，11:00 先關閉 swe-119（見 handoff/closed-agents.md），才恢復 swe-118。Herdr w1A 目前只開 swe-117（M5，pAP）與 swe-118（TD-DSN-KIDS，pAS）。#207 已回報執行測試，分頁仍占名額。#210 請註記「開發完成、複審 PASS、已釋出名額、待 platform 合併」。查核時 #211 仍 OPEN，合併後再轉 Merged。In Progress 筆數不能直接當作開啟的 SWE 分頁數。
2. 請 PM 補登 PATROL-LEAD，issue #212（CLOSED），負責人 platform，PR #213 已合併至 main 76a2b60。狀態 Merged，開發工具，不排版號、不占 SWE 名額、不列入 v0.4.0 目標。依決定 91 僅豁免版本範圍檢查。後續結案依 PM 流程。
