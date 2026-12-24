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

## 決定 191 之後（CI 優先，2026-12-24 起）

- 規則見 `docs/process/autoflow.md` 第 4.4 節與 `handoff/KICKOFF-lead.md` 的決定 191。
- qa 的實測不變。帳號、租約、license 的實測與看畫面的檢查留在本機。
- 單元測試的結果看 PR 的 CI 與 platform 的測試報告。qa 不在本機重跑 `cargo test --release`。報告裡寫 CI 的 run 與 job 結果。
- 本機 build 只在要實際執行時做：帳號實測、假資料的畫面檢查、需要 CDM 的播放。
- rc 執行檔的來源：
  - TD-CI-RELEASE-LINUX 完成前：照現在的做法，`omniplay-rc` 是本機 build。
  - 完成後：`omniplay-rc` 是 CI 的 Arch 容器建的產物。報告的版本行寫 rc 的 tag 與 commit。

## v0.19.0 最終 rc 待辦

- 最終 rc 是 UX-NAV-GENRE-R3 pick 後的 rc。pm 通知後，確認 `omniplay-rc` 指向它。
- 照 `handoff/RC-v0.19.0-pm.md` 第 3 節驗 11 個任務。版本行寫最終 rc。
- 使用者登入與 DEF-DSN-IDENTITY-REFRESH：照 lead 的 `wt/lead-build/rc0190-final-user-session.md`。
  - 第 1 步：領 Disney+ 租約，用 `omniplay-rc` 開 browse（真的設定目錄），確認首頁與設定檔 #2，再通知 lead「可以開始使用者登入」。
  - 換新的檢查：每 20 分鐘領 1 次 5 分鐘的租約，browse 不播放，最多 12 次。
- DSN-AUDIO-PREF：設定檔維持 #2，做法見 `docs/qa/DSN-AUDIO-PREF.md` 的「最終 rc 的驗法」。

## Reply
Received
2026-12-24：已讀決定 184（`docs/process/autoflow.md` d73c54d6），本檔已更新。
