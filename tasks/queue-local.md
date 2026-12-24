# 本機佇列（`docs/process/autoflow.md` 第 2 節）

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。cargo 名額 2 個，`py` 另計最多 2 個。

| 順序 | TaskID | 角色 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|
| 1 | UX-NAV-GENRE-R3 | swe | PR #585 已開（swe-269 已關 tab），交 platform。0.19.0 修正，合併後 pick | #545 | — |
| 2 | UX-NAV-SVC-SWITCH | design | PR #583 已開（design-268 已關 tab），交 platform | #581 | — |
| 3 | TD-AUTOFLOW-TOOLS | py | PR #590 已開（swe-270 已關 tab），交 platform | #582 | — |
| 4 | TD-HOOK-RM-VAR-FIX | py | 進行中（swe-271） | #584 | — |
| 5 | TD-NF-MANIFEST-LOG | swe | 進行中（swe-272） | #586 | — |
| 6 | UX-NAV-LANG | design | 進行中（design-267 開回，合併 origin/UX-NAV-NEW 與 main） | #574 | — |
| 7 | TD-DEV-PROFILE-SIZE | swe | 進行中（swe-274） | #596 | — |
| 8 | DEF-DSN-EXTXMAP-LIMIT | swe | 進行中（swe-273） | #591 | — |
| 9 | DEF-PLAY-ERRMSG-CAUSE | swe | blocked: 和 #591 改同檔，DEF-DSN-EXTXMAP-LIMIT 合併後派 | #592 | #591 |
| 10 | UX-RATING-NF | swe | 進行中（swe-276） | #589 | — |
| 11 | UX-REMIND-BILLBOARD | design | blocked: PR #554 合併後（做法：主打區 Falcor 多讀 `inRemindMeList`） | #588 | #554 |
| 12 | TD-AGENTCLOSE-FAILHEAD | py | 進行中（swe-275） | #598 | — |
| 13 | TD-HOOK-RMDIR | py | blocked: PR #587（TD-HOOK-RM-VAR-FIX）合併後，改同一個 `rm_guard.py` | #599 | #587 |

2026-12-24 pm：backlog 沒有 pm 能直接寫成 ready 的 swe／design 任務，剩下的都要 lead 的技術段落。請 lead 依序補：TD-NF-MANIFEST-LOG（解開 UX-SKIP-NF）→ UX-RATING-NF → UX-REMIND-BILLBOARD。
2026-12-24 lead 開 issue：TD-NF-MANIFEST-LOG #586（ready）、UX-REMIND-BILLBOARD #588（等 PR #554）。UX-RATING-NF 仍需 lead。
2026-12-24 lead：UX-RATING-NF 開 issue #589（ready）；UX-NAV-LANG 不等 #563，改 ready。
2026-12-24 pm：backlog 沒有 `py` 角色（只改 Python 或文件）的 Pending 任務，py 名額先空著。有新的工具或文件任務時補進來。
2026-12-24 lead 開 issue：DEF-DSN-EXTXMAP-LIMIT #591、DEF-PLAY-ERRMSG-CAUSE #592（改同檔，先後派）。pm 排序：#591 排第 1 個 ready。
2026-12-24 lead 決定 185：TD-DEV-PROFILE-SIZE #596（`Cargo.toml` 縮小 dev profile 的 debug info），排在 ready 的最前面。
2026-12-24 lead：新 py 任務 TD-AGENTCLOSE-FAILHEAD #598（`tools/agent_close.py` 的缺口），內文已齊，ready。
2026-12-24 lead：新 py 任務 TD-HOOK-RMDIR #599（rm_guard 涵蓋 rmdir），等 PR #587 合併。
