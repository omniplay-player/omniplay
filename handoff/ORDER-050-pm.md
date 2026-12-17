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

## 更新 5（2026-12-17，designer 角色定案）

- coordinator 定案（924b070）：UX-*、TD-UI-* 任務派給 design-N。design-N 和 swe 共用名額，合計最多 2 個。
- 順序不變，只換派工對象。下表的「派給」欄是新增的。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | DEF-NEXT-START-POS（Redo） | swe | triage 交修正交接單後 |
| 2 | TD-UI-THEME | design-N | UX-CARD 合併後 |
| 3 | UX-NAV-MY | design-N | 前面的任務在等相依時先派 |
| 4～6 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

- 正在做：DEF-DSN-EPNUM（swe-156）、UX-CARD（swe-157，照常做完）。
- 0.6.0：UX-SMOOTH-SCROLL（REQ 寫好後）、UX-STYLE-HOME、UX-STYLE-DETAIL、UX-STYLE-PROFILE、UX-STYLE-PLAYER，都派給 design-N。
- 條件式的 UX-NAV-GENRE、UX-NAV-NEW、UX-NAV-LANG、UX-NOTIFY、UX-CARD-ART，前提滿足時也派給 design-N。

## 更新 6（2026-12-17）

- PLAY-VOLUME-REMEMBER（記住音量，swe，0.5.0）排在 DEF-NEXT-START-POS（Redo）之後、TD-UI-THEME 之前。sa 寫好 REQ 後才派。

## 更新 7（2026-12-17，UX-STYLE-PLAYER 提前）

- 使用者第 2 次要求播放器的控制列照網頁版的樣式與大小。REQ-STY-008 已涵蓋。
- UX-STYLE-PLAYER 改成 0.5.0 目標任務。
- 拿掉它對 UX-SKIP、UX-SPEED 的依賴。REQ-STY-008 已定好全部按鈕的位置。UX-SKIP、UX-SPEED 之後照 REQ-STY-008 加按鈕。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | DEF-NEXT-START-POS（Redo） | swe | 不變 |
| 2 | PLAY-VOLUME-REMEMBER | swe | 不變 |
| 3 | TD-UI-THEME | design-N | UX-CARD 合併後 |
| 4 | UX-STYLE-PLAYER | design-N | TD-UI-THEME 合併後第 1 個派 |
| 5 | UX-NAV-MY | design-N | 前面的任務在等相依時先派 |
| 6～8 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

- 和其他任務的衝突要另排時，照 lead 的判斷。

## 更新 8（2026-12-17，DEF-FAKE-SERVICES-WRITE）

- 新登錄 DEF-FAKE-SERVICES-WRITE（swe，0.5.0 目標任務）。`browse --fake` 會改掉使用者真實的 `services.json`，影響每個用 `--fake` 的人，所以排第 1。
- 正在做：TD-UI-THEME（design-3）、UX-NAV-MY（swe-160）。DEF-NEXT-START-POS（Redo）在 platform。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | DEF-FAKE-SERVICES-WRITE | swe | 下一個空出的名額 |
| 2 | UX-STYLE-PLAYER | design-N | TD-UI-THEME 合併後 |
| 3～5 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

## 更新 9（2026-12-17，PLAY-NEXT-AUDIO）

- 新登錄 PLAY-NEXT-AUDIO（swe，0.5.0 目標任務）：換下一集時沿用目前的音軌語言。不和 DSN-AUDIO-PREF 合併。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | DEF-FAKE-SERVICES-WRITE | swe | 下一個空出的名額 |
| 2 | PLAY-NEXT-AUDIO | swe | sa 寫好 REQ 後 |
| 3 | UX-STYLE-PLAYER | design-N | TD-UI-THEME 合併後 |
| 4～6 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

## 更新 10（2026-12-17，BRAND-ORBIT）

- 新登錄 BRAND-ORBIT（swe，0.5.0 目標任務）：套用使用者選定的 icon「Orbit 藍色版」。
- 正在做：TD-UI-THEME（design-3）、DEF-FAKE-SERVICES-WRITE（swe-161）。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | PLAY-NEXT-AUDIO | swe | 下一個空出的名額 |
| 2 | BRAND-ORBIT | swe | sa 寫好 REQ 後 |
| 3 | UX-STYLE-PLAYER | design-N | TD-UI-THEME 合併後 |
| 4～6 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

## 更新 11（2026-12-17，TD-SCRUB-USERNAME）

- 新登錄 TD-SCRUB-USERNAME（swe，0.5.0 目標任務）：清除 repo 檔案中的本機使用者名稱。
- pm 的登錄檔（backlog、next.md、changelog）由 pm 自己改，已經是 0 筆。swe 不改這 3 個檔。
- 正在做：TD-UI-THEME（在 platform）、DEF-FAKE-SERVICES-WRITE（swe-161）、PLAY-NEXT-AUDIO（swe-162）。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | BRAND-ORBIT | swe | 下一個空出的名額 |
| 2 | TD-SCRUB-USERNAME | swe | lead 判斷衝突太多時，延到其他任務合併後 |
| 3 | UX-STYLE-PLAYER | design-N | TD-UI-THEME 合併後 |
| 4～6 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

