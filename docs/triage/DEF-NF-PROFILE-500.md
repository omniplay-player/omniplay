# DEF-NF-PROFILE-500：Netflix 切換設定檔回 HTTP 500

- 回報：唯讀 agent 查詢機制（使用者實機，v0.28.0，2026-12-29）。pm 登錄。
- 現象：`omniplay browse` 啟動時自動切到上次記住的 Netflix #2 失敗，手動切也失敗。畫面顯示「無法切換設定檔。請再試一次。」Disney+ 的設定檔正常。
- 結論：待查。原因不在 #1066（DEF-NF-COOKIE-ROTATE）的寫登入檔路徑，也不在 205000 的 MSL 路徑。錯誤來自切換端點的 HTTP 回應。根因要靠第 5 節的紀錄判定。
- 高風險：不屬於決定 259 的 8 項。登入狀態與切換請求有關（`catalog.rs` 的 `switch_request`），但本單不改 cookie 的讀寫或登入檔格式。pm 先不標「需 lead」。修正時若要改 cookie 或切換請求的寫法，pm 再標「需 lead」。
- 依據的版本：main 6aa4b8f0。

## 1. 證據（使用者的 2 份 log，只看結構）

來源是唯讀 agent 轉來的 `scratchpad/omniplay-rc.log` 與 `omniplay-rc.prev.log`。沒有讀到 cookie 或 token 的值。

| 執行 | 500 的時間 | 之後 |
|---|---|---|
| 本次 | t=0.777 啟動時；t=3.533 手動切 #2 | — |
| 上一次 | t=0.764 啟動時；t=18760.214、t=18763.132 手動切 #2 | Netflix 播放正常 |

- 2 次都有 `[netflix] set-cookie req=site names=gsid,profilesNewSession`，在 `list count=5`、`remembered #2` 之前。
- 2 次都沒有 `[catalog]` 行。`switched` 只在成功時印，所以這次看不到是哪一步失敗。
- Disney+ 的 #2 是 `already current, no request`，沒有切換請求。
- 500 在 2 個執行中共出現 5 次，每次都是同樣的錯誤。像是固定的回應，不是偶發。

### 1.1 補充（2026-12-29，使用者：「只能點玉儒」）

- 本次執行 t=85.615 切到 #2：t=86.000 HTTP 500。
- t=86.550 切到 #1：`[catalog] profile #1: already current, no request`，t=86.563 `switched #1`。
- #1 是服務端的目前設定檔（`site.profile_guid` 已經是 #1）。所以 `switched #1` 沒有送出切換請求。
- 目前 log 裡沒有任何一次真的送出、並成功回應的切換請求。
- 使用者說 #3～#5 也點不了，log 沒有這些設定檔的紀錄。這點要重現時記下：點了是否有 `switch #N` 行，錯誤是 500，還是選單直接擋下。

判斷：500 不是 #2 專屬的錯誤。目前看到的所有真的切換請求都失敗。這讓假設 C（#2 本身）的可能性降低，A 與 B 較可能。

## 2. 程式路徑

1. `src/catalog.rs` `switch_profile`（約 3363 行）：`site.profile_guid == id` 時不送請求。Netflix 這次送了請求，表示服務端的目前設定檔不是 #2。
2. `switch_request`（約 3497 行）：GET 切換端點，URL 帶 `switchProfileGuid`、`authURL`。標頭帶 `Cookie`（記憶體中的值）與 `x-netflix.request.client.user.guid`（`site.profile_guid`）。
3. 回應不是 200 時回 `profile switch: HTTP <碼>`（約 3512 行）。`with_retry` 只重試送出失敗，不重試 HTTP 500，所以 log 沒有 retry 行是正常的。
4. 失敗時 `take_session_cookies` 不執行，登入檔不變。

## 3. 假設

- **A（最可能）：切換請求的 cookie 與 guid、authURL 不是同一次登入的。** 啟動時的 site 更新（`set-cookie req=site`，名稱含 `profilesNewSession`）可能改了 `profile_guid` 或 `authURL`，但 `Cookie` 用的是記憶體中另一組值。與 #1066 有關，因為 #1066 也改了 `NetflixId`、`SecureNetflixId` 的記憶體值。
- **B：服務端的設定檔狀態。** `profilesNewSession` 可能表示服務端正在開新的設定檔工作階段，服務端因此拒絕切換。Netflix 播放正常與這點不衝突，播放用 `NETFLIXID`。
- **C：#2 本身。** 例如 #2 已停用，或需要 PIN 而沒有帶 PIN。`WrongPin` 的回應是 401，不是 500，所以 C 單獨不能解釋 500。

判斷：A 與 #1066 有關，但目前只是推論。B 不排除。

## 4. 要確認的

1. `switch_request` 送出前，記錄 `cookies` 的名稱（不要值）與 `profile_guid` 的格式（不要值），和 `authURL` 是否非空。
2. 同一個執行中，先切到 #1（或其他有效設定檔），再切到 #2。#1 成功、#2 失敗時，原因在 #2（C）。兩者都失敗時，原因在 A 或 B。
3. 在 v0.27.0 與 v0.28.0 之間，比較 `switch_request` 的 Cookie 來源。#1066 之後 `Cookie` 的來源有沒有改。

## 5. 驗收條件

1. 找到 500 的原因，寫進交接單的「根因」節，附 `file:line`。
2. 修正後，使用者的環境：啟動時自動切到 #2 成功，log 有 `[catalog] profile 2: switched`。
3. `cargo test`：模擬 500 的回應。`switch_profile` 回 `Failed`，登入檔不變，`take_session_cookies` 不執行。
4. #1 與 #2 都回 500 時，另外開 1 個 triage 單查服務端狀態。這超出本單的修正範圍。

## 6. 注意

- 這個問題只能用使用者的帳號重現。qa 要用 `tools/cred_browser.py` 或使用者的指示，不能自己跑切換。Netflix 的實測要先取得租約，切換本身不播放，但仍要看 `handoff/CREDENTIALS.md`。
- 在使用者能重現之前，不要改程式碼。
- 修正時，`Cookie` 與 `profile_guid` 要從同一次 `read_site` 取得。
