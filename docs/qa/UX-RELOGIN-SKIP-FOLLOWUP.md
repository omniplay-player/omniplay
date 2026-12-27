# UX-RELOGIN-SKIP-FOLLOWUP 驗收（#1127，qa-p）

**qa-p：** PASS

- 版本：`omniplay 0.24.0 (3fdce1f5)`，主 tree 的執行檔（PR #1129 合併 commit `89e25264`）
- 日期：2026-12-27
- 結論：`browse --fake` 的 Netflix 失效列第 1 行有 3 種文字，3 種都和 pm 確認的規則相同。測試碼與常數符合驗收 2、3、4。
- 未執行的條件：需要帳號或登入瀏覽器的實測（要互動的 qa）。Apple TV 的 3 種文字沒有看畫面，依 pm 留言由單元測試與 CI 驗證。qa-p 沒有執行 `cargo test`。CI 結果只引用 issue 留言，qa-p 沒有自行查詢（`gh pr checks` 不在指令清單，被拒絕）。

## 實測指令

```
tools/headless.sh env NFVIEW_FAKE_AUTH_EXPIRED=netflix NFVIEW_UI_SCRIPT='4:shot=<work>/<檔名>.png;6:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse
```

3 步依序執行。每步重新起動，截 1 張圖，再關閉。假登入檔是空檔，在起動前建立。

| 步 | 假登入資料 | 截圖 | 失效列第 1 行 | 結果 |
|---|---|---|---|---|
| 1 | 沒有 `cookies.json`，沒有 `cookies.json.lock` | `1-nofile.png` | 「Netflix 未登入。」 | 通過 |
| 2 | 只有 `cookies.json.lock` | `2-lockonly.png` | 「Netflix 已登出。」 | 通過 |
| 3 | `cookies.json` 與 `cookies.json.lock` 都有 | `3-file.png` | 「Netflix 登入已失效。背景更新失敗。」 | 通過 |

- 3 張圖的第 2 行都是「要再登入一次，才能看訂閱與推薦。」。
- 3 張圖的按鈕都是「重新登入」與「稍後」。
- 3 次的 log 都有 `[browse] service=netflix fake auth expired (injected)` 與 `section=netflix expired service=netflix rows=0 cache=none`。
- 第 1 步之前多跑 1 次，腳本含 `key=enter`。合併檢視沒有設定檔選單，這個按鍵開啟了詳細頁。那次的截圖不採用。

另跑 1 次 `NFVIEW_FAKE_AUTH_EXPIRED=netflix,disney`（`4-both.png`，2 個假登入檔都在）：

- 「Netflix 登入已失效。背景更新失敗。」
- 「Disney+ 登入已失效。背景更新失敗。」
- 2 列的第 2 行與按鈕相同。

## 驗收條件

### 1. 先提出「已登出」的判斷規則，pm 確認後才改 code：通過

- 指令：`gh issue view 1127 --comments`
- 觀察：design 的留言提出 3 列規則，pm 的下一則留言確認 2 題，再允許改 code。sa 已把 3 種情況補進 REQ-MSV-085（pm 留言，`67679b9e`）。
- 情況「從沒登入過」：第 1 步寫「未登入」，沒有寫「已登出」。
- 情況「Apple TV 登入檔被外部刪掉，沒有 lock 檔」：沒有看畫面。`bar_states_appletv` 的第 1 個斷言是 2 個檔都不在，文字是「Apple TV 未登入。」。
- 只看檔案在不在：`bar_state`（`src/browse_relogin.rs:104-111`）只呼叫 `exists()`，沒有開啟檔案。
- design 留言寫「沒登入過時背景更新不會建立 lock 檔」。qa-p 沒有另外查證這點。

### 2. 測試經過 `expired_lines`：通過

- 指令：讀 `src/browse_relogin.rs`
- 觀察：`bar_states`（309-332 行）用 `expired_lines(service)` 取文字。`bar_states_netflix`（335 行）與 `bar_states_appletv`（341 行）比對完整的第 1 行。4 個狀態依序是：未登入、登入已失效、已登出、登入已失效。

### 3. `logged_out_bar_not_disney` 拿掉服務條件時會失敗：通過（讀碼判斷）

- 指令：讀 `src/browse_relogin.rs`
- 觀察：測試預期 Disney+ 的 4 個狀態都是「登入已失效。背景更新失敗。」。第 1 個狀態沒有任何登入檔。拿掉第 105 行的服務條件後，這個狀態會回「未登入。」，斷言失敗。登出後的狀態也建立 lock 檔（325 行）。
- qa-p 沒有改程式實跑。

### 4. `.lock` 字尾用同 1 個常數：通過

- 指令：Grep `LOCK_SUFFIX|"\.lock"|\.lock"`，範圍 `src`
- 觀察：常數定義在 `src/msl.rs:332`。`src/msl.rs:338` 與 `src/browse_relogin.rs:109` 引用它。這 2 個檔的其他 `cookies.json.lock` 字串在測試的斷言裡。

### 5. 現有的文字、按鈕、版面不變，不用品牌配色，CI 通過：通過

- 觀察（文字與按鈕）：見上面的實測。
- 觀察（版面與配色）：3 種狀態的列位置與大小相同。列是灰底，白字與灰字，沒有服務的品牌配色。qa-p 沒有和合併前的版本截圖比對。
- CI：issue 的審查派工留言記錄 `arch pass 2m41s`、`linux pass 19m20s`、`regress-index pass 2m3s`、`windows pass 7m3s`。

## 其他觀察

- 3 步的 log 都有 `profiles: catalog: not logged in (run `omniplay login netflix`)`，第 3 步有登入檔時也一樣。這次的登入失效是注入的假狀態，這行 log 沒有用來判定。
