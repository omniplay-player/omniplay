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
