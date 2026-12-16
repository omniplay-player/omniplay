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

### qa-2 第 1 批問的 5 項（pm 判定，2026-12-17）

qa-2 的進度：`wt/lead-build/qa2-progress.md`。下列 5 項都不增加播放次數：

| 任務 | 處理 |
|---|---|
| DEF-CDM-CERT-BLOCK | DSN-ACCT-1 的 Netflix 播放中確認 `license ok`、跳轉、`license released` |
| D1-LOGIN | Disney+ 真實登入記「未驗證」，和 DEF-DSN-LOGIN 相同 |
| DEF-DSN-DEEPLINK、DEF-DSN-MEDIA | 用 DSN-ACCT-1 的 Disney+ 播放 log 確認，看 `getDeeplink` 與 `mediaPayload` 的結果 |
| DEF-DSN-MULTIMAP | DSN-ACCT-1 的 Disney+ 播放能選到多段 map 的片時一起確認。選不到時記「未驗證」 |
| DEF-SUB-MENU-SCROLL（第 2 批） | DSN-ACCT-1 的 Disney+ 播放中開字幕面板，捲到最下面，選到「關閉」。截圖 1 張 |
| G6-SEEK-FIX2（第 4 批） | DSN-ACCT-1 的 Netflix 播放中跳轉 1 次，記第 1 個片段的大小。可以和 DEF-CDM-CERT-BLOCK 的跳轉同一次。做不到時記「未驗證」 |

## 3. pm 的判定

- 每份 rc 報告出來後，pm 判 Done 或 Redo。
- 預先定好的規則（TD-DSN-KIDS、DEF-DSN-MULTIMOOF、DEF-DSN-PROGRESS、DEF-DSN-SHOWKIND、D1-PROFILE、P2）見各任務在 `tasks/backlog.md` 的備註。
- 全部判定後，pm 寫 `docs/changelog.md` 的 v0.4.0 段落，再通知 platform promote。

## 4. 進度（2026-12-17 01:1x）

- qa-2 完成 55/55，FAIL 0 份（`wt/lead-build/QA2-RC040.md` 的 Reply）。
- 38 份是完整報告，pm 已判定，promote 條件已滿足。
- 17 份等 qa 的帳號一節：D1-CATALOG、D1-PLAY、D1-PROFILE、TD-DSN-KIDS、M1、M2、M3、M5、P2、TD-NF-PRF-STALE、DEF-DSN-PROGRESS、DEF-DSN-MULTIMOOF、DEF-DSN-SHOWKIND、TD-DSN-PLAY-NITS、DEF-UX-NEXT-TRANSITION、D1-LOGIN-BROWSER、DEF-DSN-LOGIN。
- 第 2 節的表列出併進 DSN-ACCT-1 的確認項目。
- rc 不含 `nfpoc`（REQ-CLI-013）。TD-ONEBIN-SPLIT、TD-RENAME-DIRS、DEF-CDM-CERT-BLOCK 的 `nfpoc` 步驟不做，pm 接受。
