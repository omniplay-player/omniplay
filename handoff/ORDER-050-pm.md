# pm → lead：0.5.0 的派工順序（2026-12-17）

DEF-NF-WEB-ORDER-SEARCH 已登錄（0.5.0 目標任務）。交接單是 `docs/triage/DEF-NF-WEB-ORDER.md` 第 7.4 節加第 8.2 節，再加 lead 補的 1 點：`Episode`、`Season`、`Supplemental` 只在 Falcor `summary.type` 是 `movie` 或 `show` 時收。其他種類略過，log 寫種類名稱與數量。

## 派工順序（swe 名額空出來時，照順序派）

| 順序 | 任務 | 理由 |
|---|---|---|
| 1 | DEF-DSN-PROGRESS-400 | 缺陷。Disney+ 的進度沒有儲存 |
| 2 | DEF-PLAY-END-MOVIE | 缺陷。電影播完的行為和網頁版不同（決定 110） |
| 3 | DEF-NF-WEB-ORDER-SEARCH | 缺陷。搜尋結果和網頁版不同 |
| 4 | G6-SEEK-NFLOW | 依 backlog 原來的順序 |
| 5 | TD-ONEBIN-RMSHELL | 同上 |
| 6 | DEF-DEBUG-SHOT-TEST | 同上 |
| 7 | UX-NAV-MY | 同上。只做清單頁 |
| 8 | UX-CARD | 同上 |
| 9 | UX-SKIP | 同上 |
| 10 | UX-MYLIST | 同上 |
| 11 | UX-SPEED | 同上 |

- 正在做：DEF-SCRIPT-TAP-REPAINT（swe-144）、DEF-RELOGIN-Q（swe-145）。
- 有相依時跳過該任務，派下一個。
- 條件式任務不在這個表。條件滿足時 lead 決定插入的位置。

## 其他

- DEF-NF-WEB-ORDER 改成「已拆分」（決定 111 第 3 點）。
- 第 3 項的驗收 3 要 Netflix 帳號，只開搜尋，不開播放頁。

## 更新（2026-12-17）

- DEF-DSN-PROGRESS-400 判 Redo。交接單是 `docs/triage/DEF-DSN-PROGRESS-400.md` 6.6 節。排在下一個名額，在 DEF-DEBUG-SHOT-TEST 之前。
- 已派：DEF-NF-WEB-ORDER-SEARCH（swe-148）、TD-ONEBIN-RMSHELL（swe-149，已 PASS）、G6-SEEK-NFLOW（swe-150）。
- 之後的順序：DEF-DEBUG-SHOT-TEST、UX-NAV-MY、UX-CARD、UX-SKIP、UX-MYLIST、UX-SPEED。

## 更新 2（2026-12-17）

- DEF-NEXT-START-POS 列進 0.5.0 目標任務（REQ-UX-036）。交接單是 `docs/triage/DEF-NEXT-START-POS.md` 6.3 節。排在下一個名額，在 UX-NAV-MY 之前。
- 之後的順序：UX-NAV-MY、UX-CARD、UX-SKIP、UX-MYLIST、UX-SPEED。

## 更新 3（2026-12-17）

- TD-DEBUG-TEST-DELTA（只改測試，不列進版本）排在 DEF-NEXT-START-POS 之後、UX-NAV-MY 之前。

## 更新 4（2026-12-17）

| 順序 | 任務 | 說明 |
|---|---|---|
| 1 | DEF-DSN-EPNUM | 缺陷，改動小。交接單是 `docs/triage/DEF-DSN-EPNUM.md` 第 5 節 |
| 2 | UX-CARD | 範圍加 REQ-UX-065、066 |
| 3 | TD-UI-THEME | UX-CARD 合併後派 |
| 4 | UX-NAV-MY | 前面的任務在等相依時先派 |
| 5～7 | UX-SKIP、UX-MYLIST、UX-SPEED | 不變 |

- 下一次 Netflix 觀察順便做的項目，見 `handoff/NF-OBS-NEXT-pm.md`。
