**Task ID:** KICKOFF-pm
**Assignee:** pm（nf-pm，w1A:p9）
**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/plan.md、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/player/plan.md。
2. 用 Write 建立 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tasks/backlog.md：一列一個任務，欄位 ID、說明、狀態、負責、REQ、備註。依現況登錄：
   - G0 Done；G2-AUDIO、G3-VIDEO In Progress；G4-SUBS In Progress（審查中）。
   - Pending：G3-SYNC、G4-RENDER（字幕繪製）、G5、G6、G7、B0～B4（依 plan.md）。
   - 缺陷：DEF-EXIT-SEGV（`nfplay test-play` 結束時 SIGSEGV，triage 調查中）。
   - 待確認：Netflix `webvtt-lssdh-ios8` 是否需要套用 X-TIMESTAMP-MAP 偏移（G7 時 qa 實測）。
3. sa 寫完需求後會通知你，到時把 REQ-ID 填進 REQ 欄。
4. commit：`git -C /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc commit -m "pm: backlog" -- tasks/backlog.md`（新檔先 git add 該檔），在 Reply 區貼 `git log -1 --stat`。
5. 通知 lead：`herdr agent prompt w1A:p8 "backlog 已建立，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tasks/backlog.md"`。

## Reply
