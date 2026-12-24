# 本機佇列（`docs/process/autoflow.md` 第 2 節）

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。cargo 名額 2 個，`py` 另計最多 2 個。

| 順序 | TaskID | 角色 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|
| 1 | UX-NAV-GENRE-R3 | swe | PR #585 已開（swe-269 已關 tab），交 platform。0.19.0 修正，合併後 pick | #545 | — |
| 2 | UX-NAV-SVC-SWITCH | design | PR #583 已開（design-268 已關 tab），交 platform | #581 | — |
| 3 | TD-AUTOFLOW-TOOLS | py | 進行中（swe-270） | #582 | — |
| 4 | TD-HOOK-RM-VAR-FIX | py | 進行中（swe-271） | #584 | — |
| 5 | TD-NF-MANIFEST-LOG | swe | 進行中（swe-272） | #586 | — |
| 6 | UX-NAV-LANG | design | blocked: PR #563 合併後，用 `--resume` 開回 design-267 | #574 | #563 |
| 7 | UX-RATING-NF | swe | 需 lead（新的寫入請求 `SetEntityThumbRating`，NF-OBS-BATCH1 第 71 項；lead 定做法、開 issue） | 待開 | — |
| 8 | UX-REMIND-BILLBOARD | design | blocked: PR #554 合併後（做法：主打區 Falcor 多讀 `inRemindMeList`） | #588 | #554 |

2026-12-24 pm：backlog 沒有 pm 能直接寫成 ready 的 swe／design 任務，剩下的都要 lead 的技術段落。請 lead 依序補：TD-NF-MANIFEST-LOG（解開 UX-SKIP-NF）→ UX-RATING-NF → UX-REMIND-BILLBOARD。
2026-12-24 lead 開 issue：TD-NF-MANIFEST-LOG #586（ready）、UX-REMIND-BILLBOARD #588（等 PR #554）。UX-RATING-NF 仍需 lead。
