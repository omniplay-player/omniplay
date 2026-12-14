# qa 的 rc 套件：nfplay 項目的處理（0.4.0 起）

- **來源：** lead 決定 57（TD-ONEBIN），pm 提案（`handoff/KICKOFF-pm.md`「TD-ONEBIN 的外殼移除版本與 rc 套件的 nfplay 項目」）。
- **適用：** 0.4.0 的 rc 起。v0.2.0、v0.3.0 的 rc 仍有 nfplay，照舊測。
- **qa 的結論：** 同意 pm 提案（含 lead 補充的第 2 次 SIGINT）。調整 5 處，見「調整」欄。

## 對照表

| 原項目 | pm 提案 | qa 的做法（0.4.0 起） | 調整 |
|---|---|---|---|
| DEF-CTRLC-UAF 條件 2 | 改用 nfview。播放中送 1 次 SIGINT，release 期間送第 2 次（lead 補充）。結束碼不是 -2，license 釋放 1 次，沒有 core | 同提案，在 Netflix 租約內播 1 次。腳本先確認播放畫面已出現，再送第 1 次。看到 `stopping: the license is released first` 後才送第 2 次，不送第 3 次。記錄 2 次的時間與 PID。預期 `finishing license release`、`license released`、結束碼 130 | 加送訊號的時間條件 |
| DEF-CTRLC-UAF 條件 3 | 沒有提到 | 改用 nfview `test-play`。release 期間連送 SIGINT，結束碼 130，沒有 core。本機執行，不用 Netflix | 新增 |
| DEF-EXIT-SEGV | 改用 nfview。正常結束與按 `Q` 結束都沒有 core | 本機 `test-play` 播到結束 5 次、中途按 `Q` 5 次。Netflix 按 `Q` 結束 1 次，和上面的 SIGINT 不同次 | 無 |
| DEF-RC2-SIGINT | 和 DEF-CTRLC-UAF 條件 2 合併成 1 項 | 合併。另外本機檢查 SIGINT handler 在播放中一直有效（讀 `/proc/<pid>/status` 的 `SigCgt`，同 `tools/sigrepro.py` 的方法） | 新增本機檢查 |
| G7-NET 第 2 項（`license ok` 後、畫面前 Ctrl-C） | 刪除 | 刪除 | 無 |
| G7-NET2 第 1 項（`site ok` 前 Ctrl-C） | 刪除 | 改用 nfview：啟動後、`site ok` 之前送 SIGINT。檢查結束碼 130，沒有 license 請求。0 次 license，排在租約的第 1 次 run | 保留 1 項 |
| 新增 REQ-CLI-030 | `nfplay login` 與 1 個已移除的指令，只在 0.4.0 測 | 同提案。設 `XDG_CONFIG_HOME` 與 `HOME` 為空的暫存目錄，不輸入任何資料，用 EOF 結束 | 隔離設定目錄 |

## 調整的理由

- **第 2 次 SIGINT 的時間條件：** rc.2 的 rc-2 在 mpv IPC 第 1 次查詢失敗時，就送第 2 次。2 次可能只差幾毫秒（`handoff/RC-v0.2.0-qa.md`）。等提示行出現再送，第 2 次就一定落在 release 期間。
- **DEF-CTRLC-UAF 條件 3：** release 期間的連續 SIGINT 是本機就能測的路徑，不用 license。刪掉 nfplay 後，nfview 要有同一項檢查。
- **DEF-RC2-SIGINT 的本機檢查：** 這個缺陷是播放中的 SIGINT handler 換成預設動作。Netflix 的 1 次 SIGINT 只能看到結果。本機讀 `SigCgt` 可以直接看 handler 是否還在。
- **G7-NET2 第 1 項：** nfview 的同類項目（DEF-NFVIEW-CTRLC2、DEF-BROWSE-CTRLC）都在取得 license 之後。`site ok` 之前取消的路徑沒有其他項目涵蓋。這一項不用 license，成本只有 1 次 run 的 300 秒間隔。
- **REQ-CLI-030 的隔離：** `nfplay login` 會讀寫登入資料。用空的暫存目錄，就不會改到使用者的 `~/.config/nfplay/`，qa 也不會讀到 cookie。

## Netflix license 次數（0.4.0 的 rc）

| run | 項目 | license |
|---|---|---|
| 1 | G7-NET2 第 1 項（nfview，`site ok` 前 SIGINT） | 0 |
| 2 | DEF-CTRLC-UAF 條件 2、DEF-RC2-SIGINT（nfview，release 期間第 2 次 SIGINT） | 1 |
| 3 | DEF-EXIT-SEGV（nfview，按 `Q`） | 1 |

- 比 0.3.0 少 nfplay 的 n9、rc9、rc11 共 3 次 license。
