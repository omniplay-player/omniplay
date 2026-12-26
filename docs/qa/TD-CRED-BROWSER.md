# qa：TD-CRED-BROWSER

- Issue：#1049（PR #1065）
- 合併 commit：`45f6c069`
- 工具：主 tree 的 `tools/cred_browser.py`（main `45f6c069`）。
- 日期：2026-12-28
- 判定：PASS（第 2.7 節 3 項）。

## 1. 結果

| 項目 | 指令與結果 | 判定 |
|---|---|---|
| 1. 開 youtube | `open youtube --task TD-CRED-BROWSER --minutes 10`：結束碼 0，印「開了 youtube 127.0.0.1:9337 pid 53262，到 12-27 04:03」。`/json/version` 回 `Chrome/156.0.8078.47`。`status` 列出「youtube 9337 pid 53262 TD-CRED-BROWSER w1A:p8 12-27 03:53 到 12-27 04:03」 | PASS |
| 2. 關 9337 | `close 9337`：結束碼 0，印「關了 youtube 9337」。2 s 後 9337 沒有回應，用這個設定檔的程序 0 個（關之前 10 個），狀態檔 0 個 | PASS |
| 3. 沒有租約時 `open appletv --play` | `appletv holder: none` 時執行：結束碼 1，印「拒絕：--play 要 appletv 的租約，w1A:p8 不是有效的持有者。先照 handoff/NETFLIX-SESSION.md 領租約」。9339 沒有開 | PASS |

## 2. 另外看到的行為

- 設定檔已在使用時拒絕：
  - 第 1 次 `open youtube` 時，已經有 1 個 Chrome 用 youtube 的設定檔。它在 03:53:10 啟動，非無頭（x11），不是 qa 開的，qa 沒有動它。
  - 工具回結束碼 1，印「拒絕：已經有程序用 youtube 的設定檔（pid …）」。這時 `close 9337` 也拒絕，印「埠 9337 沒有紀錄」。
  - 幾秒後那個 Chrome 已經結束，qa 才重做第 1、2 項。
- anon：
  - `open anon --task TD-CRED-BROWSER --minutes 10`：開在 9338，`~/.cache/omniplay/anon-*` 有 1 個目錄。狀態檔 `9338.json` 的權限是 600。
  - `close 9338` 後：9338 沒有回應，程序 0 個，anon 目錄 0 個，狀態檔 0 個。
- 沒有測的項目：
  - 給 lead 的 1 行通知：qa 沒有看 lead 的 pane。
  - `extend`、到期後 patrol 的處理、lead 的 `login`。
