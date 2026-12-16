# pm → qa：v0.4.0-rc.1 的 promote 條件（2026-12-17）

**rc：** `v0.4.0-rc.1`，`release/v0.4.0` @ `526e24b`。執行檔 `~/.local/bin/omniplay-rc`。platform 的報告：`docs/releases/v0.4.0-rc.1.md`（d733c6e）。

## 1. 要有 rc 報告的任務

- `docs/releases/next.md`「已切線」表 0.4.0 列的 55 個任務，每個都要有寫明 `**版本：** v0.4.0-rc.1` 的 qa 報告。main 上的報告不算。
- DEF-CDM-PRIVACY 隨 D1-HLS（`072b4a4`）合併，rc 的任務清單沒有單列。報告仍要寫，和 D1-HLS 放在同一份也可以。
- 下列項目不用 rc 報告：
  - rc 任務清單中的研究任務（X0-*、X1-*、R-*、Y-ADS）。
  - 開發工具（PATROL-LEAD、NF-LEASE-TRIAL、LEASE-2WAY、BRAND-ICONS）。
  - D1-LOGIN-IDENTITY-2 與 DEF-DSN-LOGIN2：這 2 個是 D1-LOGIN-IDENTITY、DEF-DSN-LOGIN 的第 2 段分支，不另寫報告。
- TD-P2-FLAKY 只改測試。在 rc 的 commit 連跑這個測試 200 次，結果寫進 1 份報告就夠。

## 2. 帳號實測

- 項目照 `handoff/ACCT-TESTS-pm.md` 與 DSN-ACCT-1，改用 rc 的執行檔。
- 決定 103 的例外照 `handoff/ACCT-TESTS-pm.md` 記「未驗證」：
  - 2 個服務的設定檔切換。
  - 兒童設定檔。
  - D1-LOGIN-BROWSER 的真實登入。
- 下列 2 項要使用者操作，也記「未驗證」，promote 不等使用者（lead 建議 `wt/lead-build/rc040-exceptions.md`，pm 同意）：
  - 真實帳號的 PIN 輸入（REQ-PRF-015、016）。`--fake` 的 PIN 驗收照做。
  - DEF-DSN-LOGIN 的真實密碼登入。
- 使用者之後用正式版確認時，有問題再開缺陷。
- Disney+ 的網頁版比對照常做（決定 103 更新）。
- DEF-UX-NEXT-TRANSITION：Netflix 真實影集的連續 2 集與跨季，用 rc 實測。

## 3. pm 的判定

- 每份 rc 報告出來後，pm 判 Done 或 Redo。
- 預先定好的規則（TD-DSN-KIDS、DEF-DSN-MULTIMOOF、DEF-DSN-PROGRESS、DEF-DSN-SHOWKIND、D1-PROFILE、P2）見各任務在 `tasks/backlog.md` 的備註。
- 全部判定後，pm 寫 `docs/changelog.md` 的 v0.4.0 段落，再通知 platform promote。
