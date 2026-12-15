# qa 報告：D1-LOGIN-IDENTITY-2

- **Issue／PR：** issue #180（D1-LOGIN-IDENTITY 的 Redo），PR #195（合併 commit `cb2e184`）
- **版本：** main `cb2e184`。只改 `docs/usage.md`，qa 沒有 build。不是 rc。
- **日期：** 2026-12-15
- **範圍：** lead 決定 83 把 `--from-browser` 的複製位置改成 `__bam_sdk_access--disney-svod-3d9324fc_prod` 鍵的 `context.refreshToken`。qa 依 REQ-DSN-033（sa `3b9709c`）、issue #180 的派工驗收 1～4、lead 的留言檢查 `docs/usage.md` 2.1 節。
- **執行環境：** 只讀 repo 的檔案。Console 指令用 node 與假的 localStorage 執行。qa 沒有對 Disney+ 送請求，沒有開瀏覽器。
- **結論：** PASS（REQ-DSN-033，派工驗收 1～4）。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 驗收 1 鍵名與欄位 | PASS | 鍵是 `__bam_sdk_access--disney-svod-3d9324fc_prod`，欄位是 `context.refreshToken`，確認欄位是 `context.accessTokenType`。Console 與 Application 分頁 2 種方法用同一個鍵與欄位 |
| 和第 3 次成功的操作一致 | PASS | 和決定 83 的背景相同：值來自 `__bam_sdk_access--` 鍵。Console 指令和 lead 在 issue #180 寫的指令逐字相同 |
| 驗收 2 舊的鍵 | PASS | `DTCI-DISNEYPLUS` 只有 1 行：「不要用 `DTCI-DISNEYPLUS.WEB-PROD.token` 這個鍵。服務不接受這個鍵的 refresh token。」舊的「不要用 `__bam_sdk_access--`」已刪除 |
| Console 指令 | PASS | 用 node 執行文件中的那行（假的 localStorage 與 `copy`）。`accessTokenType` 是 `Account` 時回傳 `"Account"`，剪貼簿是假的 `context.refreshToken`。是 `Device` 時回傳 `"Device"`。沒有這個鍵時，錯誤是 `TypeError: Cannot read properties of null (reading 'context')`，和文件寫的訊息相符。只有舊的鍵時，結果相同（錯誤，剪貼簿是空的） |
| 不在畫面顯示 token | PASS | 指令只回傳 `accessTokenType`。token 只進剪貼簿 |
| 注意事項 (1) 馬上貼上 | PASS | 第 6 步：馬上執行，複製後不要重新整理，也不要繼續使用網頁版 |
| 注意事項 (2) 關閉視窗、不登出 | PASS | 第 9 步與「注意」的第 3 點 |
| 注意事項 (3) `invalid_grant` | PASS | 「程式對輸入的處理」：錯誤碼是 `token.service.invalid.grant` 時，重新整理網頁版，再從第 5 步複製 1 次，馬上貼上 |
| 注意事項 (4) 不截圖、不貼到其他地方 | PASS | 「注意」的第 1 點 |
| 注意事項 (5) 網頁版可能要重新登入 | PASS | 「注意」的第 2 點 |
| 注意事項 (6) 先用 `--from-browser` | PASS | 2.1 節開頭與「從瀏覽器帶入登入」開頭 |
| 驗收 3 沒有 token 的值 | PASS | `rg 'eyJ\|Bearer [A-Za-z0-9]\|[A-Za-z0-9_-]{60,}'` 0 筆。範例只有鍵名與欄位名 |
| `--from-browser` | PASS | `rg -c -- --from-browser` 6 行。`omniplay login` 的用法字串列出 `--from-browser`（`commands/login.rs`） |
| 文件與程式一致 | PASS | `git grep -F` 在 `cb2e184` 的 `src/` 找到文件引用的 6 個字串：`Refresh token:`、`沒有輸入 refresh token，沒有送出。`、`只貼 refreshToken 的值，不要貼整個 JSON。沒有送出。`、`換新 token 失敗，登入資料沒有改變`、`瀏覽器還沒有登入（token 不是帳號的）。…`、`OK: logged in.` |
| 驗收 4 文件寫法 | PASS | `sttc_lint.mjs`：`0 finding(s)` |
| 只改文件 | PASS | `git diff --stat acb6cb8 cb2e184 -- src tests` 沒有輸出。build、test、clippy 依 platform 的結果：lib 428 passed，clippy exit 0 |

## 觀察（不影響結論）

- 和第 1 版相同：Console 指令先複製再回傳種類。值是 `"Device"` 時，剪貼簿裡仍然有這個 refresh token。文件寫明這時不要貼上。
- platform 報告說 REQ-DSN-032、033 仍寫舊的鍵。qa 檢查時，sa 已在 `3b9709c` 改成新的鍵，和文件一致。

## 沒有驗證的項目

- 真實帳號的 `--from-browser`。lead 安排實測。

## 原始資料

- scratchpad 的 `dli2-usage.md`、`dli2/snip.js`。
