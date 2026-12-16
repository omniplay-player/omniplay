# qa 報告：D1-LOGIN-IDENTITY

- **Issue／PR：** issue #180，PR #181（合併 commit `c721af7`）
- **版本：** main `c721af7`。只有文件，qa 沒有 build。不是 rc。
- **日期：** 2026-12-15
- **範圍：** lead 決定 81 把本任務改成只改 `docs/usage.md` 2.1 節。issue 內文的驗收 1～3（決定 80 的程式）不適用。qa 依 REQ-DSN-033（545f92e）與 lead 的留言檢查文件：步驟要和使用者第 3 次成功的操作一致（決定 81 的背景）。
- **執行環境：** 只讀 repo 的檔案。Console 指令用 node 與假的 localStorage 執行。qa 沒有對 Disney+ 送請求，沒有開瀏覽器。
- **結論：** PASS（REQ-DSN-033）。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 和第 3 次成功的操作一致 | PASS | 鍵是 `DTCI-DISNEYPLUS.WEB-PROD.token`，欄位是最上層的 `refresh_token`。Console 指令回傳 `access_token_type`，是 `"Account"` 才貼上。和決定 81 背景寫的第 3 版步驟相同 |
| 舊步驟 | PASS | `__bam_sdk_access--` 只剩 1 行「不要用這個鍵」。舊的 `context.refreshToken` 步驟已刪除 |
| Console 指令 | PASS | 用 node 執行文件中的那行（假的 localStorage 與 `copy`）。值是 `Account` 時回傳 `"Account"`，剪貼簿的值是假的 `refresh_token`。值是 `Device` 時回傳 `"Device"`。沒有這個鍵時，錯誤是 `TypeError: Cannot read properties of null (reading 'refresh_token')`，和文件寫的訊息相同 |
| 注意事項 (1) 馬上貼上 | PASS | 第 6 步：馬上執行，複製後不要重新整理，也不要繼續使用網頁版 |
| 注意事項 (2) 關閉視窗、不登出 | PASS | 第 9 步與「注意」的第 3 點 |
| 注意事項 (3) `invalid_grant` | PASS | 「程式對輸入的處理」新增 1 點：錯誤碼是 `token.service.invalid.grant` 時，重新整理網頁版，再複製 1 次，馬上貼上 |
| 注意事項 (4) 不截圖、不貼到其他地方 | PASS | 「注意」的第 1 點 |
| 注意事項 (5) 網頁版可能要重新登入 | PASS | 「注意」的第 2 點 |
| 注意事項 (6) 先用 `--from-browser` | PASS | 2.1 節開頭：密碼登入修好前，建議先用 `--from-browser` |
| 文件與程式一致 | PASS | `git grep -F` 在 `c721af7` 的 `src/` 找到下列字串：`Refresh token:`、`只貼 refreshToken 的值，不要貼整個 JSON`、`換新 token 失敗，登入資料沒有改變`、`瀏覽器還沒有登入（token 不是帳號的）`、`OK: logged in.`。Ctrl-C 的結束碼 130 有測試 `cancel_exits_130`。`token.service.invalid.grant` 是服務回傳的錯誤碼，程式只轉印，不在原始碼中 |
| 沒有 token 的值 | PASS | `rg 'eyJ\|Bearer [A-Za-z0-9]\|refresh_token":'` 0 筆。範例只有鍵名與欄位名 |
| `--from-browser` 出現在文件 | PASS | `rg -c -- --from-browser` 6 行 |
| 文件寫法 | PASS | `sttc_lint.mjs`：`0 finding(s)` |
| build、test、clippy | PASS | 依 platform 的結果（`docs/test-reports/D1-LOGIN-IDENTITY.md`）：lib 417 passed，clippy exit 0 |

## 觀察（不影響結論）

- Console 指令先複製再回傳種類。值是 `"Device"` 時，剪貼簿裡仍然有這個 refresh token。文件寫明這時不要貼上，所以不影響使用。lead 可以考慮改成只在 `Account` 時才複製。
- 程式從 `34f23e6` 到 `c721af7` 只改了 1 行：`disney_auth.rs` 的 `PLATFORM` 改成 `pub(crate)`。`--from-browser` 的輸入處理由 D1-LOGIN-BROWSER 的 qa 實測。

## 沒有驗證的項目

- 真實帳號的 `--from-browser`。lead 判定本任務不需要帳號實測（issue #180 留言）。

## 原始資料

- scratchpad 的 `dli/usage.md`、`dli/snip.js`、`dli/snip2.js`、`dli/snip3.js`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:33
- **執行環境：** 只讀 `526e24b` 的檔案（`git show`、`git grep`）。Console 指令用 node 與假的 localStorage 執行。沒有對 Disney+ 送請求，沒有開瀏覽器。
- **比對的版本：** 本任務 Redo 後，qa 驗收的是 `cb2e184`（`docs/qa/D1-LOGIN-IDENTITY-2.md`，決定 83）。本節以 `cb2e184` 為準。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 2.1 節和驗收版相同 | PASS | 2.1 節（到 `## 3.` 前）：`cb2e184` 與 `526e24b` 差 0 行。和第 1 版 `c721af7` 差 24 行（決定 83 的修改）。整個 `docs/usage.md` 和 `cb2e184` 差 334 行，都在 2.1 節以外 |
| 鍵名與欄位 | PASS | 鍵是 `__bam_sdk_access--disney-svod-3d9324fc_prod`，欄位是 `context.refreshToken` 與 `context.accessTokenType`。`DTCI-DISNEYPLUS.WEB-PROD.token` 只有「不要用這個鍵」1 行 |
| Console 指令 | PASS | 用 node 執行文件中的那行（159 字元）。`Account` 時回傳 `"Account"`，剪貼簿是假的 `refreshToken`。`Device` 時回傳 `"Device"`。沒有這個鍵時，錯誤是 `TypeError: Cannot read properties of null (reading 'context')`。只有舊的鍵時結果相同，剪貼簿是空的 |
| 文件與程式一致 | PASS | `git grep -F 526e24b -- src` 找到 `Refresh token:`、`沒有輸入 refresh token，沒有送出。`、`只貼 refreshToken 的值，不要貼整個 JSON。沒有送出。`、`換新 token 失敗，登入資料沒有改變`、`瀏覽器還沒有登入（token 不是帳號的）`、`OK: logged in.`，各 1 個檔案 |
| 執行檔的字串 | PASS | rc 執行檔的 `--from-browser` 實測：空白輸入、`{` 開頭的訊息和文件相同（見 `docs/qa/D1-LOGIN-BROWSER.md` 的 rc 一節） |
| 沒有 token 的值 | PASS | `rg 'eyJ\|Bearer [A-Za-z0-9]\|refresh_token":\|[A-Za-z0-9_-]{60,}'` 0 筆 |
| `--from-browser` 出現在文件 | PASS | `rg -c -- --from-browser` 6 行 |
| 文件寫法 | PASS | `sttc_lint.mjs`：`0 finding(s)` |
| build、test、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

### 沒有重測的項目

- 真實帳號的 `--from-browser`：lead 判定本任務不需要帳號實測（issue #180 留言）。

### 原始資料

- 記錄：qa-2 scratchpad 的 `B1/docs.txt`、`B1/docs/s21-*.md`。
- 腳本：`B1/docs.sh`、`B1/snip.js`（從 qa 的 `dli2/snip.js` 複製）。
