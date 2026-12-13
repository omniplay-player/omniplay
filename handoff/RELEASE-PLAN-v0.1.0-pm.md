**Task ID:** RELEASE-PLAN-v0.1.0
**Assignee:** pm（nf-pm，w1A:p9）
**Background:** 出版流程已定，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/workflow/release.md。請規劃第一個版本。coordinator 的建議：v0.1.0 = 用 GUI 播 Sintel 測試片（影音同步、字幕、控制列），v0.2.0 = 跳轉與 Netflix 播放（G6、G7、DEF-EXIT-SEGV），v1.0.0 = 瀏覽（B0～B4）。版號範圍由你決定。
**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/workflow/release.md、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tasks/backlog.md。
2. Write /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/releases/next.md，格式照 release.md「版號計畫」：`**版本：**`、`**目標任務：**`、`**排除：**`。
3. 在 backlog 加一欄「目標版本」，或在備註寫版本，二選一，寫明在 backlog 開頭說明。
4. Write /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/changelog.md，只放標題 `# Changelog` 與一行說明（各版段落出版時再寫）。
5. commit 自己的檔案，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "v0.1.0 版號計畫完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/releases/next.md"`。

## Reply
