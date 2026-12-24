# home 佇列（`docs/process/autoflow.md` 第 2 節）

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。win-lead 做完 1 項就接下一項，名額 4 個。

| 順序 | TaskID | 角色 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|
| 1 | UX-CARD-ART 合併 main | swe | ready（PR #556 合併 main 後測試編譯失敗，platform 退回作者，見 #552。決定 189 優先） | #552 | — |
| 2 | X1-windows-play 試驗 | win-lead | ready（Netflix 租約已發，home，到 12:20）。正式驗收等 0.19.0 最終 rc | #534 | — |
| 3 | DEF-WIN-SEEK-STALL | swe | 進行中（home swe；修正 13d88c8e，未加密片沒有重現停滯，07:11 起等 win-lead 決定可否用 PlayReady 測試片重現，決定 189 第 8 點交 win-lead 決定） | #575 | — |
| 4 | TD-WIN-PLAYER-FOLLOWUP | swe | PR #630 審查中（第 1、2、4、5 項）。第 3 項 `switch_audio` 等 #575 合併後另做；PR 有 `Closes #576`，合併後 pm 重新開啟 | #576 | — |
| 5 | TD-WIN-PLAY-VERIFY | swe | PR #631 審查中 | #529 | — |
| 7 | X1-WIN-NF-TRACKS | win-lead | 調查已交 PR #595（只改文件），platform 優先審（決定 189）。字幕修法要改 profiles，等 lead 決定後由 win-lead 開修正任務 | #594 | — |
| 8 | X1-WIN-PKG | swe | 移到 `tasks/queue-local.md`（CI 可驗，home 名額已滿，決定 189 第 1 點） | #624 | X1-windows-ui 已合併 |
| 9 | DEF-WIN-APPEND-QUOTA | swe | blocked: #575 合併（同一段供給程式） | #625 | #575 |
| 10 | X1-WIN-DSN-FEAS | win-lead | ready（第 2 步，第 1 步 PASS）：明天 17:00 前或今天 22:00 後，使用者自己在 home 的 Edge 登入 Disney+；開始前 win-lead prompt lead 領 Disney+ 租約；照 #627 lead 留言多記 `/v7/playback/{scenario}` 的 DRM 與解析度欄位。#629 合併時 #627 會被關閉，pm 重新開啟 | #627 | #629 合併 |
| 11 | X1-WIN-AUTOUPDATE | swe | 移到 `tasks/queue-local.md`（lead，本機 cargo，#644） | #644 | — |
| 12 | X1-WIN-NF-AUDIO | swe | PR #643 審查中（home swe，CI pass）。合併後 win-lead 用租約實機測 REQ-XPL-035 (3) | #640 | — |
| 13 | X1-WIN-NF-SUBS | swe | blocked：X1-WIN-NF-AUDIO 合併並實機測過清單數量；win-lead 寫內文（REQ-XPL-034 已改，b3628adc） | 待開（win-lead） | X1-WIN-NF-AUDIO |
| 14 | TD-MERGE-GROUP | swe | ready（第 1 個，決定 193：lead 設 ruleset 前要合併；只加 `build.yml` 的 `merge_group:` 1 行） | #661 | — |
| 15 | TD-ORG-PATHS | swe | ready（第 2 個：工具寫死舊 repo 名稱，`issue.py` 曾回 GraphQL 找不到 repo；要在 TD-MERGE-QUEUE 之前合併） | #659 | — |
| 16 | TD-CI-RELEASE-LINUX | swe | blocked（同檔，決定 192 第 4 點）：`release.py` 的 PR #650、#648 review PASS，`build.yml` 的 `on:` 等 TD-MERGE-GROUP。注意 `test_release.py` 在 Windows 不跑（release 只在 Linux），以 CI 的 linux job 為準 | #655 | #650、#648 PASS、#661 |
| 17 | TD-MERGE-QUEUE | swe | 需 lead：TD-MERGE-GROUP 合併、lead 設好 ruleset 與 merge queue 後寫技術段落 | 待開 | #661、ruleset |
| — | X1-WIN-SL3000 | win-lead | 暫停：mfprobe 引擎錯誤 4。win-lead 把目前的結果寫進文件後停止，不再嘗試，等 lead 重新排 | — | — |
2026-12-24 pm：DEF-DSN-PASSWORD-LOGIN（#602）移到 `tasks/queue-local.md`（lead，home 佇列較滿）。第 9 項 TD-DSN-TOKEN-SELFWRITE 仍等它合併。
2026-12-24 pm：TD-DSN-TOKEN-SELFWRITE（#607）移到 `tasks/queue-local.md`（lead，基底 origin/main）。
2026-12-24 pm（決定 189）：Windows 線排在 UI 候補前面。#576、#529 在 `tasks/inflight.md` 沒有對應的 swe，改回 ready，請 win-lead 對齊實際狀態（#534 留言）。X1-WIN-PKG（#624）移本機。新登：DEF-WIN-APPEND-QUOTA #625（等 #575）、X1-WIN-DSN-FEAS 與 X1-WIN-AUTOUPDATE（需 lead）。安裝說明 X1-WIN-INSTALL-DOC 排本機 py。
2026-12-24 pm：決定 190 登錄 X1-WIN-NF-AUDIO、X1-WIN-NF-SUBS（內文由 win-lead 寫）。X1-WIN-DSN-FEAS 開 #627，第 1 步排本機。X1-WIN-AUTOUPDATE 等 sa 的 REQ 與 X1-WIN-RELEASE-EXE（#628）。
2026-12-24 pm（lead：本機負載高）：py、文件、CI workflow 任務從本機移來 home：第 14～17 列。順序 TD-MERGE-GROUP → TD-ORG-PATHS。這些只改 Python、workflow 與文件，測試結果看 PR 的 CI（第 4.4 節）。
