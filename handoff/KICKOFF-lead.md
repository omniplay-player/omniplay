**Task ID:** KICKOFF-lead
**Assignee:** lead（nf-lead，w1A:p8）
**Background:** 分工從今天起改成完整角色（見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md）。之前由 coordinator 暫代 lead，已派出的工作由你接手。
**目前狀態:**
| 任務 | 執行者 | 狀態 |
|---|---|---|
| G2-AUDIO | swe-1（w1A:p4），worktree /home/foxdie/Projects/netflix-linux-poc/wt/G2-AUDIO-swe-1/netflix-linux-poc | 開發中 |
| G3-VIDEO | swe-2（w1A:p5），worktree /home/foxdie/Projects/netflix-linux-poc/wt/G3-VIDEO-swe-2/netflix-linux-poc | 開發中 |
| G4-SUBS | nf-swe-3（w1A:p6）已完成，commit 37bc91f | review 審查中（nf-review，w1A:p7），判定會寫在 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-SUBS-review.md 的 Reply 區 |
**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/spec.md、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/plan.md、三張交接單 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G2-AUDIO.md、G3-VIDEO.md、G4-SUBS.md。
2. swe-1、swe-2 的交接單寫的通知對象是 w1A:p2（coordinator）。coordinator 收到會轉給你，你不用改它們的交接單。
3. 等 review 結束：背景執行 `herdr agent wait w1A:p7 --until idle`。結束後讀 G4-SUBS-review.md 的判定，依 AGENTS.md 流程第 7 步處理（PASS 通知 platform w1A:pC；FAIL 退回 nf-swe-3）。
4. 預寫 G3-SYNC 交接單（影片依音訊時鐘同步，plan.md G3 後半，含第一次效能量測），G2-AUDIO 與 G3-VIDEO 都合併後再派。
5. triage 會送來 DEF-EXIT-SEGV 的修正建議，由你決定是否派 swe。
6. 在本檔 Reply 區寫 Received 與你的計畫，不用通知 coordinator。

## Reply
