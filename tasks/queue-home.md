# home 佇列（`docs/process/autoflow.md` 第 2 節）

2026-12-27 home 恢復（lead 決定 255，使用者「繼續 home 上面的工作」）。由 `tasks/queue-x1.md` 分回。x1 回到「暫停不用」（autoflow 第 9 節補充 2）：x1 上進行中的項目留在 `tasks/queue-x1.md`，做完再搬回本檔。

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。win-lead 做完 1 項就接下一項，名額 4 個。

「主要檔案」欄（決定 195，autoflow 第 9 節第 6 點）：本機線與 home 線並行，home 的 ready 不少於 4 項。需要 Linux（CDM、Wayland、PipeWire、Linux 播放、Linux 帳號實測）的任務排本機線，其他排 home 線。同一個檔案不給 2 條線同時改：另一條線在改的檔案，排在後面或從它的分支開工（決定 186）。已結束的列寫 `—`。

## 建置上限（決定 217，2026-12-25，使用者要求）

home 是 i7-8700K（6 核 12 執行緒），RAM 31.9 GB。

1. 同一時間只跑 1 個 cargo build、test 或 clippy。4 個名額可以同時寫程式，建置要排隊。
2. 每次建置設 `CARGO_BUILD_JOBS=8`，行程優先權設 BelowNormal。留 4 個執行緒給使用者與其他程式。
3. 17:00～22:00 是使用者使用的時段。這段時間設 `CARGO_BUILD_JOBS=4`，只跑必要的建置。
4. 下面任一種情況成立時，不開始排隊中的下一個建置：
   - 可用記憶體低於 4 GB。
   - 使用者在前景操作，CPU 持續超過 80%。
5. 能交給 PR CI 的 clippy 與 test，都交給 CI。home 只做要實機的建置與驗收。
6. 排隊的方式由 win-lead 定，先用 1 個鎖檔串起來。要改 `tools/` 時，開 py 任務，不由 coordinator 改。
7. peer 在建置開始後會再量 1 次。超過上限時，lead 再調整。

