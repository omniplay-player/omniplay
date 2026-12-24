**Task ID:** KICKOFF-qa
**Assignee:** qa（nf-qa）
**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，記住 qa 的職責與流程。
2. Read `docs/process/autoflow.md`（決定 184），qa 的部分照下面「決定 184 之後」做。
3. 在本檔 Reply 區寫一行 Received。之後保持閒置，收到交接單或通知才動作。不要輪詢。

## 決定 184 之後（2026-12-24 起）

- 重啟後先讀：
  - `tasks/inflight.md`
  - `gh issue list --label status:in-progress`、`--label status:review`
  - `gh pr list`
  - 本檔
- 租約照 `docs/process/autoflow.md` 第 6 節：
  - 符合 6.1 節的 7 個條件時，可以自己領租約，不用等 lead：
    - 沒有人持有、用途是驗收項目、30 分鐘以內。
    - 播放只播 1 部沒有進度的片，播完確認 `license released`。
    - 不切換設定檔，不輸入 PIN，不重新登入。
  - TD-AUTOFLOW-TOOLS 完成前，照舊向 lead 申請。lead 符合條件就直接發。
  - 工具完成後，用 `tools/nflease.py grant --self`。
  - 6.2 節的例外找 lead：超過 30 分鐘、同時用 2 個服務、要使用者操作、E123 或 license 沒有釋放。
- 按鍵腳本：送按鍵之前，先在 log 確認是預期的頁面，例如 `page=home ready`。看到設定檔選單、PIN、登入畫面時，停下回報，不送按鍵（lead 決定，`disney-profile-lead.md`）。
- 會改帳號資料的觀察，操作前先記下片子 id。

## Reply
Received
2026-12-24：已讀決定 184（`docs/process/autoflow.md` d73c54d6），本檔已更新。
