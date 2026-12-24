# RELOGIN-181：登入失效時畫面看不出來，與 Disney+ 密碼登入失敗（triage）

lead 決定 181（8c5a0420）。對應任務：UX-RELOGIN-VISIBLE、DEF-DSN-PASSWORD-LOGIN。程式以 main c08319d8 為準。

## 結論

1. 使用者這次的 browse 屬於第 2 種情況：區塊沒有進入 expired 狀態。
   - 這次 browse 啟動時登入有效，Disney+ 區塊正常載入。登入在執行中途失效。
   - 首頁載入後，程式只在 3 個地方處理「沒有登入」：詳細頁、搜尋、播放。卡片的背景讀取（詳細資料）收到「沒有登入」時，只寫 1 行 log，不改區塊狀態，也不顯示任何東西。
   - 所以畫面和登入有效時完全一樣。
2. 第 1 種情況也存在（qa 的 log）：啟動時登入已失效、有快取。區塊有進入 expired 狀態，但標示只有標題列右邊 1 行 17 px 的灰字。快取的片子和正常時一樣。
3. Disney+ 密碼登入：log 無法確定根因。這次沒有密碼登入的 log。已知的 5 次實測都回 `idp.error.identity.bad-credentials`。新的線索是網頁版已經換成 MyDisney 的登入系統（`login.disney.com`）[推論]，見第 3 節。要 1 次網頁版觀察才能確定。

## 1. 使用者這次的 browse

來源：使用者的 browse log（約 2026-12-24 00:56 啟動，09:31 結束）。只記結構與時間。

| t（秒） | log | 說明 |
|---|---|---|
| 3.976 | `section=disney ready title=Disney+ rows=14` | 啟動時登入有效 |
| 4 到 30596 | 沒有 Disney+ 的請求 | 使用者只看 Netflix 的區塊 |
| 30596.781 | `card details request service=disney` | 滑過 Disney+ 的卡片 |
| 30597.076 | `card details login expired service=disney ... (no screen)` | 登入已失效，沒有畫面 |
| 30601 到 30725 | 同上 3 次 | 同上 |
| 30919.847 | `card details ready service=disney` | 登入已恢復（09:31 前重新帶入） |

- 整段時間沒有 `section=disney expired` 這一行。區塊一直是 `ready`。
- qa 的 log 可以界定失效的時間：12-24 00:56 啟動時有效，06:29 起每次啟動都是 `catalog start failed: 登入已失效`，09:35 恢復。
- 這次失效的原因：服務拒絕換新 token，`refresh_error` 判成 `LoginExpired`。程式沒有把拒絕的 HTTP 狀態與錯誤碼寫進 log（`src/disney_auth.rs` 810-822 只在 `Unavailable` 時印），所以不知道服務拒絕的原因。

### 1.1 程式的位置

- 區塊進入 expired 狀態的唯一路徑：`Job::Home` 的回應是 `Reply::Expired`（`src/browse.rs` 1651、2542），再到 `expired_done`（2837-2864）。只有首頁的請求會走這條路。
- 首頁載入後的請求收到 `NotLoggedIn` 時：

| 請求 | 位置 | 現在的處理 |
|---|---|---|
| 卡片詳細資料 | `src/browse.rs` 3132-3136 | log `card details login expired ... (no screen)`，卡片沒有資料列。設計如此（DEF-RELOGIN-DETAIL） |
| 卡片目前集數 | `src/browse.rs` 3178-3183 | 當成一般失敗 |
| 首頁的列換新 | `src/browse.rs` 3065-3069 | 該列 `failed`，log `error page=home row=` |
| 選單頁（例如我的清單） | `src/browse_nav.rs` 228-233 | 當成一般錯誤。區塊顯示錯誤框與「重試」，文字是英文的 `catalog: not logged in (...)` |
| 選單頁的下一批 | `src/browse_feed.rs` 134 | 當成一般錯誤 |
| 人物頁、類型頁 | `src/browse_links.rs` 258、327、419 | 當成一般錯誤 |
| 加入或移出清單 | `src/browse_home.rs` 995-998 | 提示「我的清單沒有更新：…」 |
| 詳細頁、搜尋、播放 | `src/browse.rs` 3240、3282、3323、3362 等 | 開重新登入畫面 |

- qa 的 log（ep/m2）也有選單頁的情況：`error page=my service=disney retry (catalog: not logged in ...)`。

### 1.2 第 1 種情況（有快取）

- `src/browse.rs` 7833-7837：`登入已失效　目錄取得時間 …　按 Enter 或 L 重新登入`。字級 `FONT_SECTION_NOTE`（17），顏色 `DIM`（灰 160），位置在設定檔與移除按鈕的右邊。
- 沒有快取時（7845-7852），區塊才有「請重新登入」與按鈕。

## 2. 修正方向（UX-RELOGIN-VISIBLE 的技術部分）

版面與樣式由 design-N 依 sa 的 REQ 決定。技術上要改 3 件事：