| 順序 | TaskID | 角色 | 主要檔案 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|---|
| 31 | X1-WIN-NF-SUBS-UI | swe | `src/platform/windows/mfcontent.rs`、`mfbrowse.rs` | Merged（5f96b8bb，PR #944）。驗收 3 改回 home 的 win-lead 實機做（決定 255）：使用者在 home 登入；Netflix 租約照決定 151 由 coordinator 代發，1 次 1 個；使用者時段 17:00～22:00 不開視窗。失敗時 pm 判 Redo，另開修正任務，不 revert | #876 | 驗收 3：使用者在 home 登入 |
| 34 | TD-WIN-SEEK-RECOVERY | swe | `src/platform/windows/mfplay.rs`、`mfdash.rs` | pending（一般任務、高風險 PR，決定 259：列上的步驟已經夠派工；`mfplay.rs` 在高風險 PR 的表上，PR 出來時 lead 寫審查重點）：保留規則不變，改 `Remove` 的時機；先量 5 次跳轉的 3 個時間，慢的不是 `Remove` 時停下回報。和第 32 列 #877 同檔：#877 PASS 後從它的分支開工、PR `merge:hold`，或 #877 合併後從 `origin/main`。home 恢復（決定 255）：x1 的 #877 做完後，在 home 由 win-lead 派 | #943 | 第 32 列 PASS |
| 35 | DEF-DSN-WIN-ENTRY | swe | `src/disney_login_browser.rs`、`src/disney_play.rs`、`src/bin/omniplay/commands/disney_open.rs`、`src/disney_catalog.rs` | Merged（fab27aec，PR #1077）。等 home 驗收 6（winni 或 x1，不用帳號）。原紀錄：ready（一般任務，cargo，低優先，lead #1052 留言第 3 點）：Windows 上 Disney+ 在入口就擋：`login disney` 不開瀏覽器，`connect` 不送任何請求，畫面顯示「Windows 版還不支援 Disney+」。Linux 行為不變。home 實機驗收（不用帳號）。lead 補充（PR #1061 review 的 2 點併入）：`src/disney_catalog.rs` 的 `UreqHttp` 也加 `check_os`（Windows 上送請求前回錯誤）；`src/disney_play.rs` 的 `cfg_attr(windows, ignore = ...)` 理由改成「Windows 版不支援 Disney+」 | #1060 | 本機 queue-local 第 266 列 #1052 合併（已達成，75a7d872） |
| 36 | UX-FULLSCREEN-DRAG（Windows 實測） | qa（home 實機，不佔名額） | —（實測，不改程式） | 暫停（home 線暫停中；恢復後由 win-lead 做）：#1187（PR #1188，1918f13e）改了共用的 `src/ui.rs`，Windows 播放器的拖動行為一起改變。全螢幕與最大化各拖動 1 次：視窗移動、播放不中斷；放開後在雙擊時間內再按下不拖動 | #1187 | home 線恢復 |
| 30 | TD-LOGIN-BROWSER 實機 | win-lead | —（實機） | 3 項中 2 項 PASS（win-lead 23:05）。第 3 項要使用者本人登入，等使用者時段 | #792 | — |
| 29 | X1-WIN-LOGIN | swe | — | Merged（5f9a5d13）。實機驗收改回 home（決定 255），win-lead 做。lead 決定 237：`--paste` 不適用（Windows 用專用瀏覽器登入），登入後讀目錄照 win-lead 清單第 3 步驗；第 4 步後 qa 在 Linux 播 1 部 Disney+ 確認名額（其間 Disney+ 租約不發給別人）；第 5 步睡眠另約時間 | #744 | — |
| 26 | DEF-WIN-CONSOLE | swe | `src/bin/omniplay/main.rs`、`src/platform/windows.rs`、`assets/windows/README.txt` | Merged（PR #694）。實機驗收 3 PASS（模擬雙擊，win-lead 23:05） | #692 | — |
| 1 | UX-CARD-ART 合併 main | swe | — | Merged（aeb596fe，PR #556） | #552 | — |
| 2 | X1-windows-play 試驗 | win-lead | —（實機） | 完成（#534 第 49 則）：只剩 (4)，見第 18 列 | #534 | — |
| 3 | DEF-WIN-SEEK-STALL | swe | `src/platform/windows/mfbrowse.rs` | Merged（PR #685）。#575 保持開啟（不宣稱修好） | #575 | — |
| 4 | TD-WIN-PLAYER-FOLLOWUP | swe | `src/platform/windows/mf*.rs`、`nfsession.rs` | Merged（PR #630，第 1、2、4、5 項）。#576 已由 `Closes` 關閉，第 3 項由第 27 列 #732 追蹤 | #576 | — |
| 5 | TD-WIN-PLAY-VERIFY | swe | — | Merged（d237ea3a，PR #631）。win-lead 實機驗收 | #529 | — |
| 7 | X1-WIN-NF-TRACKS | win-lead | — | Merged（a1d4fde8，PR #595），只有文件，Done。字幕修正見第 13 列 | #594 | — |
| 8 | X1-WIN-PKG | swe | — | 移到 `tasks/queue-local.md`（CI 可驗，home 名額已滿，決定 189 第 1 點） | #624 | X1-windows-ui 已合併 |
| 9 | DEF-WIN-APPEND-QUOTA | swe | `src/platform/windows/mfbrowse.rs` | Merged（d8be40ad，PR #764）。實機 PASS（win-lead） | #625 | #685（PASS） |
| 10 | X1-WIN-DSN-FEAS | win-lead | —（實機觀察，文件） | 可派（home 恢復，決定 255，win-lead）：第 2 步（第 1 步 PASS）：使用者時段以外，使用者自己在 home 的 Edge 登入 Disney+；開始前 win-lead prompt lead 領 Disney+ 租約；照 #627 lead 留言多記 `/v7/playback/{scenario}` 的 DRM 與解析度欄位。#629 合併時 #627 會被關閉，pm 重新開啟 | #627 | #629 合併 |
| 11 | X1-WIN-AUTOUPDATE | swe | — | 移到 `tasks/queue-local.md`（lead，本機 cargo，#644） | #644 | — |
| 12 | X1-WIN-NF-AUDIO | swe | — | Merged（7029520c，PR #643）。實機驗收改回 home（決定 255）：win-lead 測 REQ-XPL-035 (3) | #640 | — |
| 13 | X1-WIN-NF-SUBS | swe | `src/msl.rs`（`WINDOWS_PROFILES`） | Merged（ef0721cd，PR #754）。實機 PASS（win-lead） | #747 | X1-WIN-NF-AUDIO（PASS） |
| 14 | TD-MERGE-GROUP | swe | — | Merged（3c7ad86b，本機 swe-302） | #661 | — |
| 15 | TD-ORG-PATHS | swe | — | Merged（d8ff05fc，本機 swe-303） | #659 | — |
| 16 | TD-CI-RELEASE-LINUX | swe | — | Cancelled（lead `release-prs-205.md`：併進 #648；PR #679 與 #655 已關閉） | #655 | #648 PASS |
| 17 | TD-MERGE-QUEUE | swe | — | Cancelled（lead `release-prs-205.md`：決定 192 後不需要 merge queue；PR #675 與 #666 已關閉） | #666 | #664 合併、#648 PASS |
| 18 | X1-WIN-SLEEP-TEST | win-lead | —（實機） | 可派（home 恢復，決定 255，win-lead 實機）：使用者同意的時段，不在 17:00～22:00；需要 Netflix 租約（決定 151，coordinator 代發）；用喚醒排程。X1-windows-play 只剩的 (4) | #672 | — |
| 19 | UX-MERGED-LIST | design | — | 移回 `tasks/queue-local.md` 第 19 列（lead `local-fill-195b.md`：`src/browse.rs` 只給本機線） | #615 | #614 PASS |
| 20 | DOC-0200-USAGE | py（文件） | — | Merged（77a4b8d0，PR #681） | #674 | PR #620、#651、#662 已合併 |
| 21 | TD-CI-WIN-CLIPPY | swe | — | Merged（30144dc8，PR #731） | #673 | — |
| 22 | UX-SKIP-WEB-RULES | design | `src/player_skip.rs`（控制列顯示狀態只讀） | Merged（PR #683）。驗收 (1)～(5)、(7) 由 qa 做 | #680 | — |
| 23 | UX-DETAIL-DSN | design | — | Merged（fb24451b，PR #697） | #686 | — |
| 24 | UX-DETAIL-DSN-WATCHLIST | design | — | Cancelled（決定 196 第 1 點） | 待開 | — |
| 25 | UX-WINDOW-STATE | swe | — | 移到 `tasks/queue-local.md` 第 50 列（要改 `src/browse.rs` 的呼叫點，`src/browse.rs` 只給本機線） | #688 | — |
| 27 | TD-WIN-SWITCH-AUDIO | swe | `src/platform/windows/mfbrowse.rs`、`mfmedia.rs` | Merged（727fb384，PR #875）。實機驗收改回 home（決定 255），win-lead 做 | #732 | #764 PASS |
| 28 | DOC-WIN-REFRESH | py（文件） | `docs/platforms/windows/install.md`、`docs/usage.md`（和第 20 列同檔） | 程式部分移到 `tasks/queue-local.md` 第 80 列（home 全部暫停）。X1-WIN-LOGIN 已合併，只等 #681 | #739 | 第 20、29 列 |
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
2026-12-25 pm：#694、#685、#630、#683 已合併（#575 保持開啟，#576 照預期關閉）。#643 合併時衝突，退回 home 作者合併 main（已在 #534 轉 win-lead）。第 9 列改從 `origin/main` 開工。
2026-12-25 pm：第 5 列 Merged（#631）。第 29 列 X1-WIN-LOGIN 由 coordinator 派本機 swe-355。home ready：第 9、10、13、18 列（第 27 列等第 9 列派出）。
2026-12-25 pm：win-lead 的 Claude Code 登入失效（OAuth token revoked，#534 coordinator 留言），home 暫停派工。恢復前 home 的 ready 列不動；能不能改排本機線（只靠 CI 驗、實機驗收等 win-lead）請 lead 判斷。
2026-12-25 pm：#697 UX-DETAIL-DSN CI 失敗退回 home 作者（#686 留言，已在 #534 轉 win-lead；home 暫停中）。
2026-12-25 pm：第 9、27、13 列改排本機（queue-local 第 76～78 列）。第 16、17 列 Cancelled，PR #679、#675 與 issue #655、#666 已關閉。
2026-12-25 pm（lead）：home 恢復。第 9、27、13 列移回 home，win-lead 派。第 9 列先派，第 27 列等 #625 PASS 後從它的分支開工。第 13 列只改 `src/msl.rs`，和第 9 列不同檔。
2026-12-25 pm（lead 確認）：排序照檔案定：第 9 列先派，第 27 列等 #625 PASS，第 13 列可以和第 9 列同時派。第 13 列 review 風險高。
2026-12-25 pm（lead 急）：使用者要求 home 全部暫停（有人在使用），等 peer 通知才恢復。win-lead 不派工。第 9、27、13、20、28 列的程式部分改排本機（queue-local 第 76～80 列）。第 10、12、18、21、23 列暫停。
2026-12-25 pm（lead 判斷）：第 12 列（#643 合併 main）、第 23 列（#697 CI 修正）改排本機第 81、82 列。第 21 列 #731 已 PASS 交 platform-merge。
2026-12-25 pm：home 暫停期間不轉給 win-lead（#534 不再留言），等恢復再一次轉。#643（#640）、#697（#686）、#681（#674）的退回內容已在各 issue。home 的 PR 重送時 platform 照常審查。
2026-12-25 pm（lead `r796.md` 第 4 點）：新增第 30 列 TD-LOGIN-BROWSER 的 Windows 實機驗收（Edge 登入）。home 恢復後才轉給 win-lead。
2026-12-25 pm（platform-merge）：#576 被 #630 的 `Closes` 關閉後又重新開啟。第 3 項 `switch_audio` 已由第 27 列 TD-WIN-SWITCH-AUDIO #732 追蹤，#576 不保留，再次關閉並指向 #732。
2026-12-25 pm（lead `home-resume.md`，使用者 22:15）：home 恢復。本機代排的第 77 列 TD-WIN-SWITCH-AUDIO 移回第 27 列（win-lead 派）。第 9、13 列的實機驗收、第 26、29、30 列的實機檢查改成 ready。#754、#764 的 `merge:hold` 等 win-lead 驗過。WIN-V0202-ACCEPT 照 lead 已交本機 qa（本機第 144 列），win-lead 不重做。
2026-12-25 pm（lead 決定 217）：表格前加「建置上限」節。
2026-12-25 pm（win-lead #534 23:05）：第 9、13 列實機 PASS，等拿掉 `merge:hold`。第 26 列驗收 3 PASS。第 30 列 2/3 PASS，第 3 項等使用者。#640 REQ-XPL-035 (3) PASS。新增第 31 列 X1-WIN-NF-SUBS-UI #876、第 32 列 DEF-WIN-SEEK-END #877。
2026-12-26 pm：第 9、13、27 列已合併（#764、#754、#875）。第 31 列 #876、第 32 列 #877 改 ready。
2026-12-26 pm（lead `home-pause.md`，使用者要求）：home 暫停。第 31、32 列（原本可派）與第 29、27、12 列（等實機驗收）改暫停，不改派到 winni。恢復由 lead 通知。本機照常。
2026-12-26 pm（lead 決定 235）：由 `tasks/queue-home.md` 併成本檔。第 31、32 列改 ready（x1）；第 29、27、12 列的實機驗收改在 x1。第 10、18 列照舊暫停，由 win-lead 判斷能不能在 x1 做。
2026-12-26 pm（win-lead #534 交接）：新增第 33 列 DEF-WIN-LOGIN-10053、第 34 列 TD-WIN-SEEK-RECOVERY（都等 lead）。第 31 列 #876、第 32 列 #877 早已登錄。
2026-12-26 pm（lead `lead-x1-534-answer.md`）：第 33 列開 #942（ready），第 34 列開 #943（等第 32 列 PASS）。第 29 列 #744 的 2 項補驗和 #627、#672 一起請使用者配合。
2026-12-26 pm（coordinator 轉 win-lead）：第 31～33 列改 In Progress（x1 swe-454～456）。
2026-12-26 pm（coordinator）：命名規則：x1 新 agent 用 `x1-` 字首（x1-swe-460 起），本機從 swe-457 起，N 全域不重複。
2026-12-27 pm（lead 決定 255）：home 恢復，由 `tasks/queue-x1.md` 分回本檔。第 31、29、27、12 列的實機驗收改回 home。第 10、18 列改可派（使用者時段規則）。第 34 列等 x1 的第 32 列 #877。第 32、33 列（x1 進行中）留在 `tasks/queue-x1.md`，做完再搬回。
2026-12-28 pm（lead 決定 259）：第 34 列 #943 改成一般任務（高風險 PR），前提照舊。
2026-12-28 pm（lead #1052 留言）：登錄第 35 列 DEF-DSN-WIN-ENTRY #1060（等本機 #1052 合併）。
2026-12-28 pm（lead #1060 補充）：第 35 列 #1060 併入 PR #1061 review 的 2 點，Scope 加 `src/disney_catalog.rs`。
2026-12-28 pm：第 35 列 #1060 改 ready（#1052 合併，75a7d872）。
2026-12-27 pm（platform-merge）：第 35 列 #1060 合併 fab27aec，驗收 6 交 win-lead（#534）。
2026-12-27 pm（唯讀分頁轉使用者通知）：home 線暫停，使用者要暫時使用 home（`~/.cache/omniplay/watchdog/paused-home`）。不在 home 開視窗、送輸入或做實機測試。#1060 驗收 6、#877、#942、#627、#463 等恢復後再做。已在 #534 通知 win-lead。
2026-12-28 pm（platform-merge，architect `arch-1187-scope.md`）：新增第 36 列 UX-FULLSCREEN-DRAG 的 Windows 實測（#1187），home 恢復後由 win-lead 做。
