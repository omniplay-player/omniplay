# QA 報告：DEF-CTRLC-UAF

- **判定：** 條件 3 PASS。條件 1、2 未測，等 Netflix title id。
- **版本：** main `a963499`（合併 commit `5f0e890`）。不是 rc。出 rc 後要用 `nfplay-rc` 重測。
- **執行檔：** 主 tree 的 `target/release/nfplay`
- **日期：** 2026-12-14

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. `nfplay play <Netflix id>` 播放中按 Ctrl-C，印出 `license released`，exit 0 | 未測 | 等使用者提供 title id |
| 2. release 期間再按 1 次 Ctrl-C，印出 `finishing license release`，release 完成，exit 0 | 未測 | 同上 |
| 3. release 期間連按 2 次 Ctrl-C，exit 130，沒有新 core（用 test-play） | PASS | 3 次都 exit 130，都印出提示，沒有新 core |

## 條件 3 測試方法

1. 執行 `nfplay test-play vo=null ao=null input-ipc-server=<socket>`。
2. 第 5 秒用 IPC 送 `quit`。
3. 從 quit 起，每 2 ms 送 1 次 SIGINT，直到程序結束。

mpv 還在時，SIGINT 只會再送 quit。mpv handle 清掉後，第 1 次 SIGINT 印出提示，第 2 次以 130 結束。

## 實測輸出

```
int run1 exit=130 sigint_sent=38 finishing_msg=1
int run2 exit=130 sigint_sent=17 finishing_msg=1
int run3 exit=130 sigint_sent=36 finishing_msg=1
```

3 次的 stderr 都是：

```
[nfplay] finishing license release; press Ctrl-C again to quit now
```

主 tree `nfplay` 的 core 數在測試前後都是 2（01:38 的舊項目）。

## 限制

- test-play 沒有 license release 步驟。條件 3 驗證的是 `play` 回傳到 `CdmHandle::shutdown()` 結束這段時間。
- 只按 1 次 Ctrl-C 後等 release 完成（條件 2）要用 Netflix 測。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.2（`e66788a`）
- **執行檔：** `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfplay`）
- **日期：** 2026-12-14 17:00、18:05、18:15
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **結論：** 條件 1、3 PASS。條件 2 沒有通過，原因待 lead 與 triage 確認。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 播放中 1 次 Ctrl-C | PASS | 第 9 次（18:05:18）：`license ok` 後送 1 次 SIGINT，`license released`，結束碼 0 |
| 2 release 期間再按 1 次 Ctrl-C | 未通過 | rc-2（18:15:58）：第 2 次 SIGINT 在 18:16:19.647。沒有 `finishing license release`，沒有 `license released`，nflease 記錄 `exit -2` 與 `LEASE WARN`。見 `handoff/RC-v0.2.0-qa.md` 最後一段 |
| 3 連按 Ctrl-C（test-play） | PASS | 3 次都 exit 130（SIGINT 各送 10、48、112 次），都印出提示，沒有新 core |

- 條件 2：rc.1 時用 v0.1.0-rc.1 的 nfplay，結果是 `finishing license release` 後 `license released`。這次用 v0.2.0-rc.2 的 nfplay。
- 條件 2 的腳本在 mpv 的 IPC 查詢第 1 次失敗時就送第 2 次 SIGINT。2 次 SIGINT 可能只差幾毫秒，送出時 mpv 可能還在。這是推測，腳本沒有記錄第 1 次的時間。
- 這次沒有 core dump（`coredumpctl list --since 18:15`：`No coredumps found.`）。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。

## v0.2.0-rc.3 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。條件 1 沿用 v0.2.0-rc.2 的結果（第 9 次），rc.3 的差異只有 nfplay 的 SIGINT handler。條件 2、3 在 rc.3 重測
- **執行檔：** `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.3/nfplay`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **日期：** 2026-12-14 18:41～19:03
- **結論：** PASS（條件 1、2、3）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 播放中 1 次 Ctrl-C | PASS（沿用） | rc.2 第 9 次（18:05:18）：`license released`，結束碼 0 |
| 2 release 期間再按 1 次 Ctrl-C | PASS | rc11（19:02:25）：第 1 次 SIGINT 19:02:46.448，第 2 次 19:02:46.499，都送給 nfplay 本身（pid 22736）。`finishing license release`、`license released`，結束碼 0 |
| 3 連按 Ctrl-C（test-play） | PASS | 3 次都 exit 130（SIGINT 各送 43、75、39 次），沒有新 core |

- 條件 3 的提示文字和 rc.2 不同。rc.3 印 `[nfplay] stopping before license; press Ctrl-C again to quit now`。原因是 DEF-RC2-SIGINT 讓 `test-play` 在開頭安裝 handler，和 Netflix 路徑相同。test-play 沒有 license，所以印「before license」的提示（G7-NET2 的提示區分）。結束碼與沒有 core 的判定不受影響。
- rc11 腳本的改法見 `docs/qa/DEF-RC2-SIGINT.md`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc3/`（本機，沒有 commit）。
