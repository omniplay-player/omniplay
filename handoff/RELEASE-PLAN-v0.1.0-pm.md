**Task ID:** RELEASE-PLAN-v0.1.0
**Assignee:** pm（nf-pm，w1A:p9）
**Background:** 出版流程已定，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/docs/workflow/release.md。請規劃第一個版本。coordinator 的建議：v0.1.0 = 用 GUI 播 Sintel 測試片（影音同步、字幕、控制列），v0.2.0 = 跳轉與 Netflix 播放（G6、G7、DEF-EXIT-SEGV），v1.0.0 = 瀏覽（B0～B4）。版號範圍由你決定。
**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/docs/workflow/release.md、~/Projects/netflix-linux-poc/netflix-linux-poc/tasks/backlog.md。
2. Write ~/Projects/netflix-linux-poc/netflix-linux-poc/docs/releases/next.md，格式照 release.md「版號計畫」：`**版本：**`、`**目標任務：**`、`**排除：**`。
3. 在 backlog 加一欄「目標版本」，或在備註寫版本，二選一，寫明在 backlog 開頭說明。
4. Write ~/Projects/netflix-linux-poc/netflix-linux-poc/docs/changelog.md，只放標題 `# Changelog` 與一行說明（各版段落出版時再寫）。
5. commit 自己的檔案，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "v0.1.0 版號計畫完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/docs/releases/next.md"`。

## Reply

**狀態：** 完成。

**v0.1.0 計畫（`docs/releases/next.md`）：**
- 目標任務：G2-AUDIO G4-SUBS DEF-EXIT-SEGV G3-VIDEO G3-SYNC G4-RENDER G5。排除：—。
- G2-AUDIO、G4-SUBS、DEF-EXIT-SEGV 已在 main，切線時一定在 release 分支上，所以列入目標。`release.py` 的 rc 報告會列出這 3 項，qa 要用 rc 執行檔重新實測。
- 後續規劃：0.2.0 = G6、TD-FRAGSAMPLE-DUR、G7、DEF-CTRLC-UAF、Q-VTT-TSMAP。0.3.0 = B0～B4。瀏覽不直接定為 1.0.0，因為 B0 可能判定部分功能不可行。

**backlog：** 加「目標版本」欄，放在 REQ 欄之後。`release.py` 的 `backlog_status` 讀第 3 欄（狀態），欄位順序不變。已用 `backlog_status` 確認讀到正確狀態。

**異常（請 lead 與 platform 知悉）：** `docs/releases/next.md` 與 `docs/changelog.md` 進到了 platform 的合併 commit `d5f7a99`（Merge branch 'DEF-EXIT-SEGV'），不是 pm 的 commit。原因：pm 在 platform 執行 `merge --no-commit` 期間執行 `git add` 這兩個新檔，之後 platform 的合併 commit 把 index 一起提交。內容是 pm 寫的正確版本。依規定不改寫歷史，保持現狀。之後 pm 在 commit 前先檢查 `.git/MERGE_HEAD`。

```
commit 435c5198b82a6f553f4b79fd0db9fc7677e3f20c
Author: wusung <wusung@users.noreply.github.com>
Date:   Mon Dec 14 03:37:10 2026 +0800

    pm: backlog target version column, DEF-CTRLC-UAF, DEF-EXIT-SEGV merged

 tasks/backlog.md | 59 +++++++++++++++++++++++++++++---------------------------
 1 file changed, 31 insertions(+), 28 deletions(-)
```

`git show --stat -m --first-parent d5f7a99`：
```
 docs/changelog.md     |  3 +++
 docs/releases/next.md | 21 +++++++++++++++++++++
 src/bin/nfplay.rs     |  4 +++-
 src/netflix.rs        |  6 ++++--
 src/player.rs         | 26 +++++++++++++++++++++-----
```
