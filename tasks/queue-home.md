# home 佇列（`docs/process/autoflow.md` 第 2 節）

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。win-lead 做完 1 項就接下一項，名額 4 個。

「主要檔案」欄（決定 195，autoflow 第 9 節第 6 點）：本機線與 home 線並行，home 的 ready 不少於 4 項。需要 Linux（CDM、Wayland、PipeWire、Linux 播放、Linux 帳號實測）的任務排本機線，其他排 home 線。同一個檔案不給 2 條線同時改：另一條線在改的檔案，排在後面或從它的分支開工（決定 186）。已結束的列寫 `—`。

| 順序 | TaskID | 角色 | 主要檔案 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|---|
| 29 | X1-WIN-LOGIN | swe | `src/platform/windows.rs`（和第 26 列同檔）、`commands/login.rs`、`docs/usage.md` Windows 段落、`install.md` | ready（急，home 最前面；home 名額滿時可以改排本機線）。從 `origin/main` 開工，不等 5 個 Windows PR 合併；#694 還沒合併時，PR 前先合併 main | #744 | — |
| 26 | DEF-WIN-CONSOLE | swe | `src/bin/omniplay/main.rs`、`src/platform/windows.rs`、`assets/windows/README.txt` | PR #694 review PASS（head 3877fbdf），platform-merge 合併中（第 1 個）。合併後 win-lead 實機驗收 3 | #692 | — |
| 1 | UX-CARD-ART 合併 main | swe | — | Merged（aeb596fe，PR #556） | #552 | — |
| 2 | X1-windows-play 試驗 | win-lead | —（實機） | 完成（#534 第 49 則）：只剩 (4)，見第 18 列 | #534 | — |
| 3 | DEF-WIN-SEEK-STALL | swe | `src/platform/windows/mfbrowse.rs` | PR #685 review PASS（head b3b4ca8d，platform-to-merge-21），platform-merge 合併中（順序 #694 → #685 → #630 → #643）。不宣稱修好 #575：合併後 #575 保持開啟，被關閉時 pm 重新開啟 | #575 | — |
| 4 | TD-WIN-PLAYER-FOLLOWUP | swe | `src/platform/windows/mf*.rs`、`nfsession.rs` | PR #630 review PASS（第 1、2、4、5 項，head 8d9b4612），platform-merge 合併中。第 3 項另開 #732（第 27 列）。#630 的 `Closes #576` 關掉 #576 是預期的，第 3 項由 #732 追蹤 | #576 | — |
| 5 | TD-WIN-PLAY-VERIFY | swe | `src/platform/windows/mf*.rs` | PR #631 review PASS（platform-to-merge-22），platform-merge 合併中。合併後 win-lead 實機驗收 | #529 | — |
| 7 | X1-WIN-NF-TRACKS | win-lead | — | Merged（a1d4fde8，PR #595），只有文件，Done。字幕修正見第 13 列 | #594 | — |
| 8 | X1-WIN-PKG | swe | — | 移到 `tasks/queue-local.md`（CI 可驗，home 名額已滿，決定 189 第 1 點） | #624 | X1-windows-ui 已合併 |
| 9 | DEF-WIN-APPEND-QUOTA | swe | `src/platform/windows/mfbrowse.rs` | ready（lead 回覆，決定 186）：#685 已 PASS，從 `origin/DEF-WIN-SEEK-STALL` 開工。和第 27 列同檔（`mfbrowse.rs`），先派本列 | #625 | #685（PASS） |
| 10 | X1-WIN-DSN-FEAS | win-lead | —（實機觀察，文件） | ready（第 2 步，第 1 步 PASS）：明天 17:00 前或今天 22:00 後，使用者自己在 home 的 Edge 登入 Disney+；開始前 win-lead prompt lead 領 Disney+ 租約；照 #627 lead 留言多記 `/v7/playback/{scenario}` 的 DRM 與解析度欄位。#629 合併時 #627 會被關閉，pm 重新開啟 | #627 | #629 合併 |
| 11 | X1-WIN-AUTOUPDATE | swe | — | 移到 `tasks/queue-local.md`（lead，本機 cargo，#644） | #644 | — |
| 12 | X1-WIN-NF-AUDIO | swe | `src/platform/windows/mf*.rs` | PR #643 review PASS（head b71dcb09），platform-merge 合併中。合併後 win-lead 用租約實機測 REQ-XPL-035 (3) | #640 | — |
| 13 | X1-WIN-NF-SUBS | swe | `src/msl.rs`（`WINDOWS_PROFILES`） | ready（lead 回覆，決定 186）：#643 已 PASS，從 `origin/X1-WIN-NF-AUDIO` 開工，不等合併。「實機測過清單數量」改成合併前的驗收。issue 內文由 win-lead 寫（REQ-XPL-034） | 待開（win-lead） | X1-WIN-NF-AUDIO（PASS） |
| 14 | TD-MERGE-GROUP | swe | — | Merged（3c7ad86b，本機 swe-302） | #661 | — |
| 15 | TD-ORG-PATHS | swe | — | Merged（d8ff05fc，本機 swe-303） | #659 | — |
| 16 | TD-CI-RELEASE-LINUX | swe | `tools/release.py`、`build.yml` | PR #679 審查中 | #655 | #648 PASS |
| 17 | TD-MERGE-QUEUE | swe | `tools/issue.py`、`tools/release.py` | PR #675 已開（swe-333，和 #679 並行，同改 `release.py`，後合併的一方解衝突） | #666 | #664 合併、#648 PASS |
| 18 | X1-WIN-SLEEP-TEST | win-lead | —（實機） | ready（win-lead 實機：使用者同意的時段，不在 17:00～22:00；需要 Netflix 租約；用喚醒排程）。X1-windows-play 只剩的 (4) | #672 | — |
| 19 | UX-MERGED-LIST | design | — | 移回 `tasks/queue-local.md` 第 19 列（lead `local-fill-195b.md`：`src/browse.rs` 只給本機線） | #615 | #614 PASS |
| 20 | DOC-0200-USAGE | py（文件） | `docs/usage.md`（只新增段落） | PR #681 第 1 次 FAIL（sttc 1 筆被動句，#674 留言），退回 home 作者修。home 機器沒有 sttc lint 時，在 PR 內文寫明，請 platform 用本機重跑 | #674 | PR #620、#651、#662 已合併 |
| 21 | TD-CI-WIN-CLIPPY | swe | `build.yml`（windows job）、`src/platform/windows/*` | 進行中（home swe，#673，基底 origin/main）。PASS 就合併（決定 203） | #673 | — |
| 22 | UX-SKIP-WEB-RULES | design | `src/player_skip.rs`（控制列顯示狀態只讀） | PR #683 review PASS（platform-to-merge-22），platform-merge 合併中。驗收 (1)～(5)、(7) 合併後由 qa 做 | #680 | — |
| 23 | UX-DETAIL-DSN | design | `src/browse_details.rs`、`src/disney_catalog.rs`（另有 `src/catalog.rs` 加欄位、`src/browse.rs` 只改假資料 extra 區塊、`gen-disney.py`） | PR #697 已開（home design）。PASS 就照相依順序合併（`src/browse.rs` 鏈之後） | #686 | — |
| 24 | UX-DETAIL-DSN-WATCHLIST | design | — | Cancelled（決定 196 第 1 點） | 待開 | — |
| 25 | UX-WINDOW-STATE | swe | — | 移到 `tasks/queue-local.md` 第 50 列（要改 `src/browse.rs` 的呼叫點，`src/browse.rs` 只給本機線） | #688 | — |
| 27 | TD-WIN-SWITCH-AUDIO | swe | `src/platform/windows/mfbrowse.rs`、`mfmedia.rs` | blocked：和第 9 列同檔，第 9 列派出後從 `origin/DEF-WIN-APPEND-QUOTA` 開工（lead 回覆），或排在第 9 列之後 | #732 | 第 9 列 |
| 28 | DOC-WIN-REFRESH | py（文件） | `docs/platforms/windows/install.md`、`docs/usage.md`（和第 20 列同檔） | blocked：#681 review PASS 後從 `origin/DOC-0200-USAGE` 開工（決定 186），已合併時從 `origin/main`。和第 29 列 X1-WIN-LOGIN 同檔（`usage.md` Windows 段落、`install.md`），排在它之後 | #739 | 第 20、29 列 |
| — | X1-WIN-SL3000 | win-lead | 暫停：mfprobe 引擎錯誤 4。win-lead 把目前的結果寫進文件後停止，不再嘗試，等 lead 重新排 | — | — |
2026-12-24 pm：DEF-DSN-PASSWORD-LOGIN（#602）移到 `tasks/queue-local.md`（lead，home 佇列較滿）。第 9 項 TD-DSN-TOKEN-SELFWRITE 仍等它合併。
2026-12-24 pm：TD-DSN-TOKEN-SELFWRITE（#607）移到 `tasks/queue-local.md`（lead，基底 origin/main）。
2026-12-24 pm（決定 189）：Windows 線排在 UI 候補前面。#576、#529 在 `tasks/inflight.md` 沒有對應的 swe，改回 ready，請 win-lead 對齊實際狀態（#534 留言）。X1-WIN-PKG（#624）移本機。新登：DEF-WIN-APPEND-QUOTA #625（等 #575）、X1-WIN-DSN-FEAS 與 X1-WIN-AUTOUPDATE（需 lead）。安裝說明 X1-WIN-INSTALL-DOC 排本機 py。
2026-12-24 pm：決定 190 登錄 X1-WIN-NF-AUDIO、X1-WIN-NF-SUBS（內文由 win-lead 寫）。X1-WIN-DSN-FEAS 開 #627，第 1 步排本機。X1-WIN-AUTOUPDATE 等 sa 的 REQ 與 X1-WIN-RELEASE-EXE（#628）。
2026-12-24 pm（lead：本機負載高）：py、文件、CI workflow 任務從本機移來 home：第 14～17 列。順序 TD-MERGE-GROUP → TD-ORG-PATHS。這些只改 Python、workflow 與文件，測試結果看 PR 的 CI（第 4.4 節）。
2026-12-24 pm（autoflow 第 9 節第 4 點，home 1 名額用滿）：ready 的 swe 項目 2 個（第 16、17 列，`release.py` 同檔，後合併的一方解衝突）；win-lead 自己做的 ready 2 個（第 10、18 列，要使用者的時段）。本機沒有可以移的 ready 跨平台任務，UX-MERGED-LIST 移來但仍 blocked。已請 lead 補跨平台任務。
2026-12-24 pm（lead `home-fill-195.md`）：ready 3 項（16 #655、19 UX-MERGED-LIST、20 DOC-0200-USAGE），加 win-lead 實機 2 項（10、18）。#655 PASS 後 17 #666 與 21 TD-CI-WIN-CLIPPY ready。
2026-12-24 pm：UX-SKIP-WEB-RULES #680 ready。home 線 ready 4 項（16 #655、19 UX-MERGED-LIST、20 DOC-0200-USAGE、22 UX-SKIP-WEB-RULES），加 win-lead 實機 2 項。19 與 22 都是 design，主要檔案不重疊。
2026-12-24 pm（lead `local-fill-195b.md`）：UX-MERGED-LIST 移回本機線。home 線 ready 3 項（16 #655、20 DOC-0200-USAGE、22 UX-SKIP-WEB-RULES），加 win-lead 實機 2 項（10、18）。#655 PASS 後 17 #666 與 21 #673 ready。
2026-12-24 pm：home 線 ready 只剩 21 TD-CI-WIN-CLIPPY（等 #679 PASS）與 win-lead 實機 2 項（10、18）。
2026-12-24 pm（lead `win-pkg-defects.md`）：DEF-WIN-CONSOLE ready。DEF-VERSION-SOURCE 排本機線（`release.py` 等 #679、#675 PASS），DEF-WIN-PKG-DEMO 在本機線（`build.yml` 等 #679 PASS）。
2026-12-25 pm（win-lead #534 第 49 則，決定 202、203）：home 名額 4 個用 1 個（#673）。home 的 swe／design ready 項目目前 0 個：跨平台的待派任務都已開 PR（#683、#685、#694、#697），Windows 的後續（第 9 列、第 4 列第 3 項）等 #685 PASS，第 13 列等 #643 合併與實機測。本機也沒有可以移的跨平台 ready 項目。win-lead 實機 ready 2 項（第 10、18 列，要使用者的時段）。已請 lead 補 home 任務；#685 PASS 時 pm 立刻把第 9 列改 ready。
2026-12-25 pm（platform-to-merge-21、lead 回覆 `lead-home-reply.md`）：#694、#643、#685、#630 review PASS，platform-merge 依序合併。home ready 改成 2 項（第 9、13 列），第 27 列 TD-WIN-SWITCH-AUDIO #732（#576 第 3 項）等第 9 列派出後開工。第 4 個名額 lead 不補：YouTube Windows 版等 Linux 版的跳轉修好（DEF-YT-SEEK-SABR）。#575 合併後保持開啟。
2026-12-25 pm（platform-to-merge-22）：#631、#683 review PASS，platform-merge 合併中。#681 FAIL 退回 home 作者（已在 #534 轉 win-lead）。新增第 28 列 DOC-WIN-REFRESH #739（#681 作者列的範圍外過時內容，platform 要求另登錄）。
2026-12-25 pm（lead `x1-win-login.md`）：新增第 29 列 X1-WIN-LOGIN #744，排 home 最前面（使用者要在 winni 測 Windows 版）。第 28 列 DOC-WIN-REFRESH 改排在第 29 列之後（同檔）。
