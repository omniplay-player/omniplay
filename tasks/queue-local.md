# 本機佇列（`docs/process/autoflow.md` 第 2 節）

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。cargo 名額 2 個，`py` 另計最多 2 個。

| 順序 | TaskID | 角色 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|
| 1 | UX-NAV-GENRE-R3 | swe | 進行中（swe-269） | #545 | — |
| 2 | UX-NAV-SVC-SWITCH | design | 進行中（design-268） | #581 | — |
| 3 | TD-AUTOFLOW-TOOLS | py | ready | #582 | — |
| 4 | UX-NAV-LANG | design | blocked: PR #563 合併後，用 `--resume` 開回 design-267 | #574 | #563 |
