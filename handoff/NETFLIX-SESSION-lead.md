**Task ID:** NETFLIX-SESSION
**Assignee:** lead（nf-lead，w1A:p8）
**Background:** 使用者決定：Netflix 登入由 lead 負責。lead 提供輸入介面，使用者自己輸入 credential。之後其他 tab 要用 Netflix 時，一律向 lead 申請。
**安全界線（不可違反）:**
- credential 只由使用者在 pane 內輸入（`nfplay login` 是隱藏輸入）。不要在對話、交接單、log 中索取、轉述或記錄 credential。
- 登入結果只存在 `~/.config/nfplay/cookies.json`（權限 600）。任何角色都不讀、不印、不複製這個檔。nfplay／nfview 自己會讀它，其他 tab 不需要知道內容。
- 「向 lead 拿」的意思是取得使用許可（租約），不是取得 cookie 內容。
**Steps:**
1. 檢查目前的登入是否有效（只取 manifest，不取 license，不占播放名額）：`cd ~/Projects/netflix-linux-poc/netflix-linux-poc && ./target/release/nfplay probe 81205851 2>&1 | tail -3`。輸出有 `movieId` 就是有效。
2. 無效時，或使用者要求重新登入時：
   a. 在你的 pane 右邊開新 pane：`herdr pane split w1A:p8 --direction right`，記下回傳的 pane id。
   b. 在新 pane 執行：`herdr pane run <pane id> 'cd ~/Projects/netflix-linux-poc/netflix-linux-poc && ./target/release/nfplay login'`。
   c. 通知 coordinator：`herdr agent prompt w1A:p2 "【上報使用者】請到 lead tab 右邊的 pane（<pane id>）輸入 Netflix cookie（NetflixId、SecureNetflixId），輸入時不會顯示"`。
   d. 背景等結果：`herdr pane wait-output <pane id> --source visible --regex 'OK: cookies accepted|Error'`。成功後關掉這個 pane。失敗時把錯誤訊息（不含輸入值）告訴 coordinator。
3. 用 Write 建立 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/NETFLIX-SESSION.md（不含任何 credential），記錄：
   - 登入狀態（有效／無效）、最後檢查時間、檢查方式。
   - 測試用 title id：81205851、83132062（之前 POC 用過）。
   - 租約：目前持有者（Task ID 與 pane）、開始時間。沒有人持有時寫「無」。
   - 申請方式（下面第 4 點）。
4. 租約規則（寫進 NETFLIX-SESSION.md，並照著執行）：
   - 要播 Netflix 的角色先送 `herdr agent prompt w1A:p8 "NETFLIX 申請 <TaskID>，見 <交接單>"`。
   - 同一時間只發一個租約。lead 先用步驟 1 確認登入有效，再回覆「NETFLIX 核准 <TaskID>」，並更新 NETFLIX-SESSION.md。
   - 持有者播完要確認輸出有 `license released`，再送 `herdr agent prompt w1A:p8 "NETFLIX 歸還 <TaskID>，license released"`。lead 把租約改成「無」。
   - 出現 E123 時，持有者停止播放並通知 lead。lead 不再發租約，通知 coordinator。
   - Netflix 測試視窗同樣要用 `tools/headless.sh`。
5. 在本檔 Reply 區寫結果，通知 coordinator：`herdr agent prompt w1A:p2 "NETFLIX-SESSION 完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/NETFLIX-SESSION-lead.md"`。

## Reply
- 步驟 1：`nfplay probe 81205851` 結束碼 0，輸出 `movieId 81205851 duration 4431218`。登入有效（2026-12-14 08:40），不需要重新登入，沒有開 login pane。
- 步驟 3、4：已建立 `handoff/NETFLIX-SESSION.md`（不含 credential），記錄登入狀態、檢查方式、title id 81205851／83132062、租約表（目前：無）、申請／核准／歸還／E123 規則。
- 沒有讀取 `~/.config/nfplay/` 的任何檔案。
- `handoff/USER-REQUESTS.md` B 項 1、2 已依此更新。
