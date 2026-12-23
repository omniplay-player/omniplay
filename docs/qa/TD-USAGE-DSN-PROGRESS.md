# qa 報告：TD-USAGE-DSN-PROGRESS

- **Issue：** #458（PR #459，和 DEF-EPISODE-ROW-STALE 同一個 PR）
- **合併 commit：** `b2af9aa0`（0.10.0）
- **版本：** v0.10.0-rc.1（`0549f868`）
- **日期：** 2026-12-23
- **方式：** `handoff/RC-v0.10.0-pm.md` 第 2 節。讀 `release/v0.10.0`（`0549f868`）的 `docs/usage.md`。main 上的確認引用 `docs/qa/DEF-EPISODE-ROW-STALE.md`（commit `02fb9941`）。
- **判定：** PASS。

| 條件 | 結果 | 判定 |
|---|---|---|
| 舊句已刪除 | `release/v0.10.0` 的 `docs/usage.md` 中，「沒有進度資料的服務」0 處 | PASS |
| 新句 | 第 1300 行：「Disney+ 用服務的 `userState` 進度選集，規則和上面相同。詳細頁的左欄與進度行顯示要播的集。」 | PASS |
| 位置 | 在「播放鍵要播的集」規則 1～4 與自動換季的說明之後，`play pick` 的 log 說明之前 | PASS |
| 只改 1 句 | `b2af9aa0` 的合併 commit 中，`docs/usage.md` 是 1 行刪除、1 行新增（`02fb9941` 的報告） | PASS |

- 新句和實測的行為一致：
  - Disney+ 依 `userState` 選集，詳細頁的集名列與進度行是播放鍵要播的那一集。
  - 實測見 `docs/qa/DEF-EPISODE-ROW-STALE.md` 的假資料與 Disney+ 帳號一節。
