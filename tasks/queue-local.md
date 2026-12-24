# 本機佇列（`docs/process/autoflow.md` 第 2 節）

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。cargo 名額 2 個，`py` 另計最多 2 個。

| 順序 | TaskID | 角色 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|
| 1 | UX-NAV-GENRE-R3 | swe | 進行中（swe-269） | #545 | — |
| 2 | UX-NAV-SVC-SWITCH | design | 進行中（design-268） | #581 | — |
| 3 | TD-AUTOFLOW-TOOLS | py | 進行中（swe-270） | #582 | — |
| 4 | TD-HOOK-RM-VAR-FIX | py | 進行中（swe-271） | #584 | — |
| 5 | UX-NAV-LANG | design | blocked: PR #563 合併後，用 `--resume` 開回 design-267 | #574 | #563 |
| 6 | TD-NF-MANIFEST-LOG | swe | 需 lead（改到 MSL 解開後的 manifest 處理；lead 寫技術段落、開 issue） | 待開 | — |
| 7 | UX-RATING-NF | swe | 需 lead（新的寫入請求 `SetEntityThumbRating`，NF-OBS-BATCH1 第 71 項；lead 定做法、開 issue） | 待開 | — |
| 8 | UX-REMIND-BILLBOARD | design | 需 lead（做法：主打區要先有詳細資料） | 待開 | — |

2026-12-24 pm：backlog 沒有 pm 能直接寫成 ready 的 swe／design 任務，剩下的都要 lead 的技術段落。請 lead 依序補：TD-NF-MANIFEST-LOG（解開 UX-SKIP-NF）→ UX-RATING-NF → UX-REMIND-BILLBOARD。