## 更新 12（2026-12-17，公開前的去識別化）

- TD-SCRUB-USERNAME 的範圍加真實姓名與 email。順序不變。
- 新登錄 PUB-SNAPSHOT（swe，不列版本）：快照同步到 public repo，加 Windows 的 GitHub Actions。TD-SCRUB-USERNAME 合併後的下一個名額派。
- public repo 的名稱由使用者定。建立 repo 與第 1 次公開前，lead 掃描快照並上報 coordinator。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | BRAND-ORBIT | swe | 下一個空出的名額 |
| 2 | TD-SCRUB-USERNAME | swe | 不變 |
| 3 | UX-STYLE-PLAYER | design-N | 條件已滿足 |
| 4 | PUB-SNAPSHOT | swe | TD-SCRUB-USERNAME 合併後 |
| 5～7 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

## 更新 13（2026-12-17，PUB-REPO）

- 使用者決定直接公開 `wusung/omniplay`，不建新 repo。
- PUB-SNAPSHOT 改名 PUB-REPO。這個任務還沒派工。
- 範圍：TD-SCRUB-USERNAME 合併，lead 掃描 main 為 0 筆後，改成 public。再加 Windows 的 GitHub Actions。
- git 歷史要不要另外處理，等使用者決定。決定前不改公開設定。
- 順序不變：更新 12 表中的 PUB-SNAPSHOT 讀成 PUB-REPO。

## 更新 14（2026-12-17，lead 決定 116）

- 新登錄 HIST-REWRITE（platform）與 ISSUE-SCRUB（swe）。都不列版本。
- 公開前的順序：

| 順序 | 任務 | 負責 | 條件 |
|---|---|---|---|
| 1 | TD-SCRUB-USERNAME | swe-163 | 正在做 |
| 2 | HIST-REWRITE | platform | 1 合併後，lead 凍結派工 |
| 3 | ISSUE-SCRUB | swe 寫腳本，platform 執行 | 2 完成後執行。腳本可以先寫 |
| 4 | PUB-REPO | coordinator 改公開設定，swe 做 Windows Actions | GitHub Support 處理完，lead 再掃描 0 筆後 |

- 凍結期間 pm 不 commit。重新同步後再更新 backlog。
- 0.5.0 的其他任務照更新 11 的順序，凍結結束後繼續派。

## 更新 15（2026-12-17，決定 116 補充 2）

- repo 維持公開，不改回 private。
- TD-SCRUB-USERNAME 合併後，馬上凍結並做 HIST-REWRITE，不等其他任務。
- PUB-REPO 只剩 Windows Actions。GitHub Support 處理完、lead 再掃描 1 次 0 筆後派。
- 更新 14 的表照舊，第 4 列改成「swe 做 Windows Actions」。

## 更新 16（2026-12-17，決定 116 補充 3）

- ISSUE-SCRUB 取消。issue 與 PR 的內容不改。
- 為了公開要做的任務只剩：TD-SCRUB-USERNAME、HIST-REWRITE、PUB-REPO（Windows Actions）。
- swe-164 的名額空出。凍結開始前，照更新 11 的順序派：BRAND-ORBIT、UX-STYLE-PLAYER。凍結時段由 lead 決定。

## 更新 17（2026-12-17，PUB-REPO 可以派）

- 決定 116 補充 7：使用者不申請 GitHub Support。lead 再掃描 0 筆，PUB-REPO 的派工條件已滿足。
- 正在做：BRAND-ORBIT（swe-165）、UX-STYLE-PLAYER（design-4）。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | PUB-REPO | swe | 下一個空出的名額。只做 Windows 的 GitHub Actions |
| 2～4 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

- PUB-REPO 排第 1 的理由：使用者的公開要求只剩這一項。它只改 CI 設定，不碰 UI 檔，不和 design-N 的任務衝突。

## 更新 18（2026-12-17，PLAY-BUFFER-BAR）

- 新登錄 PLAY-BUFFER-BAR（swe，0.5.0 目標任務）：進度列畫出已緩衝的部分。依賴 UX-STYLE-PLAYER 合併。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | PUB-REPO | swe | 下一個空出的名額 |
| 2 | PLAY-BUFFER-BAR | swe | UX-STYLE-PLAYER 合併後 |
| 3～5 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

## 更新 19（2026-12-17，TD-ISSUE-PATH-GUARD）

- 新登錄 TD-ISSUE-PATH-GUARD（swe，開發工具，不列版本）：`tools/issue.py` 送出前擋下本機的完整路徑。

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | TD-ISSUE-PATH-GUARD | swe | 下一個空出的名額 |
| 2 | PUB-REPO | swe | 不變 |
| 3 | PLAY-BUFFER-BAR | swe | UX-STYLE-PLAYER 合併後 |
| 4～6 | UX-SKIP、UX-MYLIST、UX-SPEED | design-N | 不變 |

- 排第 1 的理由：每次送 issue 都可能外洩路徑，改動小。
