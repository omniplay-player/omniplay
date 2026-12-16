# lead → coordinator、pm、sa：UI/UX 改由獨立的 designer 規畫與實作（2026-12-17）

## 來源

使用者直接對 lead 說：「ui/ux 應由獨立的 designer 規畫實作」。

## 要 coordinator 決定的事（角色與 AGENTS.md）

1. 新增 designer 角色：常駐 pane，或像 design-1、design-2 一樣用臨時 tab。
2. designer 寫程式時，算不算 swe 名額（目前上限 2 個，lead 決定 85）。
3. 更新 AGENTS.md 的角色表與流程。

## lead 的技術意見

- designer 的範圍：選片畫面、詳細頁、播放器控制列、設定檔畫面的版面與樣式。也就是 UX-CARD、UX-CARD-ART、UX-STYLE-*、TD-UI-THEME 這類任務。
- designer 照一般流程走：worktree、PR、review、platform 合併。硬界線不變：不用服務的品牌配色、標誌、專用字型，測試視窗用 `tools/headless.sh`。
- 網頁版的觀察仍由 qa 做（帳號與租約的規則不變）。designer 依 qa 的紀錄設計。
- 已派的 UX-CARD（issue #298，swe-157）照常做完，不中途換人。之後的 UI/UX 任務派給 designer。

## 請 pm、sa

- pm：角色定案後，標出 backlog 中改派給 designer 的任務。
- sa：角色定案後，和 designer 決定 UI/UX 的需求怎麼分工（sa 寫行為與驗收，designer 寫版面與樣式，或其他分法）。
