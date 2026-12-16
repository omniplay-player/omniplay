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

## v0.4.0-rc.1 結果

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（本機項目與 Netflix 的 n1～n3）
- **日期：** 2026-12-17 00:31～00:38（qa-2）
- **執行環境：** 每次執行都用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`，經主 tree 的 `tools/headless.sh`。只用 `play --fake` 與 Sintel。1 分鐘負載 19.64～29.73。
- **core 數：** `coredumpctl list` 中含 `v0.4.0-rc.1` 的項目，開始前 0，結束後 0。

### 本機項目（qa-2）

| 項目 | 判定 | 證據 |
|---|---|---|
| DEF-CTRLC-UAF 條件 3 | PASS | `play --fake` 出現第 1 個畫面後 3 秒送第 1 次 SIGINT。看到 `stopping: the license is released first` 後，每 2 ms 送 1 次 SIGINT，直到程序結束。3 次都是結束碼 130，追加的 SIGINT 各 8、7、12 次。3 次都印 `finishing license release; press Ctrl-C again to quit now`。log 的 `panic` 0 筆，新 core 0 |
| DEF-EXIT-SEGV 播到結束 | PASS | `test-play`（60 秒）5 次，結束碼都是 0。時間 62716～64594 ms。`frames: shown=1438～1441`，dropped 0.00%～0.21% |
| DEF-EXIT-SEGV 按 `Q` | PASS | `test-play`，`NFVIEW_UI_SCRIPT="10:key=q"` 5 次，結束碼都是 0。都有 `quit via=Q`（t=10.000～10.019）。時間 10964～11192 ms |
| DEF-RC2-SIGINT `SigCgt` | PASS | `play --fake` 播到第 15 秒按 `Q`：每 0.5 秒讀 `/proc/<pid>/status`，31 次都含 SIGINT，結束碼 0 |
| 參考：`test-play` 的 `SigCgt` | 記錄 | `test-play 20`：45 次都不含 SIGINT。`test-play` 沒有裝 SIGINT handler，Ctrl-C 用預設動作結束。DEF-RC2-SIGINT 的路徑是 `play` 與 `browse`，所以上一列用 `play --fake` |
| REQ-CLI-030、053、056 | 見 TD-ONEBIN-TOOLS | 寫在 `docs/qa/TD-ONEBIN-TOOLS.md` 的「v0.4.0-rc.1 重測」 |

- rc 的 regress（qa-2，同一個執行檔）：`--base` 是 platform 的 m187 結果。`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`）。`play.frames=719`、`play.dropped_pct=0.14`、`play.p95_err_ms=2.8`、`audio.diff_ms=+0.00`、`index.fragments=222`。
- 原始資料：qa-2 scratchpad 的 `suite.sh`、`suite/`、`suite2/`、`reg/`（本機，沒有 commit）。

### Netflix 項目（qa）

- **租約：** lead 發的 Netflix 主租約 `RC-v0.4.0`（00:50～01:27）。每次經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`，2 次之間間隔 300 秒以上。片子 81205851。
- **日期：** 2026-12-17 01:01～01:12
- 使用者的 `omniplay-dev browse`（PID 22373）在執行期間一直開著，沒有動它（決定 107 第 6 項）。

| run | 項目 | 判定 | 證據 |
|---|---|---|---|
| n1 | G7-NET2 第 1 項（`site ok` 前 SIGINT） | PASS | 啟動後 0.33 秒（01:01:21.426）送 SIGINT。結束碼 130。log 0 行：沒有 `site ok`，沒有 license 請求 |
| n2 | DEF-CTRLC-UAF 條件 2、DEF-RC2-SIGINT | PASS | 播放 10 秒後送第 1 次 SIGINT（01:06:45.718，pid 5649）。出現 `stopping: the license is released first` 後送第 2 次（01:06:45.742）。之後 `finishing license release`、`license released`、`engine finished via=exit`、`interrupted`。結束碼 130。`license ok` 1 次 |
| n3 | DEF-EXIT-SEGV（按 `Q`） | PASS | 第 15 秒跳轉到 600 秒，第 30 秒 `quit via=Q`。`engine finished via=exit`，`license released`，結束碼 0。`frames: shown=681 dropped=0` |

- n1 的 log 是空的：SIGINT 在程式印出第 1 行以前送到。驗收要的「結束碼 130、沒有 license 請求」符合，但 log 不能證明是 handler 處理的。
- core：`coredumpctl list --since 00:50` 中 omniplay 的項目 0 筆。
- log 檢查：n1～n3 的 cookie、token、MSL 字串 0 筆，帶 query 的網址 0 筆，32 字元十六進位 0 筆。
