**Task ID:** KICKOFF-sa
**Assignee:** sa（nf-sa，w1A:pA）
**Background:** 把 GUI 播放器的需求寫成可驗收的 REQ。對標一般串流網站播放器的操作習慣，但介面不得使用 Netflix 商標、logo、品牌配色。
**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/spec.md、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/plan.md。
2. 用 Write 建立 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/requirements/player.md（第一階段：播放器）。每條需求：REQ-ID（`REQ-PLAY-NNN`）、敘述、驗收條件（可量測，寫明用什麼指令或操作驗證）、對應里程碑（G1～G7）。涵蓋：播放與暫停、跳轉（拖動、±10 秒）、音量與靜音、全螢幕、字幕語言選擇與關閉、音軌選擇、快捷鍵、錯誤訊息（E123、網路中斷）、結束時釋放 license、效能目標、安全界線。
3. 用 `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs <檔>` 檢查，修到 0 個 finding。
4. commit：`git -C /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc commit -m "sa: player requirements" -- docs/requirements/player.md`（新檔先 git add 該檔），在 Reply 區貼 `git log -1 --stat`。
5. 通知 pm：`herdr agent prompt w1A:p9 "REQ 已完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/requirements/player.md"`。

## Reply
