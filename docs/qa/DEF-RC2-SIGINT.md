# qa 報告：DEF-RC2-SIGINT

- **Issue／PR：** issue #86，PR #88（合併 commit `d064877`）
- **版本：** v0.2.0-rc.3（`0eea37a`）
- **執行檔：** `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.3/nfplay`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **日期：** 2026-12-14 18:48～19:11
- **結論：** PASS（驗收條件 2、3、4）。條件 1 是原始碼項目，見 `docs/test-reports/DEF-RC2-SIGINT.md`。

| 條件 | 結果 | 證據 |
|---|---|---|
| 2 2 次 SIGINT，間隔 1、5、10 ms | PASS | `tools/sigrepro.py`，各 1 次。3 次都是第 1 次前與第 2 次前 `SigCgt` 含 SIGINT，`returncode 0` |
| 2 2 次 SIGINT，間隔 300 ms | PASS | 3 次都同上，`returncode 0` |
| 3 rc11（rc-2） | PASS | 19:02:25 開始。mpv IPC 有回應後，19:02:46.448 送第 1 次 SIGINT 給 pid 22736（nfplay 本身）。19:02:46.497 mpv IPC 消失。19:02:46.499 送第 2 次。log 有 `finishing license release` 與 `license released`，結束碼 0。nflease 沒有 `without license released` |
| 4 只送 1 次 SIGINT | PASS | `sigrepro.py` 不送第 2 次，3 次：播放結束到程序結束前 `SigCgt` 都含 SIGINT，`returncode 0` |

- rc.2 的 rc11（18:16:20）結束碼 -2，沒有 `license released`。rc.3 修正後通過。
- rc.2 腳本的第 2 次 SIGINT 在 mpv IPC 第 1 次查詢失敗時就送出。rc.3 的腳本改成先確認 IPC 有回應，再送第 1 次。第 2 次等 IPC 消失後才送，所以一定落在 release 期間。
- 同一張租約的 n2、rc9 也用 rc.3 的 nfplay，都正常結束。見 `docs/qa/G7-NET2.md`、`docs/qa/DEF-EXIT-SEGV.md`。
- log 中 cookie、token 與帶 query 的網址都是 0 筆。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc3/`（本機，沒有 commit）。Netflix 的 log 在上一層的 `nfr4.log`。
