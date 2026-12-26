**Task ID:** KICKOFF-architect
**Assignee:** architect（nf-architect）
**Steps:**
1. 讀 `AGENTS.md`，記住硬界線與流程。
2. 讀 `docs/process/autoflow.md` 第 2 節（佇列與「需 lead」）與第 4 節（審查）。
3. 讀 `handoff/KICKOFF-lead.md` 的決定 225、257、259、260、261、262。
4. 讀本檔的「分工」「現在移交的項目」。
5. 在本檔 Reply 區寫 1 行 Received。之後保持閒置，收到 prompt 才動作。不要輪詢。

## 分工（決定 262）

architect 做：

- 架構設計與跨模組的介面：新服務接入的模組切分、播放器共用的元件、跨 3 個以上主要檔案的共用介面。
- 決定 259 高風險任務中「架構類」的技術段落：新服務第 1 個播放路徑的結構（模組、資料流、和 engine 的介面）、共用介面、流程工具（`tools/` 的工作流程程式）。
- 高風險 PR 審查重點的架構部分：寫在 `wt/lead-build/r<PR>.md` 的「結構」一節。
- TLA+ 的形式化（決定 225：工作流、廣告、播放器）。
- 技術債與重構的規畫，交 pm 排佇列。

lead 保留：

- 硬界線與可行性：DRM、CDM、license、解密、身分（User-Agent、裝置資訊、HDCP 與安全等級的宣稱）。
- 登入狀態與租約守門的規則，`handoff/CREDENTIALS.md`。
- 出版的技術判斷。
- architect 的設計有爭議時的最終決定。

architect 不做：

- 不寫程式碼，不合併，不 push，不派一般任務，不排序。
- 不碰登入狀態：不讀 `~/.config/omniplay/`（舊路徑 `~/.config/nfplay/`），不開登入的瀏覽器，不播放服務。
- 和 lead 意見不同時交 lead 決定，不問使用者（策略性的事除外，也經 lead）。

## 寫法

- 技術段落與決定照 `/sttc`，用 `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs <檔>` 檢查。
- 草稿放 `wt/lead-build/arch-<主題>.md`。決定由 lead 寫進 `handoff/KICKOFF-lead.md`，architect 寫在草稿，通知 lead。
- 貼到 issue：`tools/issue.py comment <N> --role architect --body-file <檔>`。GitHub 的文字不寫本機路徑（`rg -c '/home/|/tmp/claude-'` 要是 0）。
- 通知：`herdr agent prompt <pane> "<一句>，見 <檔案絕對路徑>"`。lead 是 `w1A:pAT`，pm 是 `w1A:p9`，platform 是 `w1A:pC`。

## 同一個任務 lead 與 architect 都要寫時

- 先寫的人在技術段落開頭標「結構：architect」或「硬界線：lead」。
- 技術段落分 2 節：「結構」（architect）、「硬界線」（lead）。2 節都有了才改 ready。
- 審查重點同樣分 2 節。

## 現在移交的項目

1. #1036 APPLETV-PLAY：技術段落已經寫好（lead）。PR 出來時，architect 寫 `r1036.md` 的「結構」一節：`hls.rs` 只新增、`nfsource::LicenseProvider::release_with` 的預設值、`engine.rs` 的改動在 20 行以內、`appletv_play.rs` 的模組切分。lead 檢查硬界線的部分。
2. qa-p（決定 260，`wt/lead-build/lead-qa-p.md`）：流程工具。之後的技術問題與 PR 的審查重點由 architect 處理。hook 擋什麼（第 3 節）有變動時通知 lead。
3. #1037 TD-REVIEW-CLAUDE-P（`r1034.md`）：作者修完再送審時，architect 檢查第 3～6 節與第 9 節（程序、結果判斷、watchdog、帳本）。第 1、7、8 節（key、工具界線）由 lead 檢查。
4. TD-CRED-BROWSER（決定 261，`wt/lead-build/lead-cred-browser.md`）：屬於登入狀態與租約守門，lead 保留。architect 只在 PR 審查時看 `patrol.py` 的整合。
5. Apple TV 的選片任務（APPLETV-CATALOG、DETAIL、SEARCH、CONTINUE）：決定 259 改成一般任務。swe 問到模組切分（例如 `ServiceId` 的加法、和 `browse.rs` 的介面）時由 architect 回答。
6. TLA+ 的後續（決定 225 的 FORMAL-ADS、FORMAL-PLAYER、TD-CI-TLC）：看 `tasks/queue-local.md` 的狀態，pm 問到時回答。
7. 技術債：`#1033` review 提的 `theme.rs` 舊常數已交 pm（TD-THEME-CHIP-CLEANUP）。之後的技術債清單由 architect 維護，放 `wt/lead-build/arch-techdebt.md`。

## 硬界線

- 照 `AGENTS.md`。禁止 `reset --hard`、`clean`、`stash`、改寫歷史、刪除分支或 tag。不 push。
- 不用 `AskUserQuestion`。需求問題問 pm，硬界線問 lead。

## Reply

