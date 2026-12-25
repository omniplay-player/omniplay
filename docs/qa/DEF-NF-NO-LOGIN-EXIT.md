# qa 報告：DEF-NF-NO-LOGIN-EXIT

- **Issue：** #856（PR #857，合併 `c96be206`）
- **執行檔：** main `742d6add`（含 #857），用 `git archive` 取出後 release build。
- **日期：** 2026-12-25
- **判定：** PASS。

## 方式

- 暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。目錄裡沒有任何登入資料，沒有 `services.json`。
- 執行真實模式的 browse（不是 `--fake`）。視窗用主 tree 的 `tools/headless.sh`。
- 共執行 2 次。第 2 次和 Y-ANON 的 Redo 驗收是同一次執行。

## 結果

| 項目 | 結果 | 依據 |
|---|---|---|
| browse 開得起來 | PASS | 修正前結束碼 1（`read …/netflix/cookies.json`）。這次 2 次都開得起來，結束碼 0 |
| Netflix 區塊有登入入口 | PASS | log `service=netflix not logged in at the start`、`section=netflix expired … rows=0 cache=none`。區塊標題下有「Netflix 登入已失效。背景更新失敗。」與「重新登入」「稍後」2 個按鈕 |
| YouTube 首頁 | PASS | 首頁是提示（`fallback=nudge`），沒有結束 |
| YouTube 搜尋 | PASS | `cards=19` |
| YouTube 播放 | PASS | `aqz-KE-bpKQ` 播 31.84 s，`dropped=0` |

## 觀察

- 從來沒有登入過的 Netflix，列的文字也是「登入已失效。背景更新失敗。」，按鈕是「重新登入」。實際上沒有登入過，也沒有背景更新的紀錄（log 沒有 Netflix 的 `[login]` 行）。文字要不要改，交 lead 與 pm 決定。
- Disney+ 沒有出現在畫面上。log 是 `services enabled=netflix`。