1. **任何請求收到 `NotLoggedIn`，都讓該服務的區塊進入 expired。**
   - 新增 1 個函式，例如 `mark_expired(service, part, now)`。1.1 表中「當成一般失敗」與 `(no screen)` 的位置都呼叫它。
   - 只設定狀態，不開畫面，不送請求。已經在 expired 時不重複寫 log。
   - log 沿用 `login expired service=<名稱> part=<card|row|page|list|…>`（2883 的格式）。
   - 區塊的片子保留。這時片子不是快取，`Expired` 要能分辨「啟動時失效（有或沒有快取）」與「執行中失效」。例如加 1 個欄位，或改成 enum。
2. **標示不依賴 `fetched`。** 只要 `expired.is_some()`，區塊上方就顯示「登入已失效」列與「重新登入」按鈕。現在只有 `fetched: Some` 時才有灰字。
3. **選單頁的 `NotLoggedIn` 不顯示錯誤框。** 改成同樣的列與按鈕。

清除：重新登入成功後，`home_done`（2614-2616）已經把 `expired` 設成 `None`。不用改。

偵測的限制：只有在下一個 Disney+ 請求時才知道登入失效。這次使用者 8.5 小時沒有碰 Disney+，所以要等滑到 Disney+ 的卡片才會顯示。不建議為了偵測而定時送請求。

## 3. Disney+ 密碼登入（DEF-DSN-PASSWORD-LOGIN）

### 3.1 已知的事實

- `docs/triage/DEF-DSN-LOGIN.md` 第 7 節：2026-12-15 的登入頁（`/identity/login`）用 BAM 的 `login` GraphQL。omniplay 的 `login` 請求和它相同：token、header、欄位、輸入字元（DEF-DSN-LOGIN2 拒絕特殊按鍵與非 ASCII）。
- 結果仍是 `bad-credentials`，共 5 次。剩下的差異只有傳輸層（TLS），涉及決定 56，沒有處理。
- 這次沒有新的密碼登入 log。triage 找不到 12-15 之後的 `wrong email or password` 或 `bad-credentials` 輸出。

### 3.2 新的線索 [推論]

這些都來自 12-15 已下載的公開 JS（`docs/triage/DEF-DSN-LOGIN.md` 8.7 節同一批），沒有新的請求：

- 首頁的 identity SDK（`identity-7y327hxR.js`）的 prod 設定是 `authority: https://login.disney.com`，`orchestrationURL: https://login.disney.com/orchestration-adapter/v1`。
- 它有 `launchIdentityFlow`，用 OIDC 的 `signinRedirect` 把使用者帶到 `login.disney.com` 登入。callback 是 `/identity/login/passkey`。
- 網頁版登入後，會把 BAM 的 token 換成 `login.disney.com` 發的 token（8.7.1）。

推論：網頁版的密碼可能已經由 MyDisney（`login.disney.com`）比對，不是 BAM 的 `login`。帳號移到 MyDisney 後，BAM 的 `login` 可能不再接受這組密碼，所以回 `bad-credentials`。這可以解釋「請求和 12-15 的網頁版相同，結果卻不同」。

### 3.3 確認方法（要 lead 決定）

擇 1，都不需要用 omniplay 送登入請求：

- A（建議）：qa 在網頁版登入 1 次，打開 DevTools 的 Network 分頁。找出送出密碼的請求，只記錄它的主機、路徑、`operationName`（如果有）。不記錄內容、email、密碼、token。
  - 主機是 `login.disney.com`：3.2 成立。
  - 主機是 `disney.api.edge.bamgrid.com`，`operationName` 是 `login`：3.2 不成立，剩下傳輸層。
- B：triage 下載目前公開的登入頁與它的 JS，不帶 cookie，不用帳號。比對登入流程是否已經改用 `login.disney.com`。這是對 Disney+ 的請求，要 lead 核准。

### 3.4 依結果的修正

- 3.2 成立：密碼登入改走 MyDisney 的流程（OIDC 授權碼加 PKCE，經 `login.disney.com` 的 orchestration-adapter）。這是網頁版的公開協定，在決定 56 的範圍內。換新也要改走 `login.disney.com/token`（8.7.4）。工作量比一般缺陷大，要先由 triage 依 3.3 的觀察寫協定的步驟，再派 swe。
- 3.2 不成立：剩下傳輸層，照 DEF-DSN-LOGIN 的結論交 lead 決定。
- 2 種結果都建議做：服務拒絕換新時，`refresh_error` 在 stderr 印 HTTP 狀態與錯誤碼（不印值）。這次查不到失效原因，就是因為沒有這行。

## 4. 其他觀察（不在本次範圍）

- 登入恢復後，使用者從首頁卡片播了 2 部 Disney+ 電影，2 次都是 `[play] NoPlayback`，畫面顯示「這個片名沒有播放動作。」（t=30922、30927）。2 部都有 `entitlements: 3`。是否是缺陷，要 lead 另外判斷。

## 5. 查法與限制

- 只讀 log 與程式碼。log 讀取時過濾 `eyJ|Bearer|hmac=|psid=|aid=|did=`。
- 沒有讀登入資料檔，沒有送 Disney+ 或 Netflix 的請求，沒有讀 pane。
- 片名、帳號資料、片子的 id 不寫進本文件。
